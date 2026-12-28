//! The driver's profile database, on top of the safe wrappers in `ffi`.

use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    path::{Path, PathBuf},
    rc::Rc,
    time::SystemTime,
};

use super::{
    NvApiError, Result, ScanOutput,
    dump::Dump,
    ffi::{
        Driver, NVAPI_EXECUTABLE_ALREADY_IN_USE, NVAPI_INVALID_USER_PRIVILEGE,
        NVAPI_PROFILE_NAME_IN_USE, NVAPI_SETTING_NOT_FOUND, NVAPI_UNICODE_STRING_MAX,
        NvApplicationV4, NvProfile, NvSetting, NvSettingValue, Profile, Session, VALUE_RAW_SIZE,
        WideName, check,
    },
};
use crate::{
    decrypt::{InternalSettingMap, decrypt_dword, decrypt_wide_raw},
    driver::Backend,
    meta::{
        DriverMetaEntry, DriverRawValue, ScannedCachedValue, ScannedSettingCache, ScannedValue,
    },
    model::{
        Application, ProfileData, ProfileEdits, ProfileSummary, SettingEdit, SettingLocation,
        SettingState, SettingType, SettingValue,
    },
    nip::{ImportReport, NipImportMode, NipProfile, NipProfiles, nip_setting_value},
    programs::{self, Database, Program, Replacement},
    win32,
};

pub struct NvApi {
    driver: Rc<Driver>,
    /// Loading the database takes far longer than any use of it, so consecutive reads share
    /// one session. It holds about 20 MB; see `release_memory`.
    session: Option<LoadedSession>,
    /// The profile names found last, in UTF-16 and each followed by a zero.
    names: Vec<u16>,
    internal_settings: InternalSettingMap,
    /// Captured once at construction; the driver gates legacy-setting writes
    /// on the process token, so errors can explain the actual remedy.
    elevated: bool,
    /// Keeps changes in the session instead of saving them, so tests can try everything on
    /// a real driver without changing it.
    #[cfg(test)]
    simulated: bool,
}

struct LoadedSession {
    session: Session,
    /// `None` if the state of the database could not be determined.
    state: Option<DatabaseState>,
}

/// Size and time of the files that hold the driver's profile database. The driver, its
/// control panel and other tools replace them with every change.
#[derive(PartialEq)]
struct DatabaseState([(u64, SystemTime); 3]);

impl DatabaseState {
    fn read() -> Option<Self> {
        let folder = Path::new(&std::env::var_os("ProgramData")?).join(r"NVIDIA Corporation\Drs");
        let state = |name: &str| {
            let file = std::fs::metadata(folder.join(name)).ok()?;
            Some((file.len(), file.modified().ok()?))
        };
        Some(Self([
            state("nvdrsdb0.bin")?,
            state("nvdrsdb1.bin")?,
            state("nvdrssel.bin")?,
        ]))
    }
}

/// A session with the current contents of the database.
fn current_session<'a>(
    slot: &'a mut Option<LoadedSession>,
    driver: &Rc<Driver>,
) -> Result<&'a mut Session> {
    // Read before loading: a change in between then only causes another load.
    let state = DatabaseState::read();
    let current = slot
        .take()
        .filter(|loaded| state.is_some() && loaded.state == state);
    let loaded = match current {
        Some(loaded) => loaded,
        None => {
            let mut session = Session::new(driver)?;
            session.load()?;
            LoadedSession { session, state }
        }
    };
    Ok(&mut slot.insert(loaded).session)
}

impl NvApi {
    pub fn new() -> Result<Self> {
        let mut api = Self {
            driver: Driver::open()?,
            session: None,
            names: Vec::new(),
            internal_settings: InternalSettingMap::default(),
            elevated: crate::elevation::is_elevated(),
            #[cfg(test)]
            simulated: false,
        };
        // Without the export, names are listed one by one and encrypted values stay as
        // they are.
        if let Ok(dump) = export_dump(api.session()?) {
            api.names = dump.names;
            api.internal_settings = dump.internal_settings;
        }
        Ok(api)
    }

    fn session(&mut self) -> Result<&mut Session> {
        current_session(&mut self.session, &self.driver)
    }

    /// Changes the database. `change` tells whether there is something to save.
    ///
    /// The session is not used again: after a failure it contains half of the change, and
    /// after a success the next reader shall see what the driver has really stored.
    fn change(&mut self, change: impl FnOnce(&Self, &mut Session) -> Result<bool>) -> Result<()> {
        self.session()?;
        let mut loaded = self.session.take().expect("just loaded");
        let changed = change(self, &mut loaded.session)?;
        #[cfg(test)]
        if self.simulated {
            self.session = Some(loaded);
            return Ok(());
        }
        if changed {
            loaded.session.save()?;
        }
        Ok(())
    }

    fn set_setting(
        &self,
        session: &mut Session,
        profile: Profile,
        id: u32,
        ty: SettingType,
        value: &SettingValue,
    ) -> Result<()> {
        let status =
            session.set_setting(profile, id, type_to_raw(ty), &value_to_raw(ty, value)?)?;
        if status == NVAPI_SETTING_NOT_FOUND || status == NVAPI_INVALID_USER_PRIVILEGE {
            return Err(self.not_accepted(id, status));
        }
        check(status, "DRS_SetSetting")
    }

    /// Gives a setting the value of NVIDIA back, or removes it if there is none.
    fn reset_setting(&self, session: &mut Session, profile: Profile, id: u32) -> Result<()> {
        let status = session.restore_setting(profile, id)?;
        match status {
            // There is nothing to reset.
            NVAPI_SETTING_NOT_FOUND => Ok(()),
            NVAPI_INVALID_USER_PRIVILEGE => Err(self.not_accepted(id, status)),
            _ => check(status, "DRS_RestoreProfileDefaultSetting"),
        }
    }

    /// The driver does not accept this setting id. When unelevated that is usually the
    /// process-token gate on legacy settings (verified: the very same writes succeed once
    /// elevated); elevated it means the driver no longer exposes the id at all.
    fn not_accepted(&self, setting_id: u32, status: i32) -> NvApiError {
        if self.elevated {
            NvApiError::SettingUnsupported { setting_id, status }
        } else {
            NvApiError::SettingNeedsElevation { setting_id, status }
        }
    }

    fn import_profile(
        &self,
        session: &mut Session,
        profile: &NipProfile,
        mode: NipImportMode,
        report: &mut ImportReport,
    ) -> Result<()> {
        let name = wide(&profile.profile_name)?;
        let existing = session.find_profile(as_name(&name)?)?;
        let handle = match existing {
            Some(handle) => handle,
            None => session.create_profile(as_name(&name)?)?,
        };
        let replace = mode == NipImportMode::Replace;
        let (conflicts, all_conflicted) = programs::import(session, handle, profile)?;
        let refused = all_conflicted && (replace || existing.is_none());
        report.add_conflicts(&profile.profile_name, &conflicts, refused);
        if refused {
            return if existing.is_none() {
                session.delete_profile(handle)
            } else {
                Ok(())
            };
        }

        if replace {
            let wanted = &profile.settings.items;
            for setting in self.own_settings(session, handle, &profile.profile_name)? {
                if setting.customized() && !wanted.iter().any(|item| item.setting_id == setting.id)
                {
                    let result = self.reset_setting(session, handle, setting.id);
                    report.count_refused(result)?;
                }
            }
        }
        for setting in &profile.settings.items {
            let value = nip_setting_value(setting).map_err(NvApiError::InvalidValue)?;
            let ty = setting.value_type.into();
            // Skip settings the running driver does not accept right now
            // (removed from the driver, or the process runs unelevated).
            report.count_refused(self.set_setting(
                session,
                handle,
                setting.setting_id,
                ty,
                &value,
            ))?;
        }
        Ok(())
    }

    /// The settings that the profile itself contains.
    fn own_settings(
        &self,
        session: &mut Session,
        profile: Profile,
        profile_name: &str,
    ) -> Result<Vec<SettingState>> {
        let mut settings = Vec::new();
        session.for_each_setting(profile, |setting| {
            settings.push(setting_to_model(
                setting,
                profile_name,
                &self.internal_settings,
            )?);
            Ok(())
        })?;
        Ok(settings)
    }
}

/// The text export of the database.
fn export_dump(session: &Session) -> Result<Dump> {
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("nvoxide-{}-{stamp}.txt", std::process::id()));
    let raw = session
        .save_file(as_name(&wide(&path.to_string_lossy())?)?)
        .and_then(|()| std::fs::read(&path).map_err(|error| NvApiError::Io(error.to_string())));
    let _ = std::fs::remove_file(&path);
    Ok(Dump::parse(&raw?))
}

/// All profiles of the session. `names` are the names found last.
///
/// Asking the driver for them one by one takes quadratic time, a quarter of a second
/// for its 8,000 profiles. Finding a profile by name is fast, so the names from the text
/// export are used where possible. The result does not depend on that text being right:
/// it counts only if it leads to as many different profiles as the driver has.
fn all_profiles(session: &Session, names: &mut Vec<u16>) -> Result<Vec<Profile>> {
    if let Some(profiles) = profiles_by_name(session, names)? {
        return Ok(profiles);
    }
    // Profiles were added or removed since the last export.
    if let Ok(dump) = export_dump(session) {
        *names = dump.names;
        if let Some(profiles) = profiles_by_name(session, names)? {
            return Ok(profiles);
        }
    }
    let mut profiles = Vec::new();
    for index in 0..session.profile_count()? {
        let Some(profile) = session.profile_at(index)? else {
            break;
        };
        profiles.push(profile);
    }
    Ok(profiles)
}

/// The profiles with these names, if they are all there are.
fn profiles_by_name(session: &Session, names: &[u16]) -> Result<Option<Vec<Profile>>> {
    let count = session.profile_count()? as usize;
    let mut profiles = Vec::with_capacity(count.min(65_536));
    let mut seen = HashSet::with_capacity(count.min(65_536));
    for name in names.split_inclusive(|unit| *unit == 0) {
        let Some(name) = WideName::new(name) else {
            return Ok(None);
        };
        match session.find_profile(name)? {
            Some(profile) if seen.insert(profile) => profiles.push(profile),
            _ => return Ok(None),
        }
    }
    Ok((profiles.len() == count).then_some(profiles))
}

/// Every operation reads the database in the state it has at that moment, and uses one
/// session from start to end.
impl Backend for NvApi {
    fn driver_version(&mut self) -> Result<(u32, String)> {
        self.driver.version()
    }

    fn profiles(&mut self) -> Result<Vec<ProfileSummary>> {
        let session = current_session(&mut self.session, &self.driver)?;
        let mut handles = all_profiles(session, &mut self.names)?;
        // Unlike upstream, predefined profiles without applications are listed: the user may
        // have removed the last one, and the driver does not tell these from NVIDIA's own.
        if let Ok(global) = session.global_profile() {
            handles.retain(|handle| *handle != global);
        }
        let mut profiles = summaries(session, handles)?;
        profiles.sort_by_cached_key(|profile| by_name(&profile.name));
        Ok(profiles)
    }

    fn all_profiles(&mut self) -> Result<Vec<ProfileSummary>> {
        let session = current_session(&mut self.session, &self.driver)?;
        let handles = all_profiles(session, &mut self.names)?;
        summaries(session, handles)
    }

    fn total_profile_count(&mut self) -> Result<usize> {
        Ok(self.session()?.profile_count()? as usize)
    }

    fn profile(&mut self, name: &str, resolve_ids: &[u32]) -> Result<ProfileData> {
        let session = current_session(&mut self.session, &self.driver)?;
        let handle = find_profile(session, name)?;
        let summary = profile_summary(session.info(handle)?);
        let applications = applications(session, handle)?;
        let internal = &self.internal_settings;
        let mut settings = HashMap::with_capacity(resolve_ids.len());
        session.for_each_setting(handle, |setting| {
            let state = setting_to_model(setting, &summary.name, internal)?;
            settings.insert(state.id, state);
            Ok(())
        })?;
        // Upstream's GetSettingsForProfile reads *every* known setting id with
        // DRS_GetSetting, which resolves through profile -> global -> base, so
        // rows show the effective value instead of looking unset. A single
        // bad id must not fail the whole profile load: the driver can
        // reject a stale or driver-removed id, and that only means the row
        // stays unset (upstream skips the same way).
        for &id in resolve_ids {
            if id == 0 || settings.contains_key(&id) {
                continue;
            }
            match session.setting(handle, id) {
                Ok(Some(setting)) => {
                    settings.insert(id, setting_to_model(setting, &summary.name, internal)?);
                }
                Ok(None) | Err(NvApiError::Status { .. }) => {}
                Err(error) => return Err(error),
            }
        }
        settings.shrink_to_fit();
        let mut inherited = HashMap::new();
        let global = session.global_profile().ok();
        if let Some(global) = global.filter(|global| *global != handle) {
            for state in settings.values() {
                if !state.customized() || state.predefined_valid {
                    continue;
                }
                if let Ok(Some(setting)) = session.setting(global, state.id) {
                    let name = "Global Driver Profile";
                    let state = setting_to_model(setting, name, internal)?;
                    inherited.insert(state.id, state.effective_value().clone());
                }
            }
        }
        Ok(ProfileData {
            summary,
            applications,
            settings,
            inherited,
        })
    }

    fn apply_edits(&mut self, profile: &str, edits: &ProfileEdits) -> Result<()> {
        if edits.is_empty() {
            return Ok(());
        }
        self.change(|api, session| {
            let handle = find_profile(session, profile)?;
            for (&id, edit) in &edits.settings {
                let result = match edit {
                    SettingEdit::Set {
                        setting_type,
                        value,
                    } => api.set_setting(session, handle, id, *setting_type, value),
                    SettingEdit::Reset => api.reset_setting(session, handle, id),
                };
                // Name the offending row: a failed write inside a multi-edit batch is
                // otherwise unattributable.
                result.map_err(|error| NvApiError::SettingWrite {
                    setting_id: id,
                    source: Box::new(error),
                })?;
            }
            Ok(true)
        })
    }

    fn import_nip(&mut self, profiles: &NipProfiles, mode: NipImportMode) -> Result<ImportReport> {
        let mut report = ImportReport::default();
        profiles.validate().map_err(NvApiError::InvalidValue)?;
        self.change(|api, session| {
            let replacements = if mode == NipImportMode::Replace {
                let targets = profiles
                    .profiles
                    .iter()
                    .map(|profile| {
                        let name = wide(&profile.profile_name)?;
                        Ok((session.find_profile(as_name(&name)?)?, profile))
                    })
                    .collect::<Result<Vec<_>>>()?;
                programs::prepare_replace(session, &targets)?
            } else {
                (0..profiles.profiles.len())
                    .map(|_| Replacement::Apply)
                    .collect()
            };
            for (profile, replacement) in profiles.profiles.iter().zip(replacements) {
                match replacement {
                    Replacement::Apply => {
                        api.import_profile(session, profile, mode, &mut report)?
                    }
                    Replacement::Preserve(conflicts) => {
                        report.add_conflicts(&profile.profile_name, &conflicts, true)
                    }
                }
            }
            Ok(report.refused_profiles < profiles.profiles.len())
        })?;
        Ok(report)
    }

    fn restore_profile(&mut self, profile: &str) -> Result<()> {
        self.change(|api, session| {
            let handle = find_profile(session, profile)?;
            if session.info(handle)?.is_predefined != 0 {
                // Predefined profiles go through DRS_RestoreProfileDefault:
                // the driver reverts their current values to the predefined ones.
                session.restore_profile(handle)?;
                return Ok(true);
            }
            // Upstream ResetProfile parity: user-created profiles are reset by
            // deleting each CurrentProfile setting individually; saving is only
            // needed when something was actually removed.
            let mut removed = false;
            for setting in api.own_settings(session, handle, profile)? {
                if setting.location == SettingLocation::CurrentProfile {
                    let status = session.delete_setting(handle, setting.id)?;
                    removed |= was_present(status, "DRS_DeleteProfileSetting")?;
                }
            }
            Ok(removed)
        })
    }

    fn restore_all(&mut self) -> Result<()> {
        self.change(|_, session| session.restore_all().map(|()| true))
    }

    fn create_profile(&mut self, name: &str) -> Result<()> {
        let wide_name = wide(name)?;
        self.change(
            |_, session| match session.create_profile(as_name(&wide_name)?) {
                Err(NvApiError::Status { status, .. }) if status == NVAPI_PROFILE_NAME_IN_USE => {
                    Err(NvApiError::ProfileExists(name.to_owned()))
                }
                created => created.map(|_| true),
            },
        )
    }

    fn delete_profile(&mut self, name: &str) -> Result<()> {
        self.change(|_, session| {
            let handle = find_profile(session, name)?;
            // Upstream parity: the current global profile is never
            // deletable, and every application must be removed first —
            // otherwise orphaned app entries keep blocking
            // DRS_CreateApplication with EXECUTABLE_ALREADY_IN_USE later.
            if session
                .global_profile()
                .is_ok_and(|global| global == handle)
            {
                return Err(NvApiError::GlobalProfileUndeletable);
            }
            for app in applications(session, handle)? {
                session.delete(handle, &Program::of(&app))?;
            }
            session.delete_profile(handle)?;
            Ok(true)
        })
    }

    fn add_application(
        &mut self,
        profile: &str,
        name: &str,
        find_file: Option<&str>,
    ) -> Result<()> {
        self.change(|_, session| {
            let handle = find_profile(session, profile)?;
            programs::add(session, handle, &Program::new(name, find_file)).map(|()| true)
        })
    }

    fn delete_application(&mut self, profile: &str, program: &Program) -> Result<()> {
        self.change(|_, session| {
            let handle = find_profile(session, profile)?;
            session.delete(handle, program).map(|()| true)
        })
    }

    fn save_text(&mut self, path: &Path) -> Result<()> {
        let path = wide(&path.to_string_lossy())?;
        self.session()?.save_file(as_name(&path)?)
    }

    fn load_text(&mut self, path: &Path) -> Result<()> {
        let path = wide(&path.to_string_lossy())?;
        self.session = None;
        let mut session = Session::new(&self.driver)?;
        session.load_file(as_name(&path)?)?;
        #[cfg(test)]
        if self.simulated {
            let state = DatabaseState::read();
            self.session = Some(LoadedSession { session, state });
            return Ok(());
        }
        session.save()
    }

    fn available_setting_ids(&mut self) -> Result<Vec<u32>> {
        self.driver.setting_ids()
    }

    fn setting_name(&mut self, id: u32) -> Result<String> {
        Ok(wide_to_string(&self.driver.setting_name(id)?))
    }

    /// Driver-source metadata snapshot per id, mirroring the parts of
    /// `DriverSettingMetaService.GetDriverSettingMetaInternal` the UI needs:
    /// resolved name, reported type (only trustworthy when values exist), defaults
    /// and all enumerated predefined values.
    fn describe_settings(&mut self, ids: &[u32]) -> Vec<(u32, DriverMetaEntry)> {
        let mut values = Driver::values_buffer();
        let mut describe = |id: u32| {
            // Upstream's 571.96 overflow workaround.
            if (id & 0xFFFF_F000) == 0x10C7_D000 {
                return None;
            }
            let reliable_type = self.driver.setting_values(id, &mut values)?;
            let mut name = wide_to_string(&self.driver.setting_name(id).ok()?);
            if name.trim().is_empty() {
                name = format!("0x{id:08X}");
            }
            let raw_type = if reliable_type {
                values.setting_type
            } else {
                -1
            };
            let list = values.values();
            Some(DriverMetaEntry {
                name,
                reported_type_raw: raw_type,
                reliable_type,
                default_value: (!list.is_empty())
                    .then(|| raw_to_driver_value(raw_type, &values.default_value)),
                values: if reliable_type {
                    list.iter()
                        .map(|raw| raw_to_driver_value(raw_type, raw))
                        .collect()
                } else {
                    Vec::new()
                },
            })
        };
        ids.iter()
            .filter_map(|&id| Some((id, describe(id)?)))
            .collect()
    }

    /// Port of DrsScannerService.ScanProfileSettingsAsync.
    fn scan_profiles(
        &mut self,
        just_modified: bool,
        progress: &mut dyn FnMut(u32),
    ) -> Result<ScanOutput> {
        let session = current_session(&mut self.session, &self.driver)?;
        let handles = all_profiles(session, &mut self.names)?;
        let internal = &self.internal_settings;
        let total = handles.len().max(1);
        let mut output = ScanOutput::default();
        let mut positions = HashMap::new();
        let mut reported = None;

        for (position, handle) in handles.into_iter().enumerate() {
            let percent = (position * 100 / total) as u32;
            if reported.replace(percent) != Some(percent) {
                progress(percent);
            }
            // One corrupt profile must not abort the whole scan: skip it and
            // continue with the rest, like upstream's per-profile try/catch.
            let info = match session.info(handle) {
                Ok(info) => info,
                Err(NvApiError::Status { .. }) => continue,
                Err(error) => return Err(error),
            };
            let name = wide_to_string(&info.profile_name);
            let user_profile = info.is_predefined == 0;
            let has_applications = info.num_of_apps > 0;
            let mut modified = user_profile;
            if info.num_of_settings > 0 && !(modified && just_modified) {
                let scanned = session.for_each_setting(handle, |setting| {
                    modified |= setting.setting_location == 0 && setting.is_current_predefined == 0;
                    if !just_modified {
                        let state = setting_to_model(setting, &name, internal)?;
                        add_scanned(&mut output.cached, &mut positions, &name, &state);
                    }
                    Ok(())
                });
                match scanned {
                    Ok(()) | Err(NvApiError::Status { .. }) => {}
                    Err(error) => return Err(error),
                }
            }
            // Match ProfileData::customized without constructing strings for every
            // application, or enumerating them on profiles we already know changed.
            if !modified && has_applications {
                let scanned = session.for_each_application(handle, |app| {
                    modified |= app.is_predefined == 0;
                });
                match scanned {
                    Ok(()) | Err(NvApiError::Status { .. }) => {}
                    Err(error) => return Err(error),
                }
            }
            if user_profile {
                output.user_profiles.push(name.clone());
            }
            if modified {
                output.modified_profiles.push(name);
            }
        }

        progress(100);
        output
            .modified_profiles
            .sort_by_cached_key(|name| by_name(name));
        output
            .user_profiles
            .sort_by_cached_key(|name| by_name(name));
        Ok(output)
    }

    /// Asks with full paths, because many entries only apply together with a file
    /// or folder next to the executable.
    fn find_profiles_by_path(
        &mut self,
        games: &[Vec<PathBuf>],
    ) -> Result<Vec<Vec<Option<String>>>> {
        let session = self.session()?;
        let mut failure = None;
        let mut find = |path: &PathBuf| -> Result<Option<String>> {
            // Paths longer than the driver's strings have no profile.
            let Ok(path) = wide(&path.to_string_lossy()) else {
                return Ok(None);
            };
            match session.find_application(as_name(&path)?) {
                Ok(None) => Ok(None),
                Ok(Some(profile)) => Ok(Some(wide_to_string(&session.info(profile)?.profile_name))),
                Err(error @ NvApiError::Status { .. }) => {
                    failure.get_or_insert(error);
                    Ok(None)
                }
                Err(error) => Err(error),
            }
        };
        let output = games
            .iter()
            .map(|executables| {
                executables
                    .iter()
                    .map(&mut find)
                    .collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()?;
        // Single failures only cost that executable; if nothing worked,
        // the reason matters.
        match failure {
            Some(error) if output.iter().flatten().all(Option::is_none) => Err(error),
            _ => Ok(output),
        }
    }

    fn release_memory(&mut self) {
        self.session = None;
    }
}

fn find_profile(session: &Session, name: &str) -> Result<Profile> {
    // A user-created profile may be named exactly like the reserved
    // global one: the exact-name lookup wins, and the current global
    // profile is only the fallback for the reserved name when the
    // driver has no profile with it.
    if let Some(profile) = session.find_profile(as_name(&wide(name)?)?)? {
        return Ok(profile);
    }
    if name.eq_ignore_ascii_case("Global Driver Profile")
        && let Ok(global) = session.global_profile()
    {
        return Ok(global);
    }
    Err(NvApiError::ProfileNotFound(name.to_owned()))
}

fn applications(session: &mut Session, profile: Profile) -> Result<Vec<Application>> {
    let mut output = Vec::new();
    session.for_each_application(profile, |raw| output.push(application(raw)))?;
    Ok(output)
}

fn application(raw: &NvApplicationV4) -> Application {
    Application {
        name: wide_to_string(&raw.app_name),
        friendly_name: wide_to_string(&raw.user_friendly_name),
        launcher: wide_to_string(&raw.launcher),
        file_in_folder: wide_to_string(&raw.file_in_folder),
        command_line: wide_to_string(&raw.command_line),
        predefined: raw.is_predefined != 0,
        metro: raw.bitvector1 & 1 != 0,
        command_line_app: raw.bitvector1 & 2 != 0,
    }
}

impl ImportReport {
    /// Counts what the driver does not accept; other errors stay errors.
    fn count_refused(&mut self, result: Result<()>) -> Result<()> {
        match result {
            Err(NvApiError::SettingUnsupported { .. }) => self.unknown_settings += 1,
            Err(NvApiError::SettingNeedsElevation { .. }) => self.restricted_settings += 1,
            result => result?,
        }
        Ok(())
    }
}

impl Database for Session {
    type Profile = Profile;

    fn programs(&mut self, profile: Profile) -> Result<Vec<Application>> {
        applications(self, profile)
    }

    fn create(&mut self, profile: Profile, program: &Program) -> Result<bool> {
        let find_file = program.find_file.as_deref().map(wide).transpose()?;
        let find_file = find_file.as_deref().map(as_name).transpose()?;
        let status =
            self.create_application(profile, as_name(&wide(&program.name)?)?, find_file)?;
        if status == NVAPI_EXECUTABLE_ALREADY_IN_USE {
            return Ok(false);
        }
        check(status, "DRS_CreateApplication").map(|()| true)
    }

    fn delete(&mut self, profile: Profile, program: &Program) -> Result<()> {
        let found = self.delete_application(profile, |raw| program.is(&application(raw)))?;
        if found {
            Ok(())
        } else {
            Err(NvApiError::ProgramNotFound(program.name.clone()))
        }
    }

    fn owner(&mut self, program: &str) -> Result<Option<(Profile, String)>> {
        let Some(owner) = self.find_application(as_name(&wide(program)?)?)? else {
            return Ok(None);
        };
        let name = wide_to_string(&self.info(owner)?.profile_name);
        Ok(Some((owner, name)))
    }
}

/// Settings the running driver no longer exposes count as absent.
fn was_present(status: i32, operation: &'static str) -> Result<bool> {
    if status == NVAPI_SETTING_NOT_FOUND || status == NVAPI_INVALID_USER_PRIVILEGE {
        return Ok(false);
    }
    check(status, operation).map(|()| true)
}

/// Adds one observed predefined value (AddScannedSettingToCache).
fn add_scanned(
    cached: &mut Vec<ScannedSettingCache>,
    positions: &mut HashMap<u32, usize>,
    profile_name: &str,
    state: &SettingState,
) {
    let position = match positions.entry(state.id) {
        Entry::Occupied(position) => *position.get(),
        Entry::Vacant(vacant) => {
            cached.push(ScannedSettingCache {
                id: state.id,
                setting_type: state.setting_type,
                profile_count: 0,
                values: Vec::new(),
            });
            *vacant.insert(cached.len() - 1)
        }
    };
    if !state.predefined_valid {
        return;
    }
    let entry = &mut cached[position];
    if (state.id & 0x7000_0000) == 0x7000_0000 {
        entry.profile_count += 1;
        return;
    }
    let value = match &state.predefined_value {
        SettingValue::Dword(value) => ScannedValue::Dword(*value),
        SettingValue::Qword(value) => ScannedValue::Qword(*value),
        SettingValue::WideString(value) => ScannedValue::String(value.clone()),
        SettingValue::Binary(bytes) => ScannedValue::Binary(bytes.clone()),
        // Upstream's Add*Value handling never feeds ANSI strings into the scan cache.
        SettingValue::AnsiString(_) => return,
    };
    entry.profile_count += 1;
    if let Some(existing) = entry.values.iter_mut().find(|cached| cached.value == value) {
        existing.profile_count += 1;
        existing.profile_names.push_str(", ");
        existing.profile_names.push_str(profile_name);
    } else {
        entry.values.push(ScannedCachedValue {
            value,
            profile_names: profile_name.to_owned(),
            profile_count: 1,
        });
    }
}

/// Sorts without regard to case. Some names only differ in that, so it decides second.
fn by_name(name: &str) -> (String, String) {
    (name.to_lowercase(), name.to_owned())
}

fn summaries(session: &mut Session, profiles: Vec<Profile>) -> Result<Vec<ProfileSummary>> {
    profiles
        .into_iter()
        .map(|profile| session.info(profile).map(profile_summary))
        .collect()
}

fn profile_summary(raw: &NvProfile) -> ProfileSummary {
    ProfileSummary {
        name: wide_to_string(&raw.profile_name),
        predefined: raw.is_predefined != 0,
        application_count: raw.num_of_apps,
        setting_count: raw.num_of_settings,
        gpu_support: raw.gpu_support,
    }
}

fn setting_to_model(
    raw: &NvSetting,
    profile_name: &str,
    internal: &InternalSettingMap,
) -> Result<SettingState> {
    let ty = type_from_raw(raw.setting_type)?;
    let current_is_predefined = raw.is_current_predefined != 0;
    let encrypted = raw.is_predefined_valid != 0 && internal.contains(profile_name, raw.setting_id);
    let value = |value: &NvSettingValue, encrypted: bool| match ty {
        SettingType::Dword if encrypted => {
            SettingValue::Dword(decrypt_dword(value.dword(), raw.setting_id))
        }
        SettingType::WideString if encrypted => {
            SettingValue::WideString(decrypt_wide_raw(&value.raw, raw.setting_id))
        }
        SettingType::Dword => SettingValue::Dword(value.dword()),
        SettingType::Binary => SettingValue::Binary(value.binary()),
        SettingType::AnsiString => SettingValue::AnsiString(value.ansi()),
        SettingType::WideString => SettingValue::WideString(value.wide()),
        SettingType::Qword => SettingValue::Qword(value.qword()),
    };
    Ok(SettingState {
        id: raw.setting_id,
        driver_name: wide_to_string(&raw.setting_name),
        setting_type: ty,
        location: match raw.setting_location {
            0 => SettingLocation::CurrentProfile,
            1 => SettingLocation::GlobalProfile,
            2 => SettingLocation::BaseProfile,
            3 => SettingLocation::DefaultProfile,
            other => SettingLocation::Unknown(other),
        },
        current_is_predefined,
        predefined_valid: raw.is_predefined_valid != 0,
        predefined_value: value(&raw.predefined_value, encrypted),
        current_value: value(&raw.current_value, encrypted && current_is_predefined),
    })
}

fn type_from_raw(value: i32) -> Result<SettingType> {
    match value {
        0 => Ok(SettingType::Dword),
        1 => Ok(SettingType::Binary),
        2 => Ok(SettingType::AnsiString),
        3 => Ok(SettingType::WideString),
        4 => Ok(SettingType::Qword),
        _ => Err(NvApiError::InvalidValue(format!(
            "unknown NVDRS setting type {value}"
        ))),
    }
}

fn type_to_raw(value: SettingType) -> i32 {
    match value {
        SettingType::Dword => 0,
        SettingType::Binary => 1,
        SettingType::AnsiString => 2,
        SettingType::WideString => 3,
        SettingType::Qword => 4,
    }
}

fn raw_to_driver_value(raw_type: i32, raw: &NvSettingValue) -> DriverRawValue {
    match raw_type {
        0 => DriverRawValue::Dword(raw.dword()),
        4 => DriverRawValue::Qword(raw.qword()),
        1 => DriverRawValue::Binary(raw.binary()),
        2 => DriverRawValue::AnsiString(raw.ansi()),
        _ => DriverRawValue::WideString(raw.wide()),
    }
}

impl NvSettingValue {
    fn dword(&self) -> u32 {
        u32::from_le_bytes(*self.raw.first_chunk().expect("larger"))
    }

    fn qword(&self) -> u64 {
        u64::from_le_bytes(*self.raw.first_chunk().expect("larger"))
    }

    fn binary(&self) -> Vec<u8> {
        let length = (self.dword() as usize).min(VALUE_RAW_SIZE - 4);
        self.raw[4..4 + length].to_vec()
    }

    fn ansi(&self) -> String {
        let end = self
            .raw
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(VALUE_RAW_SIZE);
        win32::ansi_to_string(&self.raw[..end])
    }

    fn wide(&self) -> String {
        let units = self
            .raw
            .as_chunks()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes(*unit));
        char::decode_utf16(units.take_while(|unit| *unit != 0))
            .map(|character| character.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    }
}

fn value_to_raw(ty: SettingType, value: &SettingValue) -> Result<NvSettingValue> {
    let too_long = |text: String| NvApiError::InvalidValue(text);
    let bytes = match (ty, value) {
        (SettingType::Dword, SettingValue::Dword(value)) => value.to_le_bytes().to_vec(),
        (SettingType::Qword, SettingValue::Qword(value)) => value.to_le_bytes().to_vec(),
        (SettingType::Binary, SettingValue::Binary(value)) => {
            const LIMIT: usize = VALUE_RAW_SIZE - 4;
            if value.len() > LIMIT {
                return Err(too_long(format!(
                    "binary value is {} bytes; maximum is {LIMIT}",
                    value.len()
                )));
            }
            [&(value.len() as u32).to_le_bytes(), value.as_slice()].concat()
        }
        (SettingType::AnsiString, SettingValue::AnsiString(value)) => {
            let bytes = win32::string_to_ansi(value);
            if bytes.len() >= VALUE_RAW_SIZE {
                return Err(too_long("ANSI string is too long".into()));
            }
            bytes
        }
        (SettingType::WideString, SettingValue::WideString(value)) => {
            let bytes: Vec<u8> = value.encode_utf16().flat_map(u16::to_le_bytes).collect();
            if bytes.len() >= VALUE_RAW_SIZE {
                return Err(too_long("wide string is too long".into()));
            }
            bytes
        }
        _ => {
            return Err(NvApiError::InvalidValue(
                "setting type/value mismatch".into(),
            ));
        }
    };
    let mut raw = [0; VALUE_RAW_SIZE];
    raw[..bytes.len()].copy_from_slice(&bytes);
    Ok(NvSettingValue { raw })
}

fn wide_to_string(value: &[u16]) -> String {
    let end = value
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(value.len());
    String::from_utf16_lossy(&value[..end])
}

/// Text for the driver, for [`as_name`].
fn wide(value: &str) -> Result<Vec<u16>> {
    let text: Vec<u16> = value.encode_utf16().chain([0]).collect();
    as_name(&text)?;
    Ok(text)
}

fn as_name(text: &[u16]) -> Result<WideName<'_>> {
    WideName::new(text).ok_or_else(|| {
        NvApiError::InvalidValue(format!(
            "text contains a zero character or exceeds {} UTF-16 code units",
            NVAPI_UNICODE_STRING_MAX - 1
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ANSI values marshal through the system codepage (upstream parity);
    /// ASCII must round-trip byte-exact in every codepage.
    #[test]
    fn values_survive_the_way_to_the_driver_and_back() {
        for text in [
            "C:\\Program Files\\NVIDIA Corporation\\nvngx.dll",
            "",
            "0123456789",
        ] {
            let raw = value_to_raw(
                SettingType::AnsiString,
                &SettingValue::AnsiString(text.into()),
            );
            assert_eq!(raw.expect("fits").ansi(), text);
        }
        for text in ["Grüße 🎮", ""] {
            let raw = value_to_raw(
                SettingType::WideString,
                &SettingValue::WideString(text.into()),
            );
            assert_eq!(raw.expect("fits").wide(), text);
        }
        let raw = value_to_raw(SettingType::Dword, &SettingValue::Dword(0xDEAD_BEEF));
        assert_eq!(raw.expect("fits").dword(), 0xDEAD_BEEF);
        let raw = value_to_raw(SettingType::Qword, &SettingValue::Qword(u64::MAX - 1));
        assert_eq!(raw.expect("fits").qword(), u64::MAX - 1);
        let raw = value_to_raw(SettingType::Binary, &SettingValue::Binary(vec![1, 2, 3]));
        assert_eq!(raw.expect("fits").binary(), [1, 2, 3]);
    }

    #[test]
    fn values_that_do_not_fit_are_refused() {
        let refused = |ty, value| value_to_raw(ty, &value).is_err();
        assert!(refused(
            SettingType::Binary,
            SettingValue::Binary(vec![0; VALUE_RAW_SIZE - 3])
        ));
        assert!(!refused(
            SettingType::Binary,
            SettingValue::Binary(vec![0; VALUE_RAW_SIZE - 4])
        ));
        assert!(refused(
            SettingType::WideString,
            SettingValue::WideString("x".repeat(2050))
        ));
        assert!(!refused(
            SettingType::WideString,
            SettingValue::WideString("x".repeat(2049))
        ));
        assert!(refused(
            SettingType::AnsiString,
            SettingValue::AnsiString("x".repeat(4100))
        ));
        assert!(refused(SettingType::Dword, SettingValue::Qword(1)));
    }

    #[test]
    fn a_corrupt_binary_length_stays_inside_the_value() {
        let mut raw = NvSettingValue {
            raw: [7; VALUE_RAW_SIZE],
        };
        raw.raw[..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(raw.binary().len(), VALUE_RAW_SIZE - 4);
    }

    #[test]
    fn text_for_the_driver_has_a_limit() {
        assert!(wide(&"x".repeat(NVAPI_UNICODE_STRING_MAX - 1)).is_ok());
        assert!(wide(&"x".repeat(NVAPI_UNICODE_STRING_MAX)).is_err());
        assert!(wide("a\0b").is_err());
    }
}

#[cfg(test)]
mod simulation;
