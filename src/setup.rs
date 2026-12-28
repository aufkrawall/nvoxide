//! Installs and removes nvoxide.
//!
//! `nvoxide-<version>-windows-x64-setup.exe` is `nvoxide.exe` with the documents appended by
//! `build.py`. A program that finds such an attachment on itself is the setup; it installs
//! itself without the attachment. The installed program removes itself with `-uninstall`.
//!
//! The window (`setup_ui.rs`) runs with the rights of the user. The changes are made by a
//! second process with administrator rights and without a window, which is the same as a
//! silent run (`/S`). It reports its result through the exit code.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
};

use crate::win32::{self, CommonFolder};

const PROGRAM: &str = "nvoxide.exe";
const SHORTCUT: &str = "nvoxide.lnk";
/// All other files of an installation. The uninstaller removes exactly these.
const DOCUMENTS: [&str; 4] = [
    "README.md",
    "LICENSE",
    "THIRD-PARTY-NOTICES.md",
    "THIRD-PARTY-LICENSES.txt",
];

/// At the end of a setup file, after the size of the program and of each document, all as
/// 64-bit numbers. `build.py` writes the same.
const MARK: &[u8; 16] = b"nvoxide setup 01";
const SIZES: usize = 1 + DOCUMENTS.len();
const FOOTER: usize = SIZES * 8 + MARK.len();

const ERROR_SHARING_VIOLATION: i32 = 32;

/// What failed. The number is a part of the exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Arguments = 1,
    ReadSetup,
    FindFolders,
    CheckRunning,
    WriteFiles,
    Register,
    Shortcuts,
    RemoveFiles,
    Permission,
    Launch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failure {
    pub step: Step,
    /// Error number of Windows, or 0.
    pub code: u16,
}

impl Failure {
    fn new(step: Step, error: &io::Error) -> Self {
        let code = error.raw_os_error().unwrap_or(0);
        Self {
            step,
            code: u16::try_from(code).unwrap_or(0),
        }
    }

    fn exit_code(self) -> i32 {
        (self.step as i32) << 16 | i32::from(self.code)
    }

    fn from_exit_code(code: u32) -> Option<Self> {
        use Step::*;
        let step = [
            Arguments,
            ReadSetup,
            FindFolders,
            CheckRunning,
            WriteFiles,
            Register,
            Shortcuts,
            RemoveFiles,
            Permission,
            Launch,
        ]
        .into_iter()
        .find(|step| *step as u32 == code >> 16)?;
        Some(Self {
            step,
            code: code as u16,
        })
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.step == Step::CheckRunning && i32::from(self.code) == ERROR_SHARING_VIOLATION {
            return f.write_str("nvoxide is still running. Close it and try again.");
        }
        f.write_str(match self.step {
            Step::Arguments => "The setup does not know one of its arguments.",
            Step::ReadSetup => "The setup file is damaged. Download it again.",
            Step::FindFolders => "The folders for programs were not found.",
            Step::CheckRunning => "The installed program cannot be replaced.",
            Step::WriteFiles => "The program files could not be written.",
            Step::Register => "The entry in the list of installed apps could not be changed.",
            Step::Shortcuts => "The shortcuts could not be changed.",
            Step::RemoveFiles => "The program files could not be removed.",
            Step::Permission => "Windows did not start the setup with administrator rights.",
            Step::Launch => "nvoxide is installed, but it could not be started.",
        })?;
        if self.code != 0 {
            let reason = io::Error::from_raw_os_error(self.code.into());
            write!(f, "\n{reason}")?;
        }
        Ok(())
    }
}

/// Adds the step to an error of Windows.
trait During<T> {
    fn during(self, step: Step) -> Result<T, Failure>;
}

impl<T> During<T> for io::Result<T> {
    fn during(self, step: Step) -> Result<T, Failure> {
        self.map_err(|error| Failure::new(step, &error))
    }
}

/// The running setup file. As long as it is open, nobody can replace or rename it. Otherwise,
/// another program could exchange it before it is started with administrator rights.
pub struct SetupFile {
    file: File,
    sizes: [u64; SIZES],
}

impl SetupFile {
    /// `None` if this program is not a setup.
    pub fn of_this_program() -> Option<Self> {
        Self::open(&std::env::current_exe().ok()?)
    }

    fn open(path: &Path) -> Option<Self> {
        const FILE_SHARE_READ: u32 = 1;
        let mut file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)
            .ok()?;
        let end = file.seek(SeekFrom::End(-(FOOTER as i64))).ok()?;
        let mut footer = [0; FOOTER];
        file.read_exact(&mut footer).ok()?;
        let numbers = footer.strip_suffix(MARK)?;
        let mut sizes = [0; SIZES];
        for (size, bytes) in sizes.iter_mut().zip(numbers.as_chunks::<8>().0) {
            *size = u64::from_le_bytes(*bytes);
        }
        let total = sizes
            .iter()
            .try_fold(0u64, |sum, size| sum.checked_add(*size));
        (total == Some(end)).then_some(Self { file, sizes })
    }

    /// The program and the documents, in the order of `DOCUMENTS`.
    fn contents(&mut self) -> io::Result<Vec<Vec<u8>>> {
        self.file.rewind()?;
        let mut contents = Vec::new();
        for size in self.sizes {
            // `open` has compared the sizes with the size of the file.
            let mut bytes = vec![0; size as usize];
            self.file.read_exact(&mut bytes)?;
            contents.push(bytes);
        }
        Ok(contents)
    }
}

/// Where everything goes.
#[derive(Clone)]
pub struct Places {
    folder: PathBuf,
    start_menu: PathBuf,
    desktop: PathBuf,
    /// Entry in the list of installed apps.
    key: String,
    /// In a folder and a registry key of the user.
    mock: bool,
}

impl Places {
    pub fn find(mock: bool) -> Result<Self, Failure> {
        if mock {
            return Ok(Self::below(
                &std::env::temp_dir().join("nvoxide-mock-setup"),
                "nvoxide-mock-setup",
            ));
        }
        let folder = |which| win32::common_folder(which).during(Step::FindFolders);
        Ok(Self {
            folder: folder(CommonFolder::ProgramFiles)?.join("nvoxide"),
            start_menu: folder(CommonFolder::StartMenu)?,
            desktop: folder(CommonFolder::Desktop)?,
            key: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\nvoxide".into(),
            mock: false,
        })
    }

    /// For tests: everything in one folder and in a key of the user.
    fn below(root: &Path, key: &str) -> Self {
        Self {
            folder: root.join(r"Program Files\nvoxide"),
            start_menu: root.join("Start menu"),
            desktop: root.join("Desktop"),
            key: format!(r"Software\{key}"),
            mock: true,
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn program(&self) -> PathBuf {
        self.folder.join(PROGRAM)
    }

    fn registry(&self) -> RegKey {
        RegKey::predef(if self.mock {
            HKEY_CURRENT_USER
        } else {
            HKEY_LOCAL_MACHINE
        })
    }

    pub fn installed_version(&self) -> Option<String> {
        let key = self.registry().open_subkey(&self.key).ok()?;
        key.get_value("DisplayVersion").ok()
    }

    fn check_not_running(&self) -> Result<(), Failure> {
        // Windows does not open a running program for writing.
        match OpenOptions::new().write(true).open(self.program()) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
        .during(Step::CheckRunning)
    }

    fn register(&self, size: usize) -> io::Result<()> {
        let (key, _) = self.registry().create_subkey(&self.key)?;
        let program = self.program();
        let mock = if self.mock { " -mock" } else { "" };
        let uninstall = format!("\"{}\" -uninstall{mock}", program.display());
        for (name, value) in [
            ("DisplayName", "nvoxide"),
            ("DisplayVersion", env!("CARGO_PKG_VERSION")),
            ("Publisher", "aufkrawall"),
            ("URLInfoAbout", env!("CARGO_PKG_REPOSITORY")),
            ("DisplayIcon", &program.to_string_lossy()),
            ("InstallLocation", &self.folder.to_string_lossy()),
            ("UninstallString", &uninstall),
            ("QuietUninstallString", &format!("{uninstall} /S")),
        ] {
            key.set_value(name, &value)?;
        }
        for (name, value) in [
            ("NoModify", 1),
            ("NoRepair", 1),
            ("EstimatedSize", (size / 1024) as u32),
        ] {
            key.set_value(name, &value)?;
        }
        Ok(())
    }

    fn set_shortcut(&self, folder: &Path, wanted: bool) -> io::Result<()> {
        let path = folder.join(SHORTCUT);
        if wanted {
            fs::create_dir_all(folder)?;
            win32::write_shortcut(&path, &self.program(), env!("CARGO_PKG_DESCRIPTION"))
        } else {
            remove_if_present(&path)
        }
    }
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub start_menu: bool,
    pub desktop: bool,
    pub launch: bool,
}

impl Options {
    /// An update keeps the shortcuts as they are.
    pub fn suggested(places: &Places) -> Self {
        let update = places.installed_version().is_some();
        Self {
            start_menu: !update || places.start_menu.join(SHORTCUT).exists(),
            desktop: update && places.desktop.join(SHORTCUT).exists(),
            launch: false,
        }
    }
}

pub fn install(setup: &mut SetupFile, places: &Places, options: Options) -> Result<(), Failure> {
    let update = places.installed_version().is_some();
    let result = install_files(setup, places, options);
    if result.is_err() && !update {
        // Nothing useful is left of a first installation that failed.
        let _ = remove(places);
    }
    result?;
    if options.launch {
        let mut program = std::process::Command::new(places.program());
        if places.mock {
            program.arg("-mock");
        }
        program.spawn().during(Step::Launch)?;
    }
    Ok(())
}

fn install_files(setup: &mut SetupFile, places: &Places, options: Options) -> Result<(), Failure> {
    let contents = setup.contents().during(Step::ReadSetup)?;
    places.check_not_running()?;
    fs::create_dir_all(&places.folder).during(Step::WriteFiles)?;
    for (name, bytes) in [PROGRAM].iter().chain(&DOCUMENTS).zip(&contents) {
        // Written completely before it replaces the old file.
        let new = places.folder.join(format!("{name}.new"));
        fs::write(&new, bytes)
            .and_then(|()| fs::rename(&new, places.folder.join(name)))
            .inspect_err(|_| drop(fs::remove_file(&new)))
            .during(Step::WriteFiles)?;
    }
    let size = contents.iter().map(Vec::len).sum();
    places.register(size).during(Step::Register)?;
    places
        .set_shortcut(&places.start_menu, options.start_menu)
        .and_then(|()| places.set_shortcut(&places.desktop, options.desktop))
        .during(Step::Shortcuts)
}

/// Removes what `install` made. Other files in the folder stay, such as setting catalogs of
/// the user.
pub fn remove(places: &Places) -> Result<(), Failure> {
    places
        .set_shortcut(&places.start_menu, false)
        .and_then(|()| places.set_shortcut(&places.desktop, false))
        .during(Step::Shortcuts)?;
    remove_program(places).during(Step::RemoveFiles)?;
    for name in DOCUMENTS {
        remove_if_present(&places.folder.join(name)).during(Step::RemoveFiles)?;
    }
    let _ = fs::remove_dir(&places.folder);
    // Last, so that a failed attempt can be repeated.
    match places.registry().delete_subkey_all(&places.key) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
    .during(Step::Register)
}

/// The uninstaller is the installed program. Windows does not delete a running program, but it
/// can be moved out of the folder and deleted at the next restart.
fn remove_program(places: &Places) -> io::Result<()> {
    let program = places.program();
    if remove_if_present(&program).is_ok() {
        return Ok(());
    }
    let mut moved = places.folder.clone();
    moved.set_extension(format!("{}.old", std::process::id()));
    fs::rename(&program, &moved)?;
    // Without it, only an unused file stays. A test cannot do it without administrator rights.
    let _ = win32::delete_at_restart(&moved);
    Ok(())
}

/// The part of the command line that belongs to the setup.
#[derive(Debug, Default, PartialEq, Eq)]
struct Arguments {
    uninstall: bool,
    silent: bool,
    mock: bool,
    start_menu: Option<bool>,
    desktop: Option<bool>,
    launch: bool,
    help: bool,
}

impl Arguments {
    fn parse(arguments: &[String]) -> Option<Self> {
        let mut parsed = Self::default();
        for argument in arguments {
            match argument.to_ascii_lowercase().as_str() {
                "-uninstall" => parsed.uninstall = true,
                "/s" | "-silent" => parsed.silent = true,
                "-mock" => parsed.mock = true,
                "-startmenu" => parsed.start_menu = Some(true),
                "-nostartmenu" => parsed.start_menu = Some(false),
                "-desktop" => parsed.desktop = Some(true),
                "-nodesktop" => parsed.desktop = Some(false),
                "-launch" => parsed.launch = true,
                "-h" | "--help" | "/?" => parsed.help = true,
                _ => return None,
            }
        }
        Some(parsed)
    }
}

const HELP: &str = "nvoxide setup

  /S             Install without a window; the exit code is 0 on success
  -noStartMenu   No shortcut in the Start menu
  -desktop       Shortcut on the desktop
  -launch        Start nvoxide afterwards
  -mock          Try the setup in a temporary folder, without administrator rights

An update keeps the existing shortcuts. To remove nvoxide, use Windows' list of installed
apps or run the installed program with -uninstall, and /S for no window.";

/// What the window and the silent mode do.
pub enum Task {
    Install(SetupFile, Options),
    Uninstall,
}

impl Task {
    /// Runs in the process that the user started. Asks for administrator rights if needed.
    pub fn run(&mut self, places: &Places) -> Result<(), Failure> {
        if places.mock || win32::is_user_admin() {
            match self {
                Self::Install(setup, options) => install(setup, places, *options)?,
                Self::Uninstall => remove(places)?,
            }
        } else {
            let program = std::env::current_exe().during(Step::Permission)?;
            let code = win32::run_as_admin_and_wait(&program, &self.arguments(), None)
                .during(Step::Permission)?;
            if code != 0 {
                let unknown = Failure {
                    step: Step::Permission,
                    code: 0,
                };
                return Err(Failure::from_exit_code(code).unwrap_or(unknown));
            }
        }
        // In this process, because the file type is registered for the user.
        if matches!(self, Self::Uninstall) && !places.mock && crate::file_assoc::unregister() {
            crate::file_assoc::notify_shell_changed();
        }
        Ok(())
    }

    fn arguments(&self) -> String {
        let Self::Install(_, options) = self else {
            return "-uninstall /S".into();
        };
        let mut arguments = vec!["/S"];
        arguments.push(["-noStartMenu", "-startMenu"][usize::from(options.start_menu)]);
        arguments.push(["-noDesktop", "-desktop"][usize::from(options.desktop)]);
        if options.launch {
            arguments.push("-launch");
        }
        arguments.join(" ")
    }
}

/// Runs the setup if this program is one or was called to remove itself. Returns the exit
/// code then, and `None` if nvoxide itself is to start.
pub fn run() -> Option<i32> {
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let uninstall = arguments
        .iter()
        .any(|argument| argument.eq_ignore_ascii_case("-uninstall"));
    let setup = SetupFile::of_this_program();
    if !uninstall && setup.is_none() {
        return None;
    }
    // The setup is in the download folder. It must not load a library that is also there.
    win32::load_libraries_only_from_system();
    let result = run_with(&arguments, setup.filter(|_| !uninstall));
    Some(match result {
        Ok(()) => 0,
        Err(failure) => {
            eprintln!("nvoxide setup: {failure}");
            failure.exit_code()
        }
    })
}

fn run_with(arguments: &[String], setup: Option<SetupFile>) -> Result<(), Failure> {
    let Some(arguments) = Arguments::parse(arguments) else {
        eprintln!("{HELP}");
        return Err(Failure {
            step: Step::Arguments,
            code: 0,
        });
    };
    if arguments.help {
        println!("{HELP}");
        return Ok(());
    }
    let places = Places::find(arguments.mock)?;
    let mut task = match setup {
        Some(setup) => {
            let suggested = Options::suggested(&places);
            Task::Install(
                setup,
                Options {
                    start_menu: arguments.start_menu.unwrap_or(suggested.start_menu),
                    desktop: arguments.desktop.unwrap_or(suggested.desktop),
                    launch: arguments.launch || !arguments.silent,
                },
            )
        }
        None => Task::Uninstall,
    };
    if arguments.silent {
        return task.run(&places);
    }
    if let Err(error) = crate::setup_ui::show(places, task) {
        win32::show_warning("nvoxide", &format!("The setup could not start:\n\n{error}"));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A folder and a registry key that are removed at the end.
    pub(crate) struct Sandbox {
        root: PathBuf,
        pub places: Places,
    }

    impl Sandbox {
        pub fn new(name: &str) -> Self {
            let name = format!("nvoxide-test-{name}-{}", std::process::id());
            let root = std::env::temp_dir().join(&name);
            fs::create_dir_all(&root).expect("test folder");
            let places = Places::below(&root, &name);
            Self { root, places }
        }

        pub fn setup(&self, program: &[u8]) -> SetupFile {
            let path = self.root.join("setup.exe");
            let mut bytes = program.to_vec();
            for name in DOCUMENTS {
                bytes.extend(name.as_bytes());
            }
            let sizes = std::iter::once(program.len()).chain(DOCUMENTS.map(str::len));
            bytes.extend(sizes.flat_map(|size| (size as u64).to_le_bytes()));
            bytes.extend(MARK);
            fs::write(&path, bytes).expect("setup file");
            SetupFile::open(&path).expect("a setup")
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
            let _ = self.places.registry().delete_subkey_all(&self.places.key);
        }
    }

    const SHORTCUTS: Options = Options {
        start_menu: true,
        desktop: true,
        launch: false,
    };

    #[test]
    fn installs_updates_and_removes_without_leftovers() {
        let sandbox = Sandbox::new("cycle");
        let places = &sandbox.places;
        let first = Options::suggested(places);
        assert!(first.start_menu && !first.desktop);

        install(&mut sandbox.setup(b"old program"), places, SHORTCUTS).expect("install");
        assert_eq!(fs::read(places.program()).unwrap(), b"old program");
        for name in DOCUMENTS {
            let text = fs::read_to_string(places.folder.join(name)).unwrap();
            assert_eq!(text, name);
        }
        assert_eq!(
            places.installed_version().as_deref(),
            Some(env!("CARGO_PKG_VERSION"))
        );
        for folder in [&places.start_menu, &places.desktop] {
            let target = win32::shortcut_target(&folder.join(SHORTCUT)).unwrap();
            assert_eq!(target, places.program());
        }

        // The user removed one shortcut. An update must not bring it back.
        fs::remove_file(places.start_menu.join(SHORTCUT)).unwrap();
        let update = Options::suggested(places);
        assert!(!update.start_menu && update.desktop);
        install(&mut sandbox.setup(b"new"), places, update).expect("update");
        assert_eq!(fs::read(places.program()).unwrap(), b"new");
        assert_eq!(fs::read_dir(&places.folder).unwrap().count(), SIZES);

        remove(places).expect("remove");
        assert!(!places.folder.exists());
        assert!(!places.desktop.join(SHORTCUT).exists());
        assert_eq!(places.installed_version(), None);
        remove(places).expect("nothing to remove is no error");
    }

    #[test]
    fn files_of_the_user_stay() {
        let sandbox = Sandbox::new("own-files");
        let places = &sandbox.places;
        install(&mut sandbox.setup(b"program"), places, SHORTCUTS).expect("install");
        let own = places.folder.join("CustomSettingNames.xml");
        fs::write(&own, "mine").unwrap();
        remove(places).expect("remove");
        let left: Vec<PathBuf> = fs::read_dir(&places.folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(left, [own]);
    }

    /// With a real running program: a copy of a small one from Windows.
    #[test]
    fn a_running_program_is_not_replaced_but_can_be_removed() {
        let sandbox = Sandbox::new("running");
        let places = &sandbox.places;
        let windows = std::env::var("SystemRoot").unwrap();
        let program = fs::read(Path::new(&windows).join(r"System32\sort.exe")).unwrap();
        install(&mut sandbox.setup(&program), places, SHORTCUTS).expect("install");
        let mut running = std::process::Command::new(places.program())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("start the installed program");

        let update = install(&mut sandbox.setup(b"new"), places, SHORTCUTS);
        let unchanged = fs::read(places.program()).unwrap() == program;
        let removed = remove(places);
        // Waits for its input until the pipe is closed.
        drop(running.stdin.take());
        running.wait().unwrap();

        let failure = update.unwrap_err();
        assert_eq!(failure.step, Step::CheckRunning);
        assert!(failure.to_string().contains("still running"), "{failure}");
        assert!(unchanged);
        assert_eq!(removed, Ok(()));
        assert!(!places.folder.exists());
    }

    #[test]
    fn a_failed_first_installation_leaves_nothing() {
        let sandbox = Sandbox::new("failed");
        let places = &sandbox.places;
        // A file where the folder for the shortcut should be.
        fs::write(&places.start_menu, "").unwrap();
        let result = install(&mut sandbox.setup(b"program"), places, SHORTCUTS);
        assert_eq!(result.unwrap_err().step, Step::Shortcuts);
        fs::remove_file(&places.start_menu).unwrap();
        remove(places).expect("remove");
        assert!(!places.folder.exists());
        assert_eq!(places.installed_version(), None);
    }

    #[test]
    fn only_complete_setup_files_are_accepted() {
        let sandbox = Sandbox::new("format");
        drop(sandbox.setup(b"program"));
        let path = sandbox.root.join("setup.exe");
        let good = fs::read(&path).unwrap();
        let mut longer = good.clone();
        longer.insert(0, 0);
        let mut overflow = good.clone();
        let at = good.len() - FOOTER;
        overflow[at..at + 8].fill(0xFF);
        let shorter = &good[..good.len() - 1];
        for bad in [&longer[..], &overflow, &good[1..], shorter, b"", b"MZ"] {
            fs::write(&path, bad).unwrap();
            assert!(SetupFile::open(&path).is_none());
        }
        assert!(SetupFile::of_this_program().is_none());
    }

    #[test]
    fn an_open_setup_file_cannot_be_exchanged() {
        let sandbox = Sandbox::new("pinned");
        let path = sandbox.root.join("setup.exe");
        let _open = sandbox.setup(b"program");
        assert!(fs::write(&path, "other").is_err());
        assert!(fs::rename(&path, sandbox.root.join("moved.exe")).is_err());
        assert!(fs::remove_file(&path).is_err());
    }

    #[test]
    fn the_exit_code_carries_the_failure() {
        for failure in [
            Failure {
                step: Step::Arguments,
                code: 0,
            },
            Failure {
                step: Step::Permission,
                code: 1223,
            },
        ] {
            let code = failure.exit_code() as u32;
            assert_ne!(code, 0);
            assert_eq!(Failure::from_exit_code(code), Some(failure));
        }
        // A crash.
        assert_eq!(Failure::from_exit_code(0xC000_0005), None);
    }

    #[test]
    fn the_second_process_gets_the_choices() {
        let sandbox = Sandbox::new("arguments");
        for (start_menu, desktop, launch) in [(true, false, true), (false, true, false)] {
            let options = Options {
                start_menu,
                desktop,
                launch,
            };
            let task = Task::Install(sandbox.setup(b"program"), options);
            let line: Vec<String> = task.arguments().split(' ').map(String::from).collect();
            let expected = Arguments {
                silent: true,
                start_menu: Some(start_menu),
                desktop: Some(desktop),
                launch,
                ..Arguments::default()
            };
            assert_eq!(Arguments::parse(&line), Some(expected));
        }
        assert_eq!(Arguments::parse(&["-instal".into()]), None);
    }
}
