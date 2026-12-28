//! In-memory mock NVAPI backend (`-mock`, port of `Native/NVAPI/NvapiDrsWrapper.Mock.cs`).
//!
//! Generates a deterministic fake driver state so the complete application —
//! including scanning, metadata resolution and import/export round-trips — can be
//! exercised on machines without NVIDIA hardware or inside CI.

use std::{collections::BTreeMap, path::Path};

use crate::{
    meta::{
        DriverMetaEntry, DriverRawValue, ScannedCachedValue, ScannedSettingCache, ScannedValue,
    },
    model::{
        Application, ProfileData, ProfileEdits, ProfileSummary, SettingEdit, SettingLocation,
        SettingState, SettingType, SettingValue,
    },
    nip::{ImportReport, NipImportMode, NipProfiles, nip_setting_value},
    nvapi::{NvApiError, Result, ScanOutput},
    programs::{self, Database, Program, Replacement},
};

const GLOBAL_NAME: &str = "Global Driver Profile";

#[derive(Debug, Clone)]
struct MockProfile {
    name: String,
    predefined: bool,
    applications: Vec<Application>,
    settings: BTreeMap<u32, SettingState>,
}

#[derive(Clone, Default)]
pub struct MockNvApi {
    profiles: BTreeMap<String, usize>, // name -> profile index
    store: Vec<MockProfile>,
    persisted_text: Option<String>,
    edits_counter: u64,
    /// The driver can be opened, but does not tell its version.
    #[cfg(test)]
    pub without_version: bool,
}

fn app(executable: &str) -> Application {
    Application {
        name: executable.to_owned(),
        friendly_name: executable.trim_end_matches(".exe").replace(['_', '.'], " "),
        launcher: String::new(),
        file_in_folder: String::new(),
        command_line: String::new(),
        predefined: false,
        metro: false,
        command_line_app: false,
    }
}

fn state(id: u32, ty: SettingType, value: SettingValue, user_defined: bool) -> SettingState {
    let raw_user = if user_defined {
        value.clone()
    } else {
        match value {
            SettingValue::Dword(v) => SettingValue::Dword(v.wrapping_add(0x5A5A_0000)),
            ref other => other.clone(),
        }
    };
    SettingState {
        id,
        driver_name: format!("MOCK_SETTING_0x{id:08X}"),
        setting_type: ty,
        location: SettingLocation::CurrentProfile,
        current_is_predefined: !user_defined,
        predefined_valid: true,
        predefined_value: if user_defined {
            default_of(ty, id)
        } else {
            value
        },
        current_value: raw_user,
    }
}

fn default_of(ty: SettingType, id: u32) -> SettingValue {
    match ty {
        SettingType::Dword => SettingValue::Dword(id ^ 0x1234_5678),
        SettingType::Qword => SettingValue::Qword(u64::from(id) << 16),
        SettingType::AnsiString => SettingValue::AnsiString("mock".into()),
        SettingType::WideString => SettingValue::WideString(format!("C:\\mock\\{id:08X}.dll")),
        SettingType::Binary => SettingValue::Binary(vec![1, 2, 3, id as u8]),
    }
}

/// A representative pool of ids covering dword/qword/wstring/binary types plus the
/// classic "common" scan starter ids.
const MOCK_IDS: [(u32, SettingType); 14] = [
    (0x1095_DEF8, SettingType::Dword),
    (0x1033_DCD2, SettingType::Dword),
    (0x1093_0F46, SettingType::Dword),
    (0x10EC_DB82, SettingType::Dword),
    (0x0076_E164, SettingType::Qword),
    (0x204C_FF7B, SettingType::Dword),
    (0x10E4_1E01, SettingType::Dword),
    (0x1080_8001, SettingType::Dword),
    (0x00D5_5F7D, SettingType::Qword),
    (0x2097_46C1, SettingType::WideString),
    (0x11AA_0001, SettingType::Binary),
    (0x11AA_0002, SettingType::Dword),
    (0x7077_7777, SettingType::Dword),
    (0x2077_7777, SettingType::Dword),
];

const MOCK_GAMES: [&str; 12] = [
    "Cyberpunk 2077",
    "Red Dead Redemption 2",
    "Starfield",
    "The Witcher 3",
    "Control",
    "Hogwarts Legacy",
    "Metro Exodus Enhanced Edition",
    "Crysis 3 Remastered",
    "Alan Wake 2",
    "Baldur's Gate 3",
    "Diablo IV",
    "Counter-Strike 2",
];

impl MockNvApi {
    /// Names that differ only in case are different profiles, except for the placeholder of
    /// the global one.
    fn profile_index_by_name(&self, name: &str) -> Option<usize> {
        self.profiles.get(name).copied().or_else(|| {
            self.current_global_profile_index()
                .filter(|_| name.eq_ignore_ascii_case(GLOBAL_NAME))
        })
    }

    fn ensure_profile(&mut self, name: &str) -> usize {
        if let Some(index) = self.profiles.get(name).copied() {
            return index;
        }
        self.store.push(MockProfile {
            name: name.to_owned(),
            predefined: false,
            applications: Vec::new(),
            settings: BTreeMap::new(),
        });
        let index = self.store.len() - 1;
        self.profiles.insert(name.to_owned(), index);
        index
    }

    fn regenerate_persisted_text(&mut self) {
        let mut text = String::from(
            "BaseProfile \"Base Profile\"\r\nSelectedGlobalProfile \"Base Profile\"\r\n",
        );
        for profile in &self.store {
            text.push_str(&format!(
                "Profile \"{}\"\r\nShowOn All\r\nProfileType Global\r\n",
                profile.name
            ));
            for application in &profile.applications {
                text.push_str(&format!("Executable \"{}\"\r\n", application.name));
                if !application.file_in_folder.is_empty() {
                    text.push_str(&format!(
                        "FileInFolder \"{}\"\r\n",
                        application.file_in_folder
                    ));
                }
            }
            for setting in profile.settings.values() {
                text.push_str(&format!(
                    "SettingID 0x{:08X} UserDefinedSetting \"{}\"\r\n",
                    setting.id,
                    setting.effective_value().compact()
                ));
            }
            text.push_str("EndProfile\r\n");
        }
        self.persisted_text = Some(text);
    }

    fn refresh_summary(profile: &MockProfile) -> ProfileSummary {
        ProfileSummary {
            name: profile.name.clone(),
            predefined: profile.predefined,
            application_count: profile.applications.len() as u32,
            setting_count: profile.settings.len() as u32,
            gpu_support: 0xFFFFFFFF,
        }
    }

    fn seed(&mut self) {
        // The global profile exists but stays empty; user-defined and modified
        // predefined profiles exercise every code path the UI knows about.
        self.ensure_profile(GLOBAL_NAME);
        if let Some(global) = self.store.first_mut() {
            global.predefined = true;
            global.applications.push(app("global_drs.exe"));
            global.applications[0].predefined = true;
            for (index, &(id, ty)) in MOCK_IDS.iter().enumerate() {
                let user_defined = index % 3 == 0;
                global
                    .settings
                    .insert(id, state(id, ty, default_of(ty, id), user_defined));
            }
        }

        for (game_index, game) in MOCK_GAMES.iter().enumerate() {
            let index = self.ensure_profile(game);
            let profile = &mut self.store[index];
            profile.predefined = true;
            profile.applications.push(app(&format!(
                "{}.exe",
                game.to_lowercase().split(' ').collect::<Vec<_>>().join("")
            )));
            profile.applications[0].predefined = true;
            if game_index % 2 == 0 {
                profile.applications[0].file_in_folder =
                    format!("\\{}\\bin\\", game.split(' ').next().unwrap_or("Game"));
            }
            for (setting_index, &(id, ty)) in MOCK_IDS.iter().enumerate() {
                // Every third game carries a genuine user override -> shows up as modified.
                let user_defined = (game_index + setting_index) % 3 == 0 && setting_index < 6;
                profile
                    .settings
                    .insert(id, state(id, ty, default_of(ty, id), user_defined));
            }
        }

        self.ensure_profile("_MY_CUSTOM_PROFILE");
        let custom_index = self.profile_index_by_name("_MY_CUSTOM_PROFILE").unwrap();
        let custom = &mut self.store[custom_index];
        custom.applications.push(app("custom_game.exe"));
        custom.settings.insert(
            0x10E4_1E01,
            state(
                0x10E4_1E01,
                SettingType::Dword,
                SettingValue::Dword(1),
                true,
            ),
        );
        self.regenerate_persisted_text();
    }
}

impl crate::driver::Backend for MockNvApi {
    fn driver_version(&mut self) -> Result<(u32, String)> {
        #[cfg(test)]
        if self.without_version {
            return Err(NvApiError::Library("no version".into()));
        }
        Ok((
            56_614, /* 566.14 driver version integer */
            "mock_branch".to_owned(),
        ))
    }

    fn profiles(&mut self) -> Result<Vec<ProfileSummary>> {
        let mut list: Vec<ProfileSummary> = self
            .store
            .iter()
            .map(Self::refresh_summary)
            .filter(|summary| !summary.predefined || summary.application_count > 0)
            .collect();
        list.sort_by_key(|a| a.name.to_lowercase());
        Ok(list)
    }

    fn all_profiles(&mut self) -> Result<Vec<ProfileSummary>> {
        Ok(self.store.iter().map(Self::refresh_summary).collect())
    }

    fn total_profile_count(&mut self) -> Result<usize> {
        Ok(self.store.len())
    }

    fn profile(&mut self, name: &str, resolve_ids: &[u32]) -> Result<ProfileData> {
        // Real-backend parity: an unknown (or empty) name is ProfileNotFound,
        // never a silent fallback onto the first profile.
        let index = self
            .profile_index_by_name(name)
            .ok_or_else(|| NvApiError::ProfileNotFound(name.to_owned()))?;
        let mock = &self.store[index];
        let mut settings: BTreeMap<u32, SettingState> = mock
            .settings
            .values()
            .cloned()
            .map(|state| (state.id, state))
            .collect();
        let summary = Self::refresh_summary(mock);
        let applications = mock.applications.clone();

        // Mirror DRS_GetSetting's profile -> global fallback: ids the profile does
        // not define itself resolve against the global profile.
        if !resolve_ids.is_empty()
            && let Some(global) = self.profile_index_by_name(GLOBAL_NAME)
            && global != index
        {
            for id in resolve_ids {
                if settings.contains_key(id) {
                    continue;
                }
                if let Some(state) = self.store[global].settings.get(id) {
                    let mut inherited = state.clone();
                    inherited.location = SettingLocation::GlobalProfile;
                    settings.insert(*id, inherited);
                }
            }
        }

        let global = self.profile_index_by_name(GLOBAL_NAME);
        let inherited = global
            .filter(|global| *global != index)
            .into_iter()
            .flat_map(|global| &self.store[global].settings)
            .map(|(id, state)| (*id, state.effective_value().clone()))
            .collect();

        Ok(ProfileData {
            summary,
            applications,
            inherited,
            settings: settings.into_iter().collect(),
        })
    }

    fn apply_edits(&mut self, profile_name: &str, edits: &ProfileEdits) -> Result<()> {
        let index = self
            .profile_index_by_name(profile_name)
            .unwrap_or_else(|| self.ensure_profile(profile_name));
        for (id, edit) in &edits.settings {
            match edit {
                SettingEdit::Set {
                    setting_type,
                    value,
                } => {
                    let predefined = self.predefined_value(index, *id);
                    self.store[index].settings.insert(
                        *id,
                        SettingState {
                            id: *id,
                            driver_name: format!("MOCK_SETTING_0x{id:08X}"),
                            setting_type: *setting_type,
                            location: SettingLocation::CurrentProfile,
                            current_is_predefined: false,
                            predefined_valid: predefined.is_some(),
                            predefined_value: predefined
                                .unwrap_or_else(|| default_of(*setting_type, *id)),
                            current_value: value.clone(),
                        },
                    );
                }
                SettingEdit::Reset => {
                    self.reset_setting(index, *id);
                }
            }
        }
        self.edits_counter += edits.len() as u64;
        self.regenerate_persisted_text();
        Ok(())
    }

    fn import_nip(&mut self, profiles: &NipProfiles, mode: NipImportMode) -> Result<ImportReport> {
        let mut report = ImportReport::default();
        profiles.validate().map_err(NvApiError::InvalidValue)?;
        // Like NvApi::change, commit the import only if the whole operation succeeds.
        let mut pending = self.clone();
        let replace = mode == NipImportMode::Replace;
        let replacements = if replace {
            let targets: Vec<_> = profiles
                .profiles
                .iter()
                .map(|profile| {
                    (
                        pending.profiles.get(&profile.profile_name).copied(),
                        profile,
                    )
                })
                .collect();
            programs::prepare_replace(&mut pending, &targets)?
        } else {
            (0..profiles.profiles.len())
                .map(|_| Replacement::Apply)
                .collect()
        };
        for (profile, replacement) in profiles.profiles.iter().zip(replacements) {
            if let Replacement::Preserve(conflicts) = replacement {
                report.add_conflicts(&profile.profile_name, &conflicts, true);
                continue;
            }
            let exists = pending.profiles.contains_key(&profile.profile_name);
            let index = pending.ensure_profile(&profile.profile_name);
            let (conflicts, all_conflicted) = programs::import(&mut pending, index, profile)?;
            let refused = all_conflicted && (replace || !exists);
            report.add_conflicts(&profile.profile_name, &conflicts, refused);
            if refused {
                if !exists {
                    pending.delete_profile(&profile.profile_name)?;
                }
                continue;
            }
            if replace {
                // Real-backend Replace parity: only unlisted user overrides are removed;
                // predefined-current values and everything the import re-defines stay.
                let imported_ids: Vec<u32> = profile
                    .settings
                    .items
                    .iter()
                    .map(|item| item.setting_id)
                    .collect();
                let unlisted: Vec<u32> = pending.store[index]
                    .settings
                    .values()
                    .filter(|state| state.customized() && !imported_ids.contains(&state.id))
                    .map(|state| state.id)
                    .collect();
                for id in unlisted {
                    pending.reset_setting(index, id);
                }
            }
            for setting in &profile.settings.items {
                let ty = crate::model::SettingType::from(setting.value_type);
                let value = nip_setting_value(setting).map_err(NvApiError::InvalidValue)?;
                let predefined = pending.predefined_value(index, setting.setting_id);
                let mut state = state(setting.setting_id, ty, value, true);
                state.predefined_valid = predefined.is_some();
                if let Some(predefined) = predefined {
                    state.predefined_value = predefined;
                }
                pending.store[index].settings.insert(state.id, state);
            }
        }
        pending.regenerate_persisted_text();
        *self = pending;
        Ok(report)
    }

    fn restore_profile(&mut self, profile_name: &str) -> Result<()> {
        if let Some(index) = self.profile_index_by_name(profile_name) {
            if self.store[index].predefined {
                // Predefined profiles keep their settings and fall back to the
                // predefined values (DRS_RestoreProfileDefault semantics).
                let ids: Vec<u32> = self.store[index].settings.keys().copied().collect();
                for id in ids {
                    let setting_type = self.store[index].settings[&id].setting_type;
                    self.store[index].settings.insert(
                        id,
                        state(id, setting_type, default_of(setting_type, id), false),
                    );
                }
            } else {
                // Upstream ResetProfile parity: user-created profiles are reset
                // by deleting every CurrentProfile setting individually.
                self.store[index].settings.clear();
            }
        }
        self.regenerate_persisted_text();
        Ok(())
    }

    fn restore_all(&mut self) -> Result<()> {
        for profile in &mut self.store {
            profile.settings.clear();
        }
        self.regenerate_persisted_text();
        Ok(())
    }

    fn create_profile(&mut self, name: &str) -> Result<()> {
        if self.profiles.contains_key(name) {
            return Err(NvApiError::Status {
                operation: "DRS_CreateProfile",
                status: -164,
            });
        }
        self.ensure_profile(name);
        self.regenerate_persisted_text();
        Ok(())
    }

    fn delete_profile(&mut self, name: &str) -> Result<()> {
        let Some(index) = self.profile_index_by_name(name) else {
            return Err(NvApiError::ProfileNotFound(name.to_owned()));
        };
        // Real-backend parity: the current global profile is never deletable.
        if self.current_global_profile_index() == Some(index) {
            return Err(NvApiError::GlobalProfileUndeletable);
        }
        if self.store[index].predefined {
            return Err(NvApiError::Status {
                operation: "DRS_DeleteProfile",
                status: -163,
            });
        }
        self.store.remove(index);
        self.reindex();
        self.regenerate_persisted_text();
        Ok(())
    }

    fn add_application(
        &mut self,
        profile_name: &str,
        executable: &str,
        find_file: Option<&str>,
    ) -> Result<()> {
        let index = self
            .profile_index_by_name(profile_name)
            .unwrap_or_else(|| self.ensure_profile(profile_name));
        programs::add(self, index, &Program::new(executable, find_file))?;
        self.regenerate_persisted_text();
        Ok(())
    }

    fn delete_application(&mut self, profile_name: &str, program: &Program) -> Result<()> {
        if let Some(index) = self.profile_index_by_name(profile_name) {
            self.delete(index, program)?;
        }
        self.regenerate_persisted_text();
        Ok(())
    }

    fn save_text(&mut self, path: &Path) -> Result<()> {
        self.regenerate_persisted_text();
        std::fs::write(path, self.persisted_text.clone().unwrap_or_default()).map_err(io_error)?;
        Ok(())
    }

    fn load_text(&mut self, path: &Path) -> Result<()> {
        let text = std::fs::read_to_string(path).map_err(io_error)?;
        self.load_from_text(&text);
        Ok(())
    }

    fn available_setting_ids(&mut self) -> Result<Vec<u32>> {
        Ok(MOCK_IDS.iter().map(|(id, _)| *id).collect())
    }

    fn setting_name(&mut self, id: u32) -> Result<String> {
        Ok(format!("MOCK_SETTING_0x{id:08X}"))
    }

    fn describe_settings(&mut self, ids: &[u32]) -> Vec<(u32, DriverMetaEntry)> {
        ids.iter()
            .filter_map(|&id| {
                MOCK_IDS
                    .iter()
                    .find(|(known, _)| *known == id)
                    .map(|&(known, ty)| {
                        (id, {
                            let raw_type = match ty {
                                SettingType::Dword => 0,
                                SettingType::Binary => 1,
                                SettingType::AnsiString => 2,
                                SettingType::WideString => 3,
                                SettingType::Qword => 4,
                            };
                            DriverMetaEntry {
                                name: format!("MOCK_SETTING_0x{known:08X}"),
                                reported_type_raw: raw_type,
                                reliable_type: true,
                                default_value: Some(to_driver_raw(ty, &default_of(ty, known))),
                                values: vec![
                                    to_driver_raw(ty, &default_of(ty, known)),
                                    match to_driver_raw(ty, &default_of(ty, known)) {
                                        DriverRawValue::Dword(value) => {
                                            DriverRawValue::Dword(value ^ 1)
                                        }
                                        ref other => other.clone(),
                                    },
                                ],
                            }
                        })
                    })
            })
            .collect()
    }

    fn scan_profiles(
        &mut self,
        just_modified: bool,
        progress: &mut dyn FnMut(u32),
    ) -> Result<ScanOutput> {
        let mut output = ScanOutput::default();
        let total = self.store.len().max(1);

        for (position, profile) in self.store.iter().enumerate() {
            progress((position as u64 * 100 / total as u64) as u32);
            if !profile.predefined {
                output.user_profiles.push(profile.name.clone());
            }
            if !profile.predefined
                || profile.settings.values().any(SettingState::customized)
                || profile.applications.iter().any(|app| !app.predefined)
            {
                output.modified_profiles.push(profile.name.clone());
            }
            if just_modified {
                continue;
            }
            for (&id, state) in &profile.settings {
                if !state.predefined_valid || state.setting_type == SettingType::AnsiString {
                    continue;
                }
                // Real-backend parity: ids with the reserved 0x70... pattern
                // count towards the cache entry but never get values, and each
                // repeated value increments its own per-value profile_count.
                let allow_add_value = (id & 0x7000_0000) != 0x7000_0000;
                let entry_pos = match output.cached.iter().position(|entry| entry.id == id) {
                    Some(position) => position,
                    None => {
                        output.cached.push(ScannedSettingCache {
                            id,
                            setting_type: state.setting_type,
                            profile_count: 0,
                            values: Vec::new(),
                        });
                        output.cached.len() - 1
                    }
                };
                let entry = &mut output.cached[entry_pos];
                entry.profile_count += 1;
                if !allow_add_value {
                    continue;
                }
                let value = match state.predefined_value {
                    SettingValue::Dword(value) => ScannedValue::Dword(value),
                    SettingValue::Qword(value) => ScannedValue::Qword(value),
                    SettingValue::WideString(ref value) => ScannedValue::String(value.clone()),
                    SettingValue::AnsiString(ref value) => ScannedValue::String(value.clone()),
                    SettingValue::Binary(ref bytes) => ScannedValue::Binary(bytes.clone()),
                };
                if let Some(existing) = entry.values.iter_mut().find(|cached| cached.value == value)
                {
                    existing.profile_count += 1;
                    existing.profile_names.push_str(", ");
                    existing.profile_names.push_str(&profile.name);
                } else {
                    entry.values.push(ScannedCachedValue {
                        value,
                        profile_names: profile.name.clone(),
                        profile_count: 1,
                    });
                }
            }
        }

        progress(100);
        output
            .modified_profiles
            .sort_by_key(|name| name.to_lowercase());
        output.user_profiles.sort_by_key(|name| name.to_lowercase());
        Ok(output)
    }

    fn find_profiles_by_path(
        &mut self,
        games: &[Vec<std::path::PathBuf>],
    ) -> Result<Vec<Vec<Option<String>>>> {
        Ok(games
            .iter()
            .map(|executables| {
                executables
                    .iter()
                    .map(|path| {
                        let executable = path.to_str()?.rsplit(['\\', '/']).next()?;
                        self.find_profiles_using_application(executable)
                            .into_iter()
                            .next()
                    })
                    .collect()
            })
            .collect())
    }
}

impl MockNvApi {
    fn find_profiles_using_application(&self, application: &str) -> Vec<String> {
        let lower = application.to_lowercase();
        let mut matches = Vec::new();
        for profile in &self.store {
            if profile
                .applications
                .iter()
                .any(|application| application.name.to_lowercase() == lower)
            {
                matches.push(profile.name.clone());
            }
        }
        matches
    }
}

fn to_driver_raw(ty: SettingType, value: &SettingValue) -> DriverRawValue {
    match (ty, value) {
        (_, SettingValue::Dword(value)) => DriverRawValue::Dword(*value),
        (_, SettingValue::Qword(value)) => DriverRawValue::Qword(*value),
        (_, SettingValue::Binary(bytes)) => DriverRawValue::Binary(bytes.clone()),
        (SettingType::AnsiString, SettingValue::WideString(value))
        | (_, SettingValue::WideString(value))
        | (SettingType::AnsiString, SettingValue::AnsiString(value))
        | (_, SettingValue::AnsiString(value)) => DriverRawValue::WideString(value.clone()),
    }
}

impl MockNvApi {
    /// Builds a fully seeded mock backend (crate-visible for tests).
    pub fn new_mock() -> Self {
        let mut api = Self::default();
        api.seed();
        api
    }
}

fn io_error(error: std::io::Error) -> NvApiError {
    NvApiError::Io(error.to_string())
}

/// The rules that the driver was seen to follow, see `programs`.
impl Database for MockNvApi {
    type Profile = usize;

    fn programs(&mut self, profile: usize) -> Result<Vec<Application>> {
        Ok(self.store[profile].applications.clone())
    }

    fn create(&mut self, profile: usize, program: &Program) -> Result<bool> {
        let find_file = program.find_file.as_deref().unwrap_or_default();
        let in_use = self.store.iter().any(|owner| {
            let mut entries = owner.applications.iter();
            entries.any(|entry| program.is(entry) || Program::of(entry).covers(program))
        });
        if !in_use {
            let mut entry = app(&program.name);
            entry.file_in_folder = find_file.to_owned();
            // The driver lists the newest first.
            self.store[profile].applications.insert(0, entry);
        }
        Ok(!in_use)
    }

    fn delete(&mut self, profile: usize, program: &Program) -> Result<()> {
        let entries = &mut self.store[profile].applications;
        match entries.iter().position(|entry| program.is(entry)) {
            Some(index) => {
                entries.remove(index);
                Ok(())
            }
            None => Err(NvApiError::ProgramNotFound(program.name.clone())),
        }
    }

    fn owner(&mut self, program: &str) -> Result<Option<(usize, String)>> {
        let wanted = Program::new(program, None);
        let covering = |entry: &Application| Program::of(entry).covers(&wanted);
        // An exact name counts more than a wildcard.
        let exact = |profile: &MockProfile| profile.applications.iter().any(|e| wanted.is(e));
        let any = |profile: &MockProfile| profile.applications.iter().any(covering);
        let owner = self.store.iter().position(exact);
        let owner = owner.or_else(|| self.store.iter().position(any));
        Ok(owner.map(|index| (index, self.store[index].name.clone())))
    }
}

impl MockNvApi {
    fn reindex(&mut self) {
        self.profiles.clear();
        for (index, profile) in self.store.iter().enumerate() {
            self.profiles.insert(profile.name.clone(), index);
        }
    }

    /// The value that NVIDIA gave to a setting of this profile.
    fn predefined_value(&self, profile: usize, id: u32) -> Option<SettingValue> {
        let state = self.store[profile].settings.get(&id)?;
        state
            .predefined_valid
            .then(|| state.predefined_value.clone())
    }

    /// Like DRS_RestoreProfileDefaultSetting.
    fn reset_setting(&mut self, profile: usize, id: u32) {
        let predefined = self.predefined_value(profile, id);
        let settings = &mut self.store[profile].settings;
        match (predefined, settings.get_mut(&id)) {
            (Some(value), Some(state)) => {
                state.current_value = value;
                state.current_is_predefined = true;
            }
            _ => {
                settings.remove(&id);
            }
        }
    }

    /// The seeded predefined profile carrying the reserved global name models
    /// the driver's current global profile.
    fn current_global_profile_index(&self) -> Option<usize> {
        self.profiles
            .get(GLOBAL_NAME)
            .copied()
            .filter(|&index| self.store[index].predefined)
    }

    fn load_from_text(&mut self, text: &str) {
        self.store.clear();
        self.profiles.clear();

        let mut profile_names: Vec<String> = Vec::new();
        for block in crate::nvapi::split_profile_blocks(text) {
            let Some(name) = block
                .lines()
                .find_map(|line| line.trim().strip_prefix("Profile "))
                .map(|rest| rest.trim().trim_matches('"').to_owned())
                .filter(|name| !name.is_empty())
            else {
                continue;
            };
            let index = self.ensure_profile(&name);
            for line in block.lines() {
                let trimmed = line.trim();
                if let Some(executable) = trimmed
                    .strip_prefix("Executable ")
                    .map(|rest| rest.trim().trim_matches('"'))
                {
                    if !self.store[index]
                        .applications
                        .iter()
                        .any(|application| application.name == executable)
                    {
                        self.store[index].applications.push(app(executable));
                    }
                } else if let Some(rest) = trimmed.strip_prefix("SettingID ") {
                    let mut parts = rest.splitn(2, ' ');
                    if let Some(id_text) = parts.next()
                        && let Ok(id) = u32::from_str_radix(id_text.trim_start_matches("0x"), 16)
                        && let Some(value_text) = parts.next()
                    {
                        let value = value_text.split('"').nth(1).unwrap_or("0").to_owned();
                        let parsed = SettingValue::parse_for_type(SettingType::Dword, &value)
                            .unwrap_or(SettingValue::Dword(0));
                        self.store[index]
                            .settings
                            .insert(id, state(id, SettingType::Dword, parsed, true));
                    }
                } else if let Some(find_file) = trimmed
                    .strip_prefix("FileInFolder ")
                    .map(|rest| rest.trim().trim_matches('"'))
                    && let Some(slot) = self.store[index].applications.last_mut()
                {
                    slot.file_in_folder = find_file.to_owned();
                }
            }
        }
        let _ = &mut profile_names;
        self.regenerate_persisted_text();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        driver::Backend,
        nip::{NipFindFile, NipProfile},
    };

    #[test]
    fn a_refused_conditional_app_keeps_the_existing_predefined_cover() {
        let mut backend = MockNvApi::new_mock();
        let owner = backend.profiles["Red Dead Redemption 2"];
        let executable = backend.store[owner].applications[0].name.clone();
        assert!(backend.store[owner].applications[0].predefined);
        let mut conditional = app(&executable);
        conditional.file_in_folder = "game.dll".into();
        backend.store[owner].applications.push(conditional);
        let before = backend.store[owner].applications.clone();

        let existing = backend.ensure_profile("Existing");
        backend.store[existing]
            .applications
            .push(app("unlisted.exe"));
        let mut requested = NipProfile {
            profile_name: "Existing".into(),
            ..Default::default()
        };
        requested.executables.items.push(executable.clone());
        requested.executable_find_files.items.push(NipFindFile {
            executable,
            find_file: "game.dll".into(),
        });
        let report = backend
            .import_nip(
                &NipProfiles {
                    profiles: vec![requested],
                },
                NipImportMode::Replace,
            )
            .expect("replace");
        assert_eq!(report.refused_profiles, 1);
        assert_eq!(backend.store[owner].applications, before);
        assert_eq!(backend.store[existing].applications, [app("unlisted.exe")]);
    }
}
