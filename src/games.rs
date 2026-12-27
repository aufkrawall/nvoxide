//! Finds installed games through the data that game launchers and Windows leave on
//! this PC.
//!
//! Everything here only reads: registry entries, launcher manifests and folder
//! listings. Which driver profile a game uses is not decided here; the driver
//! answers that itself (`Backend::find_profiles_by_path`).
//!
//! A sleeping hard disk can take half a minute to answer, so each drive is searched
//! on its own thread and results arrive one game at a time.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

use eframe::egui;

use crate::{
    driver::{ExecutableProfiles, GameRequest},
    profile_prefs::profile_key,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Launcher {
    Steam,
    Epic,
    Gog,
    Xbox,
    Ea,
    Ubisoft,
    BattleNet,
    /// Known to Windows from having been started, but to none of the launchers.
    Other,
}

impl Launcher {
    pub fn label(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Epic => "Epic",
            Self::Gog => "GOG",
            Self::Xbox => "Xbox",
            Self::Ea => "EA",
            Self::Ubisoft => "Ubisoft",
            Self::BattleNet => "Battle.net",
            Self::Other => "Installed",
        }
    }
}

/// A game that may be installed; its files have not been looked at yet.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Candidate {
    launcher: Launcher,
    name: String,
    /// Searched for programs, except for `Launcher::Other`: that folder may hold
    /// anything, so only the known program counts.
    folder: PathBuf,
    /// Programs that Windows knows to be games.
    known: Vec<PathBuf>,
}

impl Candidate {
    fn new(launcher: Launcher, name: String, folder: PathBuf) -> Self {
        Self {
            launcher,
            name,
            folder,
            known: Vec::new(),
        }
    }

    fn executables(self) -> Vec<PathBuf> {
        let mut found = if self.launcher == Launcher::Other {
            Vec::new()
        } else {
            find_executables(&self.folder)
        };
        for path in self.known {
            let listed = found
                .iter()
                .any(|other| comparable(other) == comparable(&path));
            if !listed && is_game_executable(&path) && path.is_file() {
                found.push(path);
            }
        }
        found
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledGame {
    pub launcher: Launcher,
    pub name: String,
    pub executables: Vec<PathBuf>,
}

/// The games found on this PC and the driver profiles that apply to them.
#[derive(Debug, Default)]
pub struct GameLibrary {
    /// Number of the current search; answers to an earlier one are ignored.
    search: u32,
    /// Set until a search is started, and again when it should be repeated.
    outdated: bool,
    found: Option<Receiver<InstalledGame>>,
    /// Games with their profiles, once the driver has answered.
    games: Vec<(InstalledGame, Option<Vec<String>>)>,
    /// Launcher names by `profile_key`.
    labels: HashMap<String, String>,
    error: Option<String>,
}

impl GameLibrary {
    pub fn new() -> Self {
        Self {
            outdated: true,
            ..Self::default()
        }
    }

    pub fn is_outdated(&self) -> bool {
        self.outdated
    }

    /// The next opening of the picker searches again.
    pub fn mark_outdated(&mut self) {
        self.outdated = true;
    }

    pub fn start_search(&mut self, found: Receiver<InstalledGame>) {
        *self = Self {
            search: self.search.wrapping_add(1),
            found: Some(found),
            ..Self::default()
        };
    }

    /// Collects newly found games; returns the lookup to send to the driver.
    pub fn poll(&mut self) -> Option<(GameRequest, Vec<Vec<PathBuf>>)> {
        let receiver = self.found.as_ref()?;
        let first = self.games.len();
        loop {
            match receiver.try_recv() {
                Ok(game) => self.games.push((game, None)),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.found = None;
                    break;
                }
            }
        }
        self.lookup_from(first)
    }

    /// Lookup for all games, for when profiles or their applications changed.
    pub fn lookup_all(&self) -> Option<(GameRequest, Vec<Vec<PathBuf>>)> {
        self.lookup_from(0)
    }

    fn lookup_from(&self, first: usize) -> Option<(GameRequest, Vec<Vec<PathBuf>>)> {
        let games = &self.games[first..];
        (!games.is_empty()).then(|| {
            let executables = games
                .iter()
                .map(|(game, _)| game.executables.clone())
                .collect();
            (
                GameRequest {
                    search: self.search,
                    first,
                },
                executables,
            )
        })
    }

    pub fn on_matched(
        &mut self,
        request: GameRequest,
        profiles: Result<ExecutableProfiles, String>,
    ) {
        if request.search != self.search {
            return;
        }
        match profiles {
            Ok(profiles) => {
                self.error = None;
                for ((_, slot), profiles) in self.games.iter_mut().skip(request.first).zip(profiles)
                {
                    let mut names: Vec<String> = Vec::new();
                    for name in profiles.into_iter().flatten() {
                        if !names.contains(&name) {
                            names.push(name);
                        }
                    }
                    *slot = Some(names);
                }
            }
            Err(error) => self.error = Some(error),
        }
        let mut launchers: HashMap<String, Vec<&'static str>> = HashMap::new();
        for (game, profiles) in &self.games {
            for profile in profiles.iter().flatten() {
                let labels = launchers.entry(profile_key(profile)).or_default();
                if !labels.contains(&game.launcher.label()) {
                    labels.push(game.launcher.label());
                }
            }
        }
        self.labels = launchers
            .into_iter()
            .map(|(key, labels)| (key, labels.join(", ")))
            .collect();
    }

    /// Launchers of the installed games that use this profile.
    pub fn launchers_of(&self, profile: &str) -> Option<&str> {
        self.labels.get(&profile_key(profile)).map(String::as_str)
    }

    pub fn is_searching(&self) -> bool {
        self.found.is_some()
            || (self.error.is_none() && self.games.iter().any(|(_, profiles)| profiles.is_none()))
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Installed games that the driver has no profile for.
    pub fn without_profile(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self
            .games
            .iter()
            .filter(|(_, profiles)| profiles.as_ref().is_some_and(Vec::is_empty))
            .map(|(game, _)| game.name.as_str())
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        names
    }
}

/// Starts the search. The channel closes when every drive has been searched.
pub fn detect_async(ctx: egui::Context, mock: bool) -> Receiver<InstalledGame> {
    let (tx, rx) = mpsc::channel();
    let started = thread::Builder::new()
        .name("nvoxide-games".into())
        .spawn(move || {
            if mock {
                mock_games()
                    .into_iter()
                    .for_each(|game| report(&tx, &ctx, game));
            } else {
                search_drives(candidates(), &tx, &ctx);
            }
            // Dropping the last sender ends the search; wake the UI to notice it.
            drop(tx);
            ctx.request_repaint();
        });
    // Without a thread the sender is gone, which reads as "nothing found".
    drop(started);
    rx
}

fn report(tx: &Sender<InstalledGame>, ctx: &egui::Context, game: InstalledGame) {
    if tx.send(game).is_ok() {
        ctx.request_repaint();
    }
}

fn search_drives(candidates: Vec<Candidate>, tx: &Sender<InstalledGame>, ctx: &egui::Context) {
    let mut drives: BTreeMap<String, Vec<Candidate>> = BTreeMap::new();
    for candidate in candidates {
        let drive = match candidate.folder.components().next() {
            Some(Component::Prefix(prefix)) => prefix.as_os_str().to_string_lossy().to_uppercase(),
            _ => String::new(),
        };
        drives.entry(drive).or_default().push(candidate);
    }
    thread::scope(|scope| {
        for games in drives.into_values() {
            let tx = tx.clone();
            scope.spawn(move || {
                for game in games {
                    let (launcher, name) = (game.launcher, game.name.clone());
                    let executables = game.executables();
                    // Launchers keep entries of games that were deleted by hand.
                    if !executables.is_empty() {
                        report(
                            &tx,
                            ctx,
                            InstalledGame {
                                launcher,
                                name,
                                executables,
                            },
                        );
                    }
                }
            });
        }
    });
}

fn mock_games() -> Vec<InstalledGame> {
    let game = |launcher, name: &str, executable: &str| InstalledGame {
        launcher,
        name: name.into(),
        executables: vec![Path::new(r"C:\Games").join(name).join(executable)],
    };
    vec![
        game(Launcher::Steam, "Cyberpunk 2077", "cyberpunk2077.exe"),
        game(Launcher::Gog, "The Witcher 3", "thewitcher3.exe"),
        game(Launcher::BattleNet, "Diablo IV", "diabloiv.exe"),
        game(Launcher::Epic, "Game Without Profile", "unknown_game.exe"),
    ]
}

// ---------------------------------------------------------------------------
// Executables of a game folder
// ---------------------------------------------------------------------------

/// Unreal Engine puts the game into `<Name>\Binaries\Win64`; few go deeper.
const MAX_DEPTH: usize = 5;
/// Stops at folders that are no single game, such as a whole drive.
const MAX_ENTRIES: usize = 200_000;
/// Folders with installers that ship with many games.
const SKIPPED_FOLDERS: [&str; 8] = [
    "_commonredist",
    "__installer",
    "_redist",
    "redist",
    "redistributables",
    "directx",
    "vcredist",
    "vc_redist",
];

/// Parts of the names of helper programs. The driver has profiles for many of them,
/// which would otherwise be listed as installed games.
const HELPER_PROGRAMS: [&str; 10] = [
    "launcher",
    "crashreport",
    "crashhandler",
    "crashpad",
    "webhelper",
    "setup",
    "installer",
    "unins000",
    "updater",
    "remixbridge",
];

fn is_game_executable(path: &Path) -> bool {
    let name = folder_name(path).to_lowercase();
    name.ends_with(".exe") && !HELPER_PROGRAMS.iter().any(|helper| name.contains(helper))
}

/// The programs in a game folder, without known helper programs.
fn find_executables(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut entries = 0;
    let mut pending = vec![(folder.to_owned(), 0)];
    while let Some((directory, depth)) = pending.pop() {
        let Ok(listing) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in listing.flatten() {
            entries += 1;
            if entries > MAX_ENTRIES {
                return found;
            }
            // Links and junctions are neither file nor directory here, so the
            // search cannot leave the folder or run in circles.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_file() {
                if is_game_executable(&path) {
                    found.push(path);
                }
            } else if kind.is_dir() && depth < MAX_DEPTH {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if !SKIPPED_FOLDERS.contains(&name.as_str()) {
                    pending.push((path, depth + 1));
                }
            }
        }
    }
    found.sort();
    found
}

// ---------------------------------------------------------------------------
// Launchers
// ---------------------------------------------------------------------------

/// All claimed game folders, each listed once even if two launchers know it.
fn candidates() -> Vec<Candidate> {
    #[cfg(target_os = "windows")]
    let (all, started) = (windows::candidates(), windows::started_games());
    #[cfg(not(target_os = "windows"))]
    let (all, started) = (Vec::new(), Vec::new());
    let mut candidates = without_duplicates(all);
    add_started_games(&mut candidates, started);
    candidates
}

/// Lower case with single backslashes and no trailing one, for comparisons.
fn comparable(path: &Path) -> String {
    let rebuilt: PathBuf = path.components().collect();
    rebuilt.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// Adds the games that Windows has seen running. One inside a launcher's game folder
/// belongs to that game; the others are games of their own.
fn add_started_games(candidates: &mut Vec<Candidate>, started: Vec<PathBuf>) {
    let folders: Vec<String> = candidates
        .iter()
        .map(|game| comparable(&game.folder) + "\\")
        .collect();
    let mut seen = HashSet::new();
    for path in started {
        let key = comparable(&path);
        let Some(folder) = path.parent().filter(|folder| is_local_folder(folder)) else {
            continue;
        };
        if !seen.insert(key.clone()) {
            continue;
        }
        if let Some(owner) = folders.iter().position(|folder| key.starts_with(folder)) {
            candidates[owner].known.push(path);
        } else {
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let folder = folder.to_owned();
            candidates.push(Candidate {
                known: vec![path],
                ..Candidate::new(Launcher::Other, name, folder)
            });
        }
    }
}

fn without_duplicates(candidates: Vec<Candidate>) -> Vec<Candidate> {
    let mut seen = HashSet::new();
    candidates
        .into_iter()
        .filter(|candidate| is_local_folder(&candidate.folder))
        .filter(|candidate| seen.insert(comparable(&candidate.folder)))
        .collect()
}

/// Whether this is a folder on a drive letter. Relative paths would depend on the
/// working directory, network paths can block and send credentials to a server, and
/// a drive root is not a game folder.
fn is_local_folder(folder: &Path) -> bool {
    matches!(
        folder.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), std::path::Prefix::Disk(_))
    ) && folder.is_absolute()
        && folder.parent().is_some()
}

fn folder_name(folder: &Path) -> String {
    folder
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Key/value pairs of Valve's text format, in file order. Nesting is ignored: the
/// keys needed here are unambiguous.
fn vdf_pairs(text: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for line in text.lines() {
        let mut strings = Vec::new();
        let mut current: Option<String> = None;
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            match (&mut current, c) {
                (None, '"') => current = Some(String::new()),
                (None, _) => {}
                (Some(_), '"') => strings.extend(current.take()),
                (Some(value), '\\') => value.extend(chars.next()),
                (Some(value), c) => value.push(c),
            }
        }
        if let [key, value] = strings.as_mut_slice() {
            pairs.push((std::mem::take(key), std::mem::take(value)));
        }
    }
    pairs
}

fn vdf_value<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(key))
        .map(|(_, value)| value.as_str())
}

/// The shared runtimes that Steam lists like a game.
const STEAMWORKS_REDISTRIBUTABLES: &str = "228980";

fn steam_games(steam: &Path) -> Vec<Candidate> {
    let mut libraries = vec![steam.to_owned()];
    if let Ok(text) = fs::read_to_string(steam.join(r"steamapps\libraryfolders.vdf")) {
        libraries.extend(
            vdf_pairs(&text)
                .into_iter()
                .filter(|(key, _)| key.eq_ignore_ascii_case("path"))
                .map(|(_, path)| PathBuf::from(path)),
        );
    }
    let mut games = Vec::new();
    for library in libraries {
        let steamapps = library.join("steamapps");
        for manifest in files_with_extension(&steamapps, "acf") {
            let Ok(text) = fs::read_to_string(manifest) else {
                continue;
            };
            let pairs = vdf_pairs(&text);
            if vdf_value(&pairs, "appid") == Some(STEAMWORKS_REDISTRIBUTABLES) {
                continue;
            }
            let Some(folder) = vdf_value(&pairs, "installdir").filter(|folder| !folder.is_empty())
            else {
                continue;
            };
            let name = vdf_value(&pairs, "name").unwrap_or(folder).to_owned();
            games.push(Candidate::new(
                Launcher::Steam,
                name,
                steamapps.join("common").join(folder),
            ));
        }
    }
    games
}

fn epic_games(manifests: &Path) -> Vec<Candidate> {
    files_with_extension(manifests, "item")
        .into_iter()
        .filter_map(|manifest| {
            let json: serde_json::Value = serde_json::from_slice(&fs::read(manifest).ok()?).ok()?;
            let folder = PathBuf::from(json.get("InstallLocation")?.as_str()?);
            // Unreal Engine and its plugins are listed as well, but not as games.
            let is_game = json
                .get("AppCategories")
                .and_then(|value| value.as_array())
                .is_none_or(|categories| {
                    categories.iter().any(|category| {
                        category
                            .as_str()
                            .is_some_and(|name| name.eq_ignore_ascii_case("games"))
                    })
                });
            let name = json
                .get("DisplayName")
                .and_then(|name| name.as_str())
                .map(str::to_owned);
            is_game.then(|| {
                Candidate::new(
                    Launcher::Epic,
                    name.unwrap_or_else(|| folder_name(&folder)),
                    folder,
                )
            })
        })
        .collect()
}

/// Epic's launcher of 2026 appends every change of an installation as a JSON line to
/// one file. The newest line counts; one without a folder means it was removed.
/// `display_name` looks up the name of an artifact id.
fn epic_journal_games(
    journal: &str,
    display_name: impl Fn(&str) -> Option<String>,
) -> Vec<Candidate> {
    let mut installations: Vec<(String, Option<(PathBuf, String)>)> = Vec::new();
    for line in journal.lines() {
        // The launcher may be writing the last line right now.
        let Ok(json) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let text = |key: &str| {
            json.get(key)
                .and_then(|value| value.as_str())
                .filter(|text| !text.is_empty())
        };
        let Some(id) = text("installationId") else {
            continue;
        };
        let state = text("dir").map(|dir| {
            (
                PathBuf::from(dir),
                text("artifactId").unwrap_or_default().to_owned(),
            )
        });
        match installations.iter_mut().find(|(known, _)| known == id) {
            Some((_, newest)) => *newest = state,
            None => installations.push((id.to_owned(), state)),
        }
    }
    installations
        .into_iter()
        .filter_map(|(_, state)| {
            let (folder, artifact) = state?;
            let name = display_name(&artifact).unwrap_or_else(|| folder_name(&folder));
            Some(Candidate::new(Launcher::Epic, name, folder))
        })
        .collect()
}

/// Folder names from a drive's `.GamingRoot`: "RGBX", a 32-bit number, then
/// null-terminated UTF-16 paths relative to the drive.
fn gaming_root_folders(data: &[u8]) -> Vec<String> {
    let Some(text) = data.strip_prefix(b"RGBX").and_then(|rest| rest.get(4..)) else {
        return Vec::new();
    };
    let units: Vec<u16> = text
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    units
        .split(|unit| *unit == 0)
        .filter(|name| !name.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

fn xbox_games(drive: &Path) -> Vec<Candidate> {
    let Ok(data) = fs::read(drive.join(".GamingRoot")) else {
        return Vec::new();
    };
    let mut games = Vec::new();
    for root in gaming_root_folders(&data) {
        let Ok(listing) = fs::read_dir(drive.join(root)) else {
            continue;
        };
        for folder in listing.flatten().map(|entry| entry.path()) {
            // Other folders here, such as GameSave, have no game content.
            let content = folder.join("Content");
            if content.is_dir() {
                games.push(Candidate::new(
                    Launcher::Xbox,
                    folder_name(&folder),
                    content,
                ));
            }
        }
    }
    games
}

/// The game in the folder of a Store package, if it is one: only games have a
/// `MicrosoftGame.config`.
fn package_game(package: &str, folder: &Path) -> Option<Candidate> {
    let config = fs::read_to_string(folder.join("MicrosoftGame.config")).ok()?;
    // Names can also be references to a resource file.
    let name = shell_visuals_name(&config).filter(|name| !name.starts_with("ms-resource:"));
    // The package folder can be a link to the `XboxGames` folder. Resolving it lets
    // the driver see the path the game runs from, and lists the game only once.
    let resolved = fs::canonicalize(folder).ok().and_then(|path| {
        path.to_str()
            .map(|path| PathBuf::from(path.strip_prefix(r"\\?\").unwrap_or(path)))
    });
    // "Publisher.Name_1.0.0.0_x64__id"
    let fallback = || package.split('_').next().unwrap_or(package).to_owned();
    Some(Candidate::new(
        Launcher::Xbox,
        name.unwrap_or_else(fallback),
        resolved.unwrap_or_else(|| folder.to_owned()),
    ))
}

fn shell_visuals_name(config: &str) -> Option<String> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(config);
    loop {
        match reader.read_event().ok()? {
            Event::Start(tag) | Event::Empty(tag) if tag.name().as_ref() == "ShellVisuals" => {
                let name = tag.try_get_attribute("DefaultDisplayName").ok()??;
                return name
                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                    .ok()
                    .map(|name| name.into_owned());
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

/// Launcher of an entry in Windows' list of installed programs. Only launchers
/// that keep no complete list of their own are recognized here.
fn uninstall_launcher(uninstall_command: &str) -> Option<Launcher> {
    let command = uninstall_command.to_lowercase();
    // "...\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=enUS --uid=... The
    // launcher's own entry has the uid "battle.net".
    if command.contains("battle.net")
        && command.contains("--uid=")
        && !command.contains("--uid=battle.net")
    {
        Some(Launcher::BattleNet)
    } else if command.contains(r"\eainstaller\") {
        Some(Launcher::Ea)
    } else {
        None
    }
}

fn files_with_extension(folder: &Path, extension: &str) -> Vec<PathBuf> {
    let Ok(listing) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = listing
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|found| found.eq_ignore_ascii_case(extension))
        })
        .collect();
    files.sort();
    files
}

#[cfg(target_os = "windows")]
mod windows {
    use std::path::{Path, PathBuf};

    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
    };

    use super::{
        Candidate, Launcher, epic_games, epic_journal_games, folder_name, package_game,
        steam_games, uninstall_launcher, xbox_games,
    };

    const UNINSTALL: &str = r"Microsoft\Windows\CurrentVersion\Uninstall";

    pub(super) fn candidates() -> Vec<Candidate> {
        let mut games = Vec::new();
        if let Some(steam) = steam_folder() {
            games.extend(steam_games(&steam));
        }
        if let Some(data) = std::env::var_os("ProgramData") {
            games.extend(epic_games(
                &Path::new(&data).join(r"Epic\EpicGamesLauncher\Data\Manifests"),
            ));
        }
        if let Some(data) = std::env::var_os("LOCALAPPDATA")
            && let Ok(journal) = std::fs::read_to_string(
                Path::new(&data).join(r"com.epicgames.eglv2\installations.jsonl"),
            )
        {
            games.extend(epic_journal_games(&journal, epic_display_name));
        }
        games.extend(registry_games(
            r"SOFTWARE\WOW6432Node\GOG.com\Games",
            Launcher::Gog,
            "path",
            "gameName",
        ));
        games.extend(ubisoft_games());
        for key in [r"SOFTWARE\WOW6432Node\EA Games", r"SOFTWARE\EA Games"] {
            games.extend(registry_games(
                key,
                Launcher::Ea,
                "Install Dir",
                "DisplayName",
            ));
        }
        games.extend(uninstall_games());
        games.extend(fixed_drives().iter().flat_map(|drive| xbox_games(drive)));
        games.extend(package_games());
        games
    }

    /// Games that Windows has recognized when they were started, wherever they are.
    pub(super) fn started_games() -> Vec<PathBuf> {
        subkeys(
            &RegKey::predef(HKEY_CURRENT_USER),
            r"System\GameConfigStore\Children",
        )
        .into_iter()
        // Without a title id it is only a guess of Windows, which also takes
        // video players for games.
        .filter(|(_, key)| text(key, "TitleId").is_some())
        .filter_map(|(_, key)| text(&key, "MatchedExeFullPath").map(PathBuf::from))
        .collect()
    }

    fn epic_display_name(artifact: &str) -> Option<String> {
        let entry = format!(r"SOFTWARE\{UNINSTALL}\EpicGames-{artifact}");
        text(
            &RegKey::predef(HKEY_CURRENT_USER).open_subkey(entry).ok()?,
            "DisplayName",
        )
    }

    fn package_games() -> Vec<Candidate> {
        const PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
        subkeys(&RegKey::predef(HKEY_CURRENT_USER), PACKAGES)
            .into_iter()
            .filter_map(|(package, key)| {
                package_game(&package, Path::new(&text(&key, "PackageRootFolder")?))
            })
            .collect()
    }

    fn text(key: &RegKey, value: &str) -> Option<String> {
        key.get_value::<String, _>(value)
            .ok()
            .filter(|text| !text.trim().is_empty())
    }

    /// The subkeys of a registry key with their names; none if it does not exist.
    fn subkeys(root: &RegKey, path: &str) -> Vec<(String, RegKey)> {
        let Ok(parent) = root.open_subkey(path) else {
            return Vec::new();
        };
        parent
            .enum_keys()
            .flatten()
            .filter_map(|name| parent.open_subkey(&name).ok().map(|key| (name, key)))
            .collect()
    }

    fn steam_folder() -> Option<PathBuf> {
        // The machine-wide value also covers elevation with another account.
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Valve\Steam")
            .ok()
            .and_then(|key| text(&key, "SteamPath"))
            .or_else(|| {
                let key = RegKey::predef(HKEY_LOCAL_MACHINE)
                    .open_subkey(r"SOFTWARE\WOW6432Node\Valve\Steam")
                    .ok()?;
                text(&key, "InstallPath")
            })
            .map(PathBuf::from)
    }

    /// Launchers that keep one registry key with a folder per game.
    fn registry_games(
        path: &str,
        launcher: Launcher,
        folder_value: &str,
        name_value: &str,
    ) -> Vec<Candidate> {
        subkeys(&RegKey::predef(HKEY_LOCAL_MACHINE), path)
            .into_iter()
            .filter_map(|(key_name, key)| {
                let folder = PathBuf::from(text(&key, folder_value)?);
                Some(Candidate::new(
                    launcher,
                    text(&key, name_value).unwrap_or(key_name),
                    folder,
                ))
            })
            .collect()
    }

    fn ubisoft_games() -> Vec<Candidate> {
        let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
        subkeys(&machine, r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs")
            .into_iter()
            .filter_map(|(id, key)| {
                let folder = PathBuf::from(text(&key, "InstallDir")?);
                let name = machine
                    .open_subkey(format!(
                        r"SOFTWARE\WOW6432Node\{UNINSTALL}\Uplay Install {id}"
                    ))
                    .ok()
                    .and_then(|entry| text(&entry, "DisplayName"))
                    .unwrap_or_else(|| folder_name(&folder));
                Some(Candidate::new(Launcher::Ubisoft, name, folder))
            })
            .collect()
    }

    fn uninstall_games() -> Vec<Candidate> {
        let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
        [
            format!(r"SOFTWARE\WOW6432Node\{UNINSTALL}"),
            format!(r"SOFTWARE\{UNINSTALL}"),
        ]
        .iter()
        .flat_map(|path| subkeys(&machine, path))
        .filter_map(|(_, key)| {
            let launcher = uninstall_launcher(&text(&key, "UninstallString")?)?;
            let folder = PathBuf::from(text(&key, "InstallLocation")?);
            let name = text(&key, "DisplayName").unwrap_or_else(|| folder_name(&folder));
            Some(Candidate::new(launcher, name, folder))
        })
        .collect()
    }

    /// Roots of the built-in drives. Network and removable drives are left out:
    /// they can block for a long time.
    fn fixed_drives() -> Vec<PathBuf> {
        const DRIVE_FIXED: u32 = 3;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLogicalDrives() -> u32;
            fn GetDriveTypeW(root: *const u16) -> u32;
        }
        // SAFETY: no arguments and no preconditions.
        let present = unsafe { GetLogicalDrives() };
        ('A'..='Z')
            .enumerate()
            .filter(|(bit, _)| present & (1 << bit) != 0)
            .map(|(_, letter)| format!("{letter}:\\"))
            .filter(|root| {
                let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
                // SAFETY: `wide` is null-terminated and outlives the call.
                unsafe { GetDriveTypeW(wide.as_ptr()) == DRIVE_FIXED }
            })
            .map(PathBuf::from)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("nvoxide-games-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("temp dir");
            Self(path)
        }

        fn file(&self, path: &str, content: impl AsRef<[u8]>) -> PathBuf {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().expect("parent")).expect("create");
            fs::write(&path, content).expect("write");
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn steam_games_come_from_every_library() {
        let steam = TempDir::new("steam");
        let library = TempDir::new("steam-library");
        let escaped = library.0.to_string_lossy().replace('\\', "\\\\");
        steam.file(
            r"steamapps\libraryfolders.vdf",
            format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{escaped}\"\n\t\t\"label\"\t\t\"\"\n\t}}\n}}\n"),
        );
        steam.file(
            r"steamapps\appmanifest_228980.acf",
            "\"AppState\"\n{\n\t\"appid\"\t\t\"228980\"\n\t\"installdir\"\t\t\"Steamworks Shared\"\n}\n",
        );
        library.file(
            r"steamapps\appmanifest_7.acf",
            "\"AppState\"\n{\n\t\"appid\"\t\t\"7\"\n\t\"name\"\t\t\"The \\\"Quoted\\\" Game™\"\n\t\"installdir\"\t\t\"Quoted\"\n}\n",
        );
        assert_eq!(
            steam_games(&steam.0),
            [Candidate::new(
                Launcher::Steam,
                "The \"Quoted\" Game™".into(),
                library.0.join(r"steamapps\common\Quoted"),
            )]
        );
    }

    #[test]
    fn epic_lists_games_but_not_the_engine_or_damaged_manifests() {
        let manifests = TempDir::new("epic");
        manifests.file(
            "a.item",
            r#"{"DisplayName":"Alan Wake 2","InstallLocation":"D:\\Epic\\AlanWake2","AppCategories":["public","games"]}"#,
        );
        manifests.file(
            "b.item",
            r#"{"DisplayName":"Unreal Engine","InstallLocation":"D:\\UE","AppCategories":["engines"]}"#,
        );
        manifests.file("c.item", r#"{"DisplayName":"#);
        let games = epic_games(&manifests.0);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "Alan Wake 2");
        assert_eq!(games[0].folder, Path::new(r"D:\Epic\AlanWake2"));
    }

    #[test]
    fn the_newest_line_of_epics_journal_counts() {
        let journal = r#"{"version":1,"entries":3}
{"installationId":"a","dir":"D:\\Old","artifactId":"One"}
{"installationId":"b","dir":"D:\\Removed","artifactId":"Two"}
{"installationId":"a","dir":"D:\\GTAVEnhanced","artifactId":"One"}
{"installationId":"b","deleted":true}
{"installationId":"c","dir":"D:\\Fortnite","artifactId":"Three"}
{"installationId":"d","dir":"D:\\Cut o"#;
        let games = epic_journal_games(journal, |artifact| {
            (artifact == "One").then(|| "GTA V Enhanced".into())
        });
        assert_eq!(
            games,
            [
                Candidate::new(
                    Launcher::Epic,
                    "GTA V Enhanced".into(),
                    r"D:\GTAVEnhanced".into()
                ),
                Candidate::new(
                    Launcher::Epic,
                    folder_name(Path::new(r"D:\Fortnite")),
                    r"D:\Fortnite".into()
                ),
            ]
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn started_games_join_their_launcher_or_stand_alone() {
        let folder = TempDir::new("started");
        let deep = folder.file("Steam/Game/1/2/3/4/5/6/7/deep.exe", "");
        let alone = folder.file("Stuff/crysis.exe", "");
        folder.file("Stuff/other.exe", "");
        let mut games = vec![Candidate::new(
            Launcher::Steam,
            "Game".into(),
            folder.0.join(r"Steam\Game"),
        )];
        let shouting = PathBuf::from(alone.to_string_lossy().to_uppercase());
        // Windows and the folder search can spell the same path differently.
        let near = folder.file("Steam/Game/game.exe", "");
        let near_again = PathBuf::from(near.to_string_lossy().to_uppercase().replace('\\', "/"));
        let removed = folder.0.join("removed.exe");
        add_started_games(
            &mut games,
            vec![
                deep.clone(),
                near_again,
                alone.clone(),
                shouting,
                removed,
                r"\\server\share\game.exe".into(),
            ],
        );
        assert_eq!(games.len(), 3);
        assert_eq!(
            (games[1].launcher, games[1].name.as_str()),
            (Launcher::Other, "crysis")
        );
        let found: Vec<Vec<PathBuf>> = games.into_iter().map(Candidate::executables).collect();
        assert_eq!(found, [vec![near, deep], vec![alone], vec![]]);
    }

    #[test]
    fn only_packages_with_a_game_config_are_games() {
        let package = TempDir::new("package");
        assert_eq!(package_game("Some.App_1.0_x64__id", &package.0), None);
        package.file(
            "MicrosoftGame.config",
            r#"<?xml version="1.0"?><Game configVersion="1"><Identity Name="X"/><ShellVisuals DefaultDisplayName="Tom &amp; Co"/></Game>"#,
        );
        assert_eq!(
            package_game("Some.App_1.0_x64__id", &package.0)
                .expect("game")
                .name,
            "Tom & Co"
        );
        package.file(
            "MicrosoftGame.config",
            r#"<Game><ShellVisuals DefaultDisplayName="ms-resource:Name"/></Game>"#,
        );
        assert_eq!(
            package_game("Some.App_1.0_x64__id", &package.0)
                .expect("game")
                .name,
            "Some.App"
        );
    }

    #[test]
    fn xbox_folders_need_game_content() {
        let drive = TempDir::new("xbox");
        let mut root = b"RGBX\x01\x00\x00\x00".to_vec();
        root.extend("XboxGames\0".encode_utf16().flat_map(u16::to_le_bytes));
        drive.file(".GamingRoot", &root);
        drive.file("XboxGames/Halo Infinite/Content/HaloInfinite.exe", "");
        drive.file("XboxGames/GameSave/wgs/save", "");
        let games = xbox_games(&drive.0);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "Halo Infinite");
        assert!(gaming_root_folders(b"other data").is_empty());
        assert!(gaming_root_folders(b"RGBX").is_empty());
    }

    #[test]
    fn uninstall_entries_name_their_launcher() {
        let blizzard = r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=enUS --uid=heroes --displayname="Heroes of the Storm""#;
        assert_eq!(uninstall_launcher(blizzard), Some(Launcher::BattleNet));
        let itself = r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=enUS --uid=battle.net"#;
        assert_eq!(uninstall_launcher(itself), None);
        let ea = r#""C:\Program Files\Common Files\EAInstaller\Apex\Cleanup.exe" uninstall_game"#;
        assert_eq!(uninstall_launcher(ea), Some(Launcher::Ea));
        assert_eq!(
            uninstall_launcher(r"C:\Program Files\Editor\uninstall.exe"),
            None
        );
    }

    #[test]
    fn executables_are_found_without_helper_programs() {
        let game = TempDir::new("exes");
        let main = game.file("Game/Binaries/Win64/Game-Win64-Shipping.EXE", "");
        let launcher = game.file("start.exe", "");
        game.file("_CommonRedist/vcredist/setup.exe", "");
        game.file("a/b/c/d/e/f/too_deep.exe", "");
        game.file("readme.txt", "");
        game.file("Engine/Binaries/Win64/CrashReportClient.exe", "");
        game.file("GameLauncher.exe", "");
        let bandicoot = game.file("CrashBandicoot.exe", "");
        let mut expected = vec![main, launcher, bandicoot];
        expected.sort();
        assert_eq!(find_executables(&game.0), expected);
        assert!(find_executables(&game.0.join("missing")).is_empty());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn one_folder_is_one_game() {
        let candidate =
            |launcher, folder: &str| Candidate::new(launcher, "x".into(), folder.into());
        let games = without_duplicates(vec![
            candidate(Launcher::Steam, r"D:\SteamLibrary\steamapps\common\Game"),
            candidate(Launcher::Ea, r"d:/steamlibrary/steamapps/common/game/"),
            candidate(Launcher::Ubisoft, r"D:\"),
            candidate(Launcher::Gog, r"relative\folder"),
            candidate(Launcher::Epic, r"\\server\share\Game"),
        ]);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].launcher, Launcher::Steam);
    }

    #[test]
    fn the_library_follows_a_search_and_ignores_older_answers() {
        let game = |launcher, name: &str| InstalledGame {
            launcher,
            name: name.into(),
            executables: vec![name.into()],
        };
        let mut library = GameLibrary::new();
        assert!(library.is_outdated() && !library.is_searching());

        let (tx, rx) = mpsc::channel();
        library.start_search(rx);
        assert!(library.is_searching() && !library.is_outdated());
        assert!(library.poll().is_none());
        tx.send(game(Launcher::Steam, "Doom")).expect("send");
        let (first, _) = library.poll().expect("one new game");
        tx.send(game(Launcher::Gog, "Doom GOG")).expect("send");
        tx.send(game(Launcher::Epic, "Nameless")).expect("send");
        drop(tx);
        let (second, executables) = library.poll().expect("two new games");
        assert_eq!((second.first, executables.len()), (1, 2));

        library.on_matched(first, Ok(vec![vec![Some("Doom".into())]]));
        assert!(library.is_searching(), "two games are still open");
        library.on_matched(second, Ok(vec![vec![Some("DOOM".into())], vec![None]]));
        assert!(!library.is_searching());
        assert_eq!(library.launchers_of("doom"), Some("Steam, GOG"));
        assert_eq!(library.without_profile(), ["Nameless"]);

        // The profile lost its application: a new lookup replaces the answer.
        let (all, executables) = library.lookup_all().expect("all games");
        assert_eq!(executables.len(), 3);
        library.on_matched(all, Ok(vec![vec![None], vec![None], vec![None]]));
        assert_eq!(library.launchers_of("Doom"), None);

        library.start_search(mpsc::channel().1);
        library.on_matched(all, Ok(vec![vec![Some("Doom".into())]]));
        assert_eq!(
            library.launchers_of("Doom"),
            None,
            "answer to an earlier search"
        );
    }

    /// Prints what is found on this PC and which profiles the driver assigns:
    /// `cargo test live_detection -- --ignored --nocapture`. Only reads.
    #[test]
    #[ignore = "depends on the games and the driver of this PC"]
    fn live_detection_report() {
        let started = std::time::Instant::now();
        let games: Vec<InstalledGame> = detect_async(egui::Context::default(), false)
            .into_iter()
            .collect();
        println!("{} games in {:?}", games.len(), started.elapsed());
        let mut backend = crate::driver::open_backend(false).expect("driver");
        let started = std::time::Instant::now();
        let paths: Vec<Vec<PathBuf>> = games.iter().map(|game| game.executables.clone()).collect();
        let profiles = backend.find_profiles_by_path(&paths).expect("lookup");
        println!("driver lookup in {:?}", started.elapsed());
        for (game, profiles) in games.iter().zip(profiles) {
            println!("{:<10} {}", game.launcher.label(), game.name);
            for (path, profile) in game.executables.iter().zip(&profiles) {
                println!("             {} -> {profile:?}", folder_name(path));
            }
        }
    }
}
