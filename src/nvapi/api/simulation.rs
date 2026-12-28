//! Tries the operations of nvoxide with the driver and the profiles of this PC. All changes
//! stay in a session that is never saved, and each test checks that the driver's database
//! is still the same afterwards.
//!
//! Resetting profiles to NVIDIA's defaults is not tried here: NVIDIA does not document that
//! this waits for the session to be saved.
//!
//! `cargo test live_driver -- --ignored --nocapture`, best also as administrator: without
//! these rights the driver refuses many settings.

use std::{collections::BTreeMap, path::PathBuf};

use super::*;
use crate::nip::profile_to_nip;

/// Name and file of the programs, and the value of each setting with whether the user set it.
#[derive(Debug, Clone, PartialEq)]
struct Contents {
    programs: Vec<(String, String)>,
    settings: BTreeMap<u32, (SettingValue, bool)>,
}

type Snapshot = BTreeMap<String, Contents>;

struct Simulation {
    api: NvApi,
    database: DatabaseState,
}

impl Simulation {
    fn start() -> Self {
        let database = DatabaseState::read().expect("database");
        let mut api = NvApi::new().expect("driver");
        api.simulated = true;
        Self { api, database }
    }

    fn contents(&mut self, name: &str) -> Contents {
        contents_of(&self.api.profile(name, &[]).expect(name))
    }

    fn all(&mut self) -> Vec<ProfileData> {
        let profiles = self.api.all_profiles().expect("profiles");
        let load = |profile: ProfileSummary| self.api.profile(&profile.name, &[]).expect("load");
        profiles.into_iter().map(load).collect()
    }

    fn snapshot(&mut self) -> Snapshot {
        snapshot_of(&self.all())
    }

    fn import(&mut self, file: NipProfile, mode: NipImportMode) -> ImportReport {
        let profiles = NipProfiles {
            profiles: vec![file],
        };
        self.api.import_nip(&profiles, mode).expect("import")
    }
}

impl Drop for Simulation {
    fn drop(&mut self) {
        let unchanged = DatabaseState::read().is_some_and(|state| state == self.database);
        if !std::thread::panicking() {
            assert!(unchanged, "the database of the driver was changed");
        }
    }
}

fn contents_of(profile: &ProfileData) -> Contents {
    let mut programs: Vec<_> = profile
        .applications
        .iter()
        .map(|entry| (entry.name.clone(), entry.file_in_folder.clone()))
        .collect();
    programs.sort();
    let own = profile
        .settings
        .values()
        .filter(|state| state.location == SettingLocation::CurrentProfile);
    let settings = own.map(|state| {
        let value = state.effective_value().clone();
        (state.id, (value, state.customized()))
    });
    Contents {
        programs,
        settings: settings.collect(),
    }
}

fn snapshot_of(profiles: &[ProfileData]) -> Snapshot {
    profiles
        .iter()
        .map(|profile| (profile.summary.name.clone(), contents_of(profile)))
        .collect()
}

/// Prints the first differences and returns their number.
fn compare(what: &str, before: &Snapshot, after: &Snapshot) -> usize {
    let mut differences = Vec::new();
    for (name, wanted) in before {
        let Some(found) = after.get(name) else {
            differences.push(format!("{name}: missing"));
            continue;
        };
        if found.programs != wanted.programs {
            differences.push(format!(
                "{name}: programs {:?} became {:?}",
                wanted.programs, found.programs
            ));
        }
        let ids: std::collections::BTreeSet<_> = wanted
            .settings
            .keys()
            .chain(found.settings.keys())
            .collect();
        for id in ids {
            let (old, new) = (wanted.settings.get(id), found.settings.get(id));
            if old != new {
                differences.push(format!("{name}: 0x{id:08X} {old:?} became {new:?}"));
            }
        }
    }
    let new = after.keys().filter(|name| !before.contains_key(*name));
    differences.extend(new.map(|name| format!("{name}: new")));
    println!("{what}: {} differences", differences.len());
    for difference in differences.iter().take(12) {
        println!("    {}", difference.chars().take(300).collect::<String>());
    }
    differences.len()
}

fn temporary(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("nvoxide-simulation-{}-{name}", std::process::id()))
}

/// Writes profiles to a `.nip` file and reads them like an import does.
fn through_file(profiles: Vec<NipProfile>, name: &str) -> NipProfiles {
    let path = temporary(name);
    NipProfiles { profiles }.write_utf16(&path).expect("write");
    let read = NipProfiles::merge_files(std::slice::from_ref(&path));
    std::fs::remove_file(&path).expect("remove");
    read.expect("read")
}

fn new_profile(name: &str) -> NipProfile {
    NipProfile {
        profile_name: name.into(),
        ..NipProfile::default()
    }
}

const NEW: &str = "nvoxide simulation";

#[test]
#[ignore = "needs an NVIDIA driver; changes nothing permanently"]
fn live_driver_import_over_existing_profiles_changes_nothing() {
    let mut simulation = Simulation::start();
    let profiles = simulation.all();
    let before = snapshot_of(&profiles);
    let mut differences = 0;
    for predefined in [false, true] {
        let export = |profile| profile_to_nip(profile, predefined);
        let file = through_file(profiles.iter().map(export).collect(), "existing.nip");
        assert_eq!(file.profiles.len(), profiles.len(), "profiles in the file");
        for mode in [NipImportMode::Merge, NipImportMode::Replace] {
            let report = simulation.api.import_nip(&file, mode).expect("import");
            println!("{report:?}");
            let what = format!("{mode:?}, predefined values: {predefined}");
            differences += compare(&what, &before, &simulation.snapshot());
        }
    }
    assert_eq!(differences, 0);
}

#[test]
#[ignore = "needs an NVIDIA driver; changes nothing permanently"]
fn live_driver_import_restores_deleted_profiles() {
    let mut simulation = Simulation::start();
    let profiles = simulation.all();
    let before = snapshot_of(&profiles);
    let export = |profile| profile_to_nip(profile, true);
    let file = through_file(profiles.iter().map(export).collect(), "deleted.nip");
    let mut kept = 0;
    for profile in &profiles {
        kept += usize::from(
            simulation
                .api
                .delete_profile(&profile.summary.name)
                .is_err(),
        );
    }
    println!("{} profiles, {kept} cannot be deleted", profiles.len());
    let report = simulation.api.import_nip(&file, NipImportMode::Replace);
    let report = report.expect("import");
    println!(
        "{} conflicts, {} unknown and {} restricted settings",
        report.conflicts.len(),
        report.unknown_settings,
        report.restricted_settings
    );
    for conflict in report.conflicts.iter().take(12) {
        println!("    {conflict}");
    }
    // What was predefined is now set by the user, and the driver has entries that cannot be
    // created: without a name, or listed twice.
    let normalize = |snapshot: Snapshot| -> Snapshot {
        let contents = snapshot.into_iter().map(|(name, mut contents)| {
            contents.programs.retain(|(name, _)| !name.is_empty());
            contents.programs.dedup();
            for (_, customized) in contents.settings.values_mut() {
                *customized = true;
            }
            (name, contents)
        });
        contents.collect()
    };
    let after = normalize(simulation.snapshot());
    // Without administrator rights, most values of NVIDIA cannot be written.
    let mut before = normalize(before);
    if !simulation.api.elevated {
        for (name, contents) in &mut before {
            let Some(after) = after.get(name) else {
                continue;
            };
            contents
                .settings
                .retain(|id, _| after.settings.contains_key(id));
        }
    }
    let differences = compare("restored", &before, &after);
    assert!(report.conflicts.is_empty());
    assert!(differences <= report.unknown_settings);
}

#[test]
#[ignore = "needs an NVIDIA driver; changes nothing permanently"]
fn live_driver_settings_can_be_changed_and_reset() {
    let mut simulation = Simulation::start();
    let ids = simulation.api.available_setting_ids().expect("ids");
    let described = simulation.api.describe_settings(&ids);
    let mut types: BTreeMap<u32, SettingType> = described
        .iter()
        .filter_map(|(id, entry)| Some((*id, type_from_raw(entry.reported_type_raw).ok()?)))
        .collect();
    // The driver's list has no settings that need administrator rights.
    if simulation.api.elevated {
        for profile in simulation.all() {
            for state in profile.settings.values() {
                types.entry(state.id).or_insert(state.setting_type);
            }
        }
    }
    let games = simulation.api.profiles().expect("profiles");
    let game = games
        .iter()
        .find(|game| game.predefined && game.setting_count > 5);
    let game = game.expect("game").name.clone();
    simulation.api.create_profile(NEW).expect("create");
    let (mut changed, mut refused, mut wrong) = (0, BTreeMap::<String, usize>::new(), Vec::new());
    for name in [NEW, game.as_str(), "Global Driver Profile"] {
        for (&id, &setting_type) in &types {
            let before = simulation.contents(name);
            let value = match setting_type {
                SettingType::Dword => SettingValue::Dword(0x1234_5678),
                SettingType::Qword => SettingValue::Qword(0x1234_5678_9ABC_DEF0),
                SettingType::Binary => SettingValue::Binary(vec![1, 0, 255]),
                SettingType::AnsiString => SettingValue::AnsiString("Test 1".into()),
                SettingType::WideString => SettingValue::WideString("Test ä 漢 \u{1F3AE}".into()),
            };
            let edit = |edit| ProfileEdits {
                settings: [(id, edit)].into(),
            };
            let set = SettingEdit::Set {
                setting_type,
                value: value.clone(),
            };
            if let Err(error) = simulation.api.apply_edits(name, &edit(set)) {
                *refused
                    .entry(format!("{error}").split("0x").next().unwrap_or("").into())
                    .or_default() += 1;
                // A failed change ends the simulated session.
                if name == NEW {
                    let _ = simulation.api.create_profile(NEW);
                }
                continue;
            }
            changed += 1;
            let found = simulation.contents(name).settings.get(&id).cloned();
            if found != Some((value.clone(), true)) {
                wrong.push(format!("{name}: 0x{id:08X} {value:?} became {found:?}"));
            }
            let reset = simulation.api.apply_edits(name, &edit(SettingEdit::Reset));
            reset.expect("reset");
            let after = simulation.contents(name);
            // Values of NVIDIA come back; those that the user had set before do not.
            let mut wanted = before;
            wanted
                .settings
                .retain(|other, (_, customized)| *other != id || !*customized);
            let mut found = after;
            if !wanted.settings.contains_key(&id) {
                found
                    .settings
                    .retain(|other, (_, customized)| *other != id || *customized);
            }
            if wanted != found {
                wrong.push(format!(
                    "{name}: 0x{id:08X} reset: {:?} became {:?}",
                    wanted.settings.get(&id),
                    found.settings.get(&id)
                ));
            }
        }
    }
    println!(
        "{} settings, {changed} changes, refused: {refused:?}",
        types.len()
    );
    println!("{wrong:#?}");
    assert!(wrong.is_empty() && changed > 0);
}

/// The window shows these values before the reset is applied.
#[test]
#[ignore = "needs an NVIDIA driver"]
fn live_driver_reports_the_values_after_a_reset() {
    let mut simulation = Simulation::start();
    let mut ids = simulation.api.available_setting_ids().expect("ids");
    // Some settings are missing in that list.
    ids.extend(simulation.contents("Fortnite").settings.keys());
    let edit = |id, edit| ProfileEdits {
        settings: [(id, edit)].into(),
    };
    let set = |value| SettingEdit::Set {
        setting_type: SettingType::Dword,
        value: SettingValue::Dword(value),
    };
    let global = "Global Driver Profile";
    let states = simulation.api.profile("Fortnite", &ids).expect("profile");
    let mut ids_to_try: Vec<u32> = states
        .settings
        .values()
        .filter(|state| state.setting_type == SettingType::Dword)
        .map(|state| state.id)
        .collect();
    ids_to_try.sort_unstable();
    let (mut own, mut inherited) = (0, 0);
    for id in ids_to_try {
        // Also with a value of the user in the global profile, which applies then.
        if simulation
            .api
            .apply_edits(global, &edit(id, set(3)))
            .is_err()
            || simulation
                .api
                .apply_edits("Fortnite", &edit(id, set(2)))
                .is_err()
        {
            continue;
        }
        let before = simulation.api.profile("Fortnite", &ids).expect("profile");
        let expected = before.value_after_reset(id).cloned();
        let reset = edit(id, SettingEdit::Reset);
        simulation
            .api
            .apply_edits("Fortnite", &reset)
            .expect("reset");
        let after = simulation.api.profile("Fortnite", &ids).expect("profile");
        let found = after.settings.get(&id);
        let found = found.map(|state| state.effective_value().clone());
        assert_eq!(expected, found, "0x{id:08X}");
        if before.settings[&id].predefined_valid {
            own += 1;
        } else {
            inherited += 1;
            assert_eq!(found, Some(SettingValue::Dword(3)), "0x{id:08X}");
        }
    }
    println!("{own} values of NVIDIA, {inherited} inherited");
    assert!(own > 0 && inherited > 0);
}

#[test]
#[ignore = "needs an NVIDIA driver; changes nothing permanently"]
fn live_driver_merge_keeps_and_replace_removes() {
    let mut simulation = Simulation::start();
    let setting = |id, value: &str| crate::nip::NipSetting {
        setting_id: id,
        setting_value: value.into(),
        ..Default::default()
    };
    const VSYNC: u32 = 0x00A8_79CF;
    const FRAME_LIMIT: u32 = 0x1083_5002;
    let mut first = new_profile(NEW);
    first.executables.items = vec!["nvx-one.exe".into(), "nvx-two.exe".into()];
    first.settings.items = vec![setting(VSYNC, "1"), setting(FRAME_LIMIT, "60")];
    let mut second = new_profile(NEW);
    second.executables.items = vec!["NVX-Two.exe".into(), "nvx-three.exe".into()];
    second.settings.items = vec![setting(VSYNC, "2")];

    let report = simulation.import(first, NipImportMode::Replace);
    assert_eq!(report, ImportReport::default());
    simulation.import(second.clone(), NipImportMode::Merge);
    let merged = simulation.contents(NEW);
    let names = |contents: &Contents| -> Vec<String> {
        contents
            .programs
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    };
    assert_eq!(
        names(&merged),
        ["nvx-one.exe", "nvx-three.exe", "nvx-two.exe"]
    );
    assert_eq!(merged.settings[&VSYNC].0, SettingValue::Dword(2));
    assert_eq!(merged.settings[&FRAME_LIMIT].0, SettingValue::Dword(60));

    simulation.import(second, NipImportMode::Replace);
    let replaced = simulation.contents(NEW);
    assert_eq!(names(&replaced), ["nvx-three.exe", "nvx-two.exe"]);
    assert_eq!(replaced.settings.len(), 1);
}

#[test]
#[ignore = "needs an NVIDIA driver; changes nothing permanently"]
fn live_driver_profiles_can_be_created_and_deleted() {
    let mut simulation = Simulation::start();
    let before = simulation.snapshot();
    let longest = "x".repeat(NVAPI_UNICODE_STRING_MAX - 1);
    for name in [NEW, "ä 漢字 \u{1F3AE} <&>\"'", " spaces ", longest.as_str()] {
        simulation.api.create_profile(name).expect("create");
        assert_eq!(simulation.contents(name).programs.len(), 0);
        let file = through_file(vec![new_profile(name)], "name.nip");
        assert_eq!(file.profiles[0].profile_name, name, "name in a file");
        let listed = simulation.api.all_profiles().expect("profiles");
        assert!(listed.iter().any(|profile| profile.name == name));
        simulation.api.delete_profile(name).expect("delete");
        assert!(simulation.api.profile(name, &[]).is_err());
    }
    assert_eq!(
        compare("created and deleted", &before, &simulation.snapshot()),
        0
    );

    for name in ["", "x".repeat(NVAPI_UNICODE_STRING_MAX).as_str()] {
        println!(
            "{:?}",
            simulation.api.create_profile(name).expect_err("name")
        );
    }
    let used = simulation.api.profiles().expect("profiles")[5].name.clone();
    assert!(
        matches!(simulation.api.create_profile(&used), Err(NvApiError::ProfileExists(name)) if name == used)
    );
    assert!(
        simulation
            .api
            .delete_profile("Global Driver Profile")
            .is_err()
    );
}

#[test]
#[ignore = "needs an NVIDIA driver; changes nothing permanently"]
fn live_driver_programs_can_be_added_and_removed() {
    let mut simulation = Simulation::start();
    let before = simulation.snapshot();
    let general = |contents: &Contents| {
        let programs = contents.programs.iter();
        programs
            .filter(|(name, file)| file.is_empty() && !name.contains('/') && !name.is_empty())
            .map(|(name, _)| name.clone())
            .next()
    };
    let games = before
        .iter()
        .filter(|(_, contents)| contents.programs.len() < 4);
    let games: Vec<_> = games
        .filter_map(|(owner, contents)| Some((owner.clone(), general(contents)?)))
        .step_by(50)
        .collect();
    simulation.api.create_profile(NEW).expect("create");
    for (_, program) in &games {
        let path = format!(r"C:\Nvoxide\{program}");
        simulation
            .api
            .add_application(NEW, &path, None)
            .expect(program);
        let file = Some("nvoxide.dll");
        simulation
            .api
            .add_application(NEW, program, file)
            .expect(program);
    }
    assert_eq!(simulation.contents(NEW).programs.len(), games.len() * 2);
    for (name, file) in simulation.contents(NEW).programs {
        simulation
            .api
            .delete_application(NEW, &Program::new(&name, Some(&file)))
            .expect("remove");
    }
    assert!(simulation.contents(NEW).programs.is_empty());
    simulation.api.delete_profile(NEW).expect("delete");
    println!("{} programs of other profiles", games.len());
    assert_eq!(
        compare("added and removed", &before, &simulation.snapshot()),
        0
    );

    simulation.api.create_profile(NEW).expect("create");
    let (owner, program) = &games[0];
    let error = simulation.api.add_application(NEW, program, None);
    let error = error.expect_err("in use").to_string();
    println!("{error}");
    assert!(error.contains(owner.as_str()));
}

#[test]
#[ignore = "needs an NVIDIA driver; changes nothing permanently"]
fn live_driver_profiles_without_programs_stay_listed() {
    let mut simulation = Simulation::start();
    let mut listed = simulation.api.profiles().expect("profiles");
    let game = listed
        .iter()
        .find(|game| game.predefined && game.application_count == 1);
    let game = game.expect("game").name.clone();
    for (name, file) in simulation.contents(&game).programs {
        simulation
            .api
            .delete_application(&game, &Program::new(&name, Some(&file)))
            .expect("remove");
    }
    let found = simulation.api.profiles().expect("profiles");
    for profile in listed.iter_mut().filter(|profile| profile.name == game) {
        profile.application_count = 0;
    }
    let names = |list: &[ProfileSummary]| -> Vec<_> {
        let entries = list.iter();
        entries
            .map(|profile| (profile.name.clone(), profile.application_count))
            .collect()
    };
    assert_eq!(names(&listed), names(&found));

    // The global profile has its own entry in the picker.
    let global = simulation.api.profile("Global Driver Profile", &[]);
    let global = global.expect("global").summary.name;
    assert!(found.iter().all(|profile| profile.name != global));
    let total = simulation.api.total_profile_count().expect("count");
    println!("{} of {total} profiles, without {global}", found.len());
    assert_eq!(found.len() + 1, total);
}

#[test]
#[ignore = "needs an NVIDIA driver; changes nothing permanently"]
fn live_driver_text_export_can_be_imported() {
    let mut simulation = Simulation::start();
    let before = simulation.snapshot();
    let path = temporary("export.txt");
    simulation.api.save_text(&path).expect("export");
    let loaded = simulation.api.load_text(&path);
    std::fs::remove_file(&path).expect("remove");
    loaded.expect("import");
    assert_eq!(compare("text", &before, &simulation.snapshot()), 0);
    assert!(simulation.api.load_text(&temporary("missing.txt")).is_err());
}

/// The export of customized profiles relies on this.
#[test]
#[ignore = "needs an NVIDIA driver; changes nothing permanently"]
fn live_driver_tells_its_own_programs_from_added_ones() {
    let mut simulation = Simulation::start();
    let profiles = simulation.all();
    let untouched = profiles.iter().filter(|profile| {
        !profile.customized()
            && profile
                .applications
                .iter()
                .any(|program| program.predefined)
    });
    let name = untouched
        .map(|profile| profile.summary.name.clone())
        .next()
        .expect("a profile with a program of NVIDIA");
    let api = &mut simulation.api;
    api.add_application(&name, "nvoxide-new.exe", None)
        .expect("add");
    let changed = api.profile(&name, &[]).expect("profile");
    assert!(changed.customized());
    let mut programs = changed.applications.iter();
    let added = programs.find(|program| program.name == "nvoxide-new.exe");
    assert!(!added.expect("added").predefined);
    let scan = api.scan_profiles(true, &mut |_| {}).expect("scan");
    assert!(scan.modified_profiles.contains(&name));
}

/// The new owner comes first in the file.
#[test]
#[ignore = "needs an NVIDIA driver; changes nothing permanently"]
fn live_driver_import_moves_a_program() {
    let mut simulation = Simulation::start();
    let with = |name: &str, programs: &[&str]| {
        let mut file = new_profile(name);
        file.executables.items = programs.iter().map(|name| (*name).to_owned()).collect();
        file
    };
    let old = "nvoxide simulation 2";
    simulation.import(
        with(old, &["nvx-one.exe", "nvx-two.exe"]),
        NipImportMode::Replace,
    );
    let files = NipProfiles {
        profiles: vec![with(NEW, &["nvx-one.exe"]), with(old, &["nvx-two.exe"])],
    };
    let report = simulation.api.import_nip(&files, NipImportMode::Replace);
    assert_eq!(report.expect("import"), ImportReport::default());
    let programs = |name: &str| [(name.to_owned(), String::new())];
    assert_eq!(simulation.contents(NEW).programs, programs("nvx-one.exe"));
    assert_eq!(simulation.contents(old).programs, programs("nvx-two.exe"));
}

#[test]
#[ignore = "needs an NVIDIA driver; changes nothing permanently"]
fn live_driver_replace_preserves_a_blocked_owner_and_allows_a_swap() {
    let mut simulation = Simulation::start();
    let other = "nvoxide simulation 2";
    let with = |name, executable: &str| {
        let mut profile = new_profile(name);
        profile.executables.items.push(executable.to_owned());
        profile
    };
    let mut first = with(NEW, "nvx-one.exe");
    first.settings.items.push(crate::nip::NipSetting {
        setting_id: 0x1083_5002,
        setting_value: "60".into(),
        ..Default::default()
    });
    simulation.import(first, NipImportMode::Replace);
    simulation.import(with(other, "nvx-two.exe"), NipImportMode::Replace);
    let before = simulation.contents(NEW);
    assert_eq!(before.settings.len(), 1);
    let blocked = with(NEW, "nvx-two.exe");
    let report = simulation.import(blocked.clone(), NipImportMode::Replace);
    assert_eq!(report.refused_profiles, 1);
    assert_eq!(simulation.contents(NEW), before);

    let swap = NipProfiles {
        profiles: vec![blocked, with(other, "nvx-one.exe")],
    };
    let report = simulation.api.import_nip(&swap, NipImportMode::Replace);
    assert_eq!(report.expect("swap"), ImportReport::default());
    assert_eq!(
        simulation.contents(NEW).programs,
        [("nvx-two.exe".into(), String::new())]
    );
    assert_eq!(simulation.contents(other).programs, before.programs);
}
