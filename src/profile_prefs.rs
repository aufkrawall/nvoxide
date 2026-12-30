//! Favorite game profiles, the list shown in the profile picker, and other choices that only
//! nvoxide knows.
//!
//! Stored in `nvoxide.xml` next to the active `settings.xml`, not inside it: the
//! original application drops elements it does not know when it saves that file.

use std::{collections::HashSet, path::PathBuf};

use quick_xml::{de::from_str, se::to_string};
use serde::{Deserialize, Serialize};

use crate::{
    games::GameLibrary,
    model::ProfileSummary,
    settings::{self, GLOBAL_PROFILE_NAME, StringList},
};

/// Which profiles the picker lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProfileFilter {
    #[default]
    All,
    Favorites,
    /// Profiles of the games installed on this PC.
    Installed,
    /// User profiles and profiles with changed settings or added applications.
    Modified,
}

impl ProfileFilter {
    /// Unknown values, for example from a newer version, fall back to `All`.
    fn parse(raw: &str) -> Self {
        [Self::Favorites, Self::Installed, Self::Modified]
            .into_iter()
            .find(|filter| raw.eq_ignore_ascii_case(filter.as_str()))
            .unwrap_or_default()
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Favorites => "Favorites",
            Self::Installed => "Installed",
            Self::Modified => "Modified",
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename = "NvoxideSettings", rename_all = "PascalCase", default)]
struct Document {
    favorite_profiles: StringList,
    profile_filter: String,
    description_collapsed: bool,
    setting_view: String,
}

pub fn is_global_profile(name: &str) -> bool {
    name.eq_ignore_ascii_case(GLOBAL_PROFILE_NAME)
}

/// The driver has profiles whose names differ only in upper and lower case. Only the global one
/// is known by two spellings.
pub fn is_same_profile(a: &str, b: &str) -> bool {
    a == b || (is_global_profile(a) && is_global_profile(b))
}

#[derive(Debug, Default)]
pub struct ProfilePrefs {
    path: PathBuf,
    /// Names as the driver reported them, in the order they were added. A name
    /// stays here while its profile is missing, for example until a reinstalled
    /// driver has its profiles back.
    favorites: Vec<String>,
    names: HashSet<String>,
    filter: ProfileFilter,
    description_collapsed: bool,
    setting_view: String,
}

impl ProfilePrefs {
    pub fn load() -> Self {
        Self::load_from(settings::sibling_data_file("nvoxide.xml"))
    }

    pub(crate) fn load_from(path: PathBuf) -> Self {
        let document: Document =
            settings::read_document(&path, |text| from_str(text).ok()).unwrap_or_default();
        let mut prefs = Self {
            path,
            filter: ProfileFilter::parse(&document.profile_filter),
            description_collapsed: document.description_collapsed,
            setting_view: document.setting_view,
            ..Self::default()
        };
        for name in document.favorite_profiles.items {
            if !name.trim().is_empty() && prefs.names.insert(name.clone()) {
                prefs.favorites.push(name);
            }
        }
        prefs
    }

    /// Failures are reported through `settings::take_last_save_error`.
    fn save(&self) {
        let document = Document {
            favorite_profiles: StringList {
                items: self.favorites.clone(),
            },
            profile_filter: self.filter.as_str().to_owned(),
            description_collapsed: self.description_collapsed,
            setting_view: self.setting_view.clone(),
        };
        settings::write_document(
            &self.path,
            to_string(&document).map_err(|error| error.to_string()),
        );
    }

    pub fn is_favorite(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    pub fn filter(&self) -> ProfileFilter {
        self.filter
    }

    pub fn set_filter(&mut self, filter: ProfileFilter) {
        if self.filter != filter {
            self.filter = filter;
            self.save();
        }
    }

    /// Whether the box with the description of the selected setting shows only its title.
    pub fn description_collapsed(&self) -> bool {
        self.description_collapsed
    }

    pub fn set_description_collapsed(&mut self, collapsed: bool) {
        self.description_collapsed = collapsed;
        self.save();
    }

    /// The view of the settings list that was chosen last, as named in its menu; empty if none
    /// was. It may not exist anymore.
    pub fn setting_view(&self) -> &str {
        &self.setting_view
    }

    pub fn set_setting_view(&mut self, view: &str) {
        if self.setting_view != view {
            self.setting_view = view.to_owned();
            self.save();
        }
    }

    /// The global profile is always listed first and cannot be a favorite.
    pub fn toggle_favorite(&mut self, name: &str) {
        if is_global_profile(name) || name.trim().is_empty() {
            return;
        }
        if !self.remove_favorite(name) {
            self.names.insert(name.to_owned());
            self.favorites.push(name.to_owned());
            self.save();
        }
    }

    /// Returns whether the profile was a favorite.
    pub fn remove_favorite(&mut self, name: &str) -> bool {
        if !self.names.remove(name) {
            return false;
        }
        self.favorites.retain(|favorite| favorite != name);
        self.save();
        true
    }

    #[cfg(test)]
    fn path(&self) -> &std::path::Path {
        &self.path
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileKind {
    Global,
    User,
    Predefined,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerEntry {
    pub name: String,
    pub kind: ProfileKind,
}

/// Parts of the list, from top to bottom. A profile is only in the first one that fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PickerSection {
    Favorites,
    Installed,
    Modified,
    Others,
}

/// Rows of the profile picker: the global profile, favorites and everything else. Without a
/// filter, installed games and modified profiles come before the rest.
#[derive(Debug, Default)]
pub struct PickerList {
    pub entries: Vec<PickerEntry>,
    /// Rows that start another section below the first one.
    pub dividers: Vec<usize>,
}

impl PickerList {
    /// `modified` are the names found by the scan. `query` must be trimmed and lower case.
    pub fn build(
        profiles: &[ProfileSummary],
        prefs: &ProfilePrefs,
        games: &GameLibrary,
        modified: &[String],
        query: &str,
    ) -> Self {
        let matches = |name: &str| query.is_empty() || name.to_lowercase().contains(query);
        let mut entries = Vec::with_capacity(profiles.len() + 1);
        if matches(GLOBAL_PROFILE_NAME) {
            entries.push(PickerEntry {
                name: GLOBAL_PROFILE_NAME.to_owned(),
                kind: ProfileKind::Global,
            });
        }
        let modified: HashSet<&str> = modified.iter().map(String::as_str).collect();
        let is_installed = |name: &str| games.launchers_of(name).is_some();
        let mut listed: Vec<(PickerSection, PickerEntry)> = profiles
            .iter()
            .filter(|summary| !is_global_profile(&summary.name) && matches(&summary.name))
            .filter(|summary| match prefs.filter {
                ProfileFilter::All => true,
                ProfileFilter::Favorites => prefs.is_favorite(&summary.name),
                ProfileFilter::Installed => is_installed(&summary.name),
                ProfileFilter::Modified => modified.contains(summary.name.as_str()),
            })
            .map(|summary| {
                let name = summary.name.as_str();
                let section = if prefs.is_favorite(name) {
                    PickerSection::Favorites
                } else if prefs.filter != ProfileFilter::All {
                    PickerSection::Others
                } else if is_installed(name) {
                    PickerSection::Installed
                } else if modified.contains(name) {
                    PickerSection::Modified
                } else {
                    PickerSection::Others
                };
                let kind = if summary.predefined {
                    ProfileKind::Predefined
                } else {
                    ProfileKind::User
                };
                let name = summary.name.clone();
                (section, PickerEntry { name, kind })
            })
            .collect();
        // Stable, so each section keeps the alphabetical order of the profiles.
        listed.sort_by_key(|(section, _)| *section);
        let first = entries.len();
        let dividers = listed
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| pair[0].0 != pair[1].0)
            .map(|(index, _)| first + index + 1)
            .collect();
        entries.extend(listed.into_iter().map(|(_, entry)| entry));
        Self { entries, dividers }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::{InstalledGame, Launcher};

    fn temp_prefs(name: &str) -> ProfilePrefs {
        let dir = std::env::temp_dir().join(format!("nvoxide-prefs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        ProfilePrefs::load_from(dir.join("nvoxide.xml"))
    }

    fn cleanup(prefs: &ProfilePrefs) {
        let _ = std::fs::remove_dir_all(prefs.path().parent().expect("temp dir"));
    }

    fn profiles(names: &[(&str, bool)]) -> Vec<ProfileSummary> {
        names
            .iter()
            .map(|(name, predefined)| ProfileSummary {
                name: (*name).to_owned(),
                predefined: *predefined,
                application_count: 1,
                setting_count: 0,
                gpu_support: 0,
            })
            .collect()
    }

    fn names(list: &PickerList) -> Vec<&str> {
        list.entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect()
    }

    #[test]
    fn favorites_and_filter_survive_a_restart() {
        let mut prefs = temp_prefs("restart");
        let odd = "Tom & Jerry's <Größe> \"X\" 東京";
        prefs.toggle_favorite("Doom");
        prefs.toggle_favorite(odd);
        prefs.set_filter(ProfileFilter::Favorites);

        assert!(!prefs.description_collapsed());
        prefs.set_description_collapsed(true);
        let mut loaded = ProfilePrefs::load_from(prefs.path().to_owned());
        assert!(loaded.description_collapsed());
        assert_eq!(loaded.favorites, ["Doom", odd]);
        assert_eq!(loaded.filter(), ProfileFilter::Favorites);

        loaded.toggle_favorite("Doom");
        assert!(!loaded.is_favorite("Doom"));
        assert_eq!(
            ProfilePrefs::load_from(prefs.path().to_owned()).favorites,
            [odd]
        );
        cleanup(&prefs);
    }

    /// Regression: a star at one of them counted for both.
    #[test]
    fn names_that_differ_in_case_are_separate_favorites() {
        let mut prefs = temp_prefs("case");
        prefs.toggle_favorite("Kenshi");
        assert!(!prefs.is_favorite("kenshi"));
        prefs.toggle_favorite("kenshi");
        prefs.toggle_favorite("Kenshi");
        let loaded = ProfilePrefs::load_from(prefs.path().to_owned());
        assert_eq!(loaded.favorites, ["kenshi"]);
        cleanup(&prefs);
    }

    #[test]
    fn a_damaged_file_is_kept_and_a_newer_filter_is_tolerated() {
        let prefs = temp_prefs("damaged");
        std::fs::create_dir_all(prefs.path().parent().expect("temp dir")).expect("create");
        std::fs::write(prefs.path(), "<NvoxideSettings><Favo").expect("write");
        assert!(
            ProfilePrefs::load_from(prefs.path().to_owned())
                .favorites
                .is_empty()
        );
        assert!(prefs.path().with_file_name("nvoxide.xml.bad").is_file());

        std::fs::write(
            prefs.path(),
            "<NvoxideSettings><New>1</New><FavoriteProfiles><string>Doom</string></FavoriteProfiles>\
             <ProfileFilter>Recent</ProfileFilter></NvoxideSettings>",
        )
        .expect("write");
        let newer = ProfilePrefs::load_from(prefs.path().to_owned());
        assert!(newer.is_favorite("Doom"));
        assert_eq!(newer.filter(), ProfileFilter::All);
        cleanup(&prefs);
    }

    #[test]
    fn the_global_profile_cannot_be_a_favorite() {
        let mut prefs = temp_prefs("global");
        prefs.toggle_favorite("Global Driver Profile");
        assert!(prefs.favorites.is_empty());
        assert!(!prefs.path().exists());
    }

    #[test]
    fn picker_lists_global_then_favorites_then_the_rest() {
        let mut prefs = temp_prefs("order");
        let all = profiles(&[
            ("Alpha", true),
            ("Global Driver Profile", true),
            ("Beta", false),
            ("Gamma", true),
        ]);

        let plain = PickerList::build(&all, &prefs, &GameLibrary::new(), &[], "");
        assert_eq!(
            names(&plain),
            [GLOBAL_PROFILE_NAME, "Alpha", "Beta", "Gamma"]
        );
        assert!(plain.dividers.is_empty());
        assert_eq!(plain.entries[2].kind, ProfileKind::User);

        // "Missing" has no profile right now and must not show up as a row.
        prefs.toggle_favorite("Gamma");
        prefs.toggle_favorite("Missing");
        let list = PickerList::build(&all, &prefs, &GameLibrary::new(), &[], "");
        assert_eq!(
            names(&list),
            [GLOBAL_PROFILE_NAME, "Gamma", "Alpha", "Beta"]
        );
        assert_eq!(list.dividers, [2]);

        prefs.set_filter(ProfileFilter::Favorites);
        let list = PickerList::build(&all, &prefs, &GameLibrary::new(), &[], "");
        assert_eq!(names(&list), [GLOBAL_PROFILE_NAME, "Gamma"]);
        assert!(list.dividers.is_empty());
        assert!(
            PickerList::build(&all, &prefs, &GameLibrary::new(), &[], "alpha")
                .entries
                .is_empty()
        );
        cleanup(&prefs);
    }

    /// Every game has the name of its profile.
    fn installed(names: &[&str]) -> GameLibrary {
        let mut games = GameLibrary::new();
        let (tx, rx) = std::sync::mpsc::channel();
        for &name in names {
            let executables = vec![PathBuf::from(name)];
            tx.send(InstalledGame {
                launcher: Launcher::Steam,
                name: name.into(),
                executables,
            })
            .expect("send");
        }
        games.start_search(rx);
        let (request, _) = games.poll().expect("new games");
        let matched = names.iter().map(|name| vec![Some((*name).into())]);
        games.on_matched(request, Ok(matched.collect()));
        games
    }

    #[test]
    fn all_profiles_start_with_favorites_installed_and_modified_ones() {
        let mut prefs = temp_prefs("sections");
        let all = profiles(&[
            ("Alpha", true),
            ("Beta", true),
            ("Delta", true),
            ("Epsilon", true),
            ("Gamma", false),
            ("Zeta", true),
        ]);
        let games = installed(&["Epsilon", "Zeta"]);
        // Each one is listed once, in the first section that fits.
        let modified = ["Delta", "Gamma", "Zeta"].map(String::from);
        prefs.toggle_favorite("Gamma");
        let list = PickerList::build(&all, &prefs, &games, &modified, "");
        assert_eq!(
            names(&list),
            [
                GLOBAL_PROFILE_NAME,
                "Gamma",
                "Epsilon",
                "Zeta",
                "Delta",
                "Alpha",
                "Beta"
            ]
        );
        assert_eq!(list.dividers, [2, 4, 5]);
        cleanup(&prefs);
    }

    #[test]
    fn the_modified_filter_lists_modified_profiles() {
        let mut prefs = temp_prefs("modified");
        let all = profiles(&[("Alpha", true), ("Beta", false), ("Gamma", true)]);
        let modified = ["Beta", "Gamma", "Global Driver Profile"].map(String::from);
        prefs.toggle_favorite("Alpha");
        prefs.toggle_favorite("Gamma");
        prefs.set_filter(ProfileFilter::Modified);
        assert_eq!(
            ProfilePrefs::load_from(prefs.path().to_owned()).filter(),
            ProfileFilter::Modified
        );
        let list = PickerList::build(&all, &prefs, &installed(&["Beta"]), &modified, "");
        assert_eq!(names(&list), [GLOBAL_PROFILE_NAME, "Gamma", "Beta"]);
        assert_eq!(list.dividers, [2]);
        cleanup(&prefs);
    }

    #[test]
    fn the_installed_filter_lists_profiles_of_installed_games() {
        let mut prefs = temp_prefs("installed");
        let all = profiles(&[("Alpha", true), ("Beta", false), ("Gamma", true)]);
        let games = installed(&["Alpha", "Gamma"]);
        prefs.set_filter(ProfileFilter::Installed);
        prefs.toggle_favorite("Beta");
        prefs.toggle_favorite("Gamma");
        assert_eq!(
            ProfilePrefs::load_from(prefs.path().to_owned()).filter(),
            ProfileFilter::Installed
        );
        let list = PickerList::build(&all, &prefs, &games, &[], "");
        assert_eq!(names(&list), [GLOBAL_PROFILE_NAME, "Gamma", "Alpha"]);
        assert_eq!(list.dividers, [2]);
        cleanup(&prefs);
    }

    #[test]
    fn a_search_hit_in_the_first_row_is_not_the_global_profile() {
        let prefs = temp_prefs("search");
        let all = profiles(&[("Alpha", true), ("Beta", false)]);
        let list = PickerList::build(&all, &prefs, &GameLibrary::new(), &[], "bet");
        assert_eq!(names(&list), ["Beta"]);
        assert_eq!(list.entries[0].kind, ProfileKind::User);
    }
}
