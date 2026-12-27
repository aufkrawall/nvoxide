use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::meta::{
    DriverMetaEntry, DriverRawValue, ScannedCachedValue, ScannedSettingCache, ScannedValue,
};
use crate::{
    decrypt::{InternalSettingMap, decrypt_dword, decrypt_wide_raw},
    model::{
        Application, ProfileData, ProfileEdits, ProfileSummary, SettingEdit, SettingLocation,
        SettingState, SettingType, SettingValue,
    },
    nip::{NipImportMode, NipProfile, NipProfiles, find_file_for, nip_setting_value},
};
use std::collections::HashMap;

#[derive(Debug, Error)]
pub enum NvApiError {
    #[error("NVIDIA NVAPI is only available on Windows")]
    #[allow(dead_code)] // only constructed by the non-Windows stub
    UnsupportedPlatform,
    #[error("unable to load NVAPI: {0}")]
    Library(String),
    #[error("NVAPI function {0} is unavailable")]
    MissingFunction(&'static str),
    #[error("NVAPI {operation} failed with status {status}")]
    Status {
        operation: &'static str,
        status: i32,
    },
    #[error(
        "setting 0x{setting_id:08X} is not exposed by this driver (NVAPI status {status}); \
         the driver rejects writes for it on every profile, it was likely removed in this driver version"
    )]
    SettingUnsupported { setting_id: u32, status: i32 },
    #[error(
        "setting 0x{setting_id:08X} was rejected because this process is not running as administrator; \
         the driver refuses compatibility-setting writes from non-elevated processes (NVAPI status {status})"
    )]
    SettingNeedsElevation { setting_id: u32, status: i32 },
    #[error("profile not found: {0}")]
    ProfileNotFound(String),
    #[error("the current global driver profile cannot be deleted")]
    GlobalProfileUndeletable,
    #[error("{source} while writing setting 0x{setting_id:08X}")]
    SettingWrite {
        setting_id: u32,
        #[source]
        source: Box<NvApiError>,
    },
    #[error("invalid setting value: {0}")]
    InvalidValue(String),
    #[error("I/O error: {0}")]
    Io(String),
}

pub type Result<T> = std::result::Result<T, NvApiError>;

/// Public accessor for the mock backend.
pub fn split_profile_blocks_public(content: &str) -> Vec<&str> {
    split_profile_blocks(content)
}

/// Result payload of a modified-profile scan (DrsScannerService parity).
#[derive(Debug, Clone, Default)]
pub struct ScanOutput {
    pub modified_profiles: Vec<String>,
    pub user_profiles: Vec<String>,
    pub cached: Vec<ScannedSettingCache>,
}

/// Splits an NVIDIA text dump into `Profile ... EndProfile` blocks.
///
/// Offsets are tracked against the raw content (line endings may be `\n` or
/// `\r\n`), so block boundaries stay byte-exact for both styles. The previous
/// `str::lines()`-based accounting silently stripped `\r`, which shifted every
/// offset one byte left per CRLF line and truncated the last setting of long
/// blocks.
fn split_profile_blocks(content: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
    let mut start: Option<usize> = None;
    let mut offset = 0usize;
    while offset < content.len() {
        let end = content[offset..]
            .find('\n')
            .map_or(content.len(), |position| offset + position);
        let line = &content[offset..end];
        let trimmed = line.trim_start().trim_end_matches('\r');
        if trimmed.starts_with("Profile ") && start.is_none() {
            start = Some(offset);
        } else if trimmed == "EndProfile"
            && let Some(begin) = start.take()
        {
            let mut block_end = end;
            if content[..block_end].ends_with('\r') {
                block_end -= 1;
            }
            blocks.push(&content[begin..block_end]);
        }
        offset = end + 1;
    }
    blocks
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;

    #[derive(Debug)]
    pub struct NvApi;

    impl NvApi {
        pub fn new() -> Result<Self> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn driver_version(&self) -> Result<(u32, String)> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn profiles(&self) -> Result<Vec<ProfileSummary>> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn profile(&self, _name: &str, _resolve_ids: &[u32]) -> Result<ProfileData> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn apply_edits(&self, _profile: &str, _edits: &ProfileEdits) -> Result<()> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn import_nip(&self, _profiles: &NipProfiles, _mode: NipImportMode) -> Result<()> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn restore_profile(&self, _profile: &str) -> Result<()> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn restore_all(&self) -> Result<()> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn create_profile(&self, _name: &str) -> Result<()> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn delete_profile(&self, _name: &str) -> Result<()> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn add_application(
            &self,
            _profile: &str,
            _name: &str,
            _find_file: Option<&str>,
        ) -> Result<()> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn delete_application(&self, _profile: &str, _name: &str) -> Result<()> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn save_text(&self, _path: &Path) -> Result<()> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn load_text(&self, _path: &Path) -> Result<()> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn available_setting_ids(&self) -> Result<Vec<u32>> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn setting_name(&self, _id: u32) -> Result<String> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn describe_settings(&self, _ids: &[u32]) -> Vec<(u32, DriverMetaEntry)> {
            Vec::new()
        }
        pub fn all_profiles(&self) -> Result<Vec<ProfileSummary>> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn total_profile_count(&self) -> Result<usize> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn scan_profiles(&self, _just_modified: bool) -> Result<ScanOutput> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn find_profiles_by_path(
            &self,
            _games: &[Vec<PathBuf>],
        ) -> Result<Vec<Vec<Option<String>>>> {
            Err(NvApiError::UnsupportedPlatform)
        }
        pub fn find_profiles_using_application(&self, _application: &str) -> Vec<String> {
            Vec::new()
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::{
        ffi::{c_char, c_void},
        mem::size_of,
        ptr::null_mut,
    };

    use libloading::Library;

    use super::*;

    const NVAPI_OK: i32 = 0;
    const NVAPI_END_ENUMERATION: i32 = -7;
    const NVAPI_SETTING_NOT_FOUND: i32 = -160;
    const NVAPI_PROFILE_NOT_FOUND: i32 = -163;
    const NVAPI_EXECUTABLE_NOT_FOUND: i32 = -166;
    // Returned by DRS_SetSetting / DRS_DeleteProfileSetting for setting ids the
    // driver does not expose at all (the same ids report NVAPI_SETTING_NOT_FOUND
    // (-160) from DRS_GetSetting / DRS_GetSettingNameFromId and are missing from
    // DRS_EnumAvailableSettingIds). Empirically established on 6xx drivers: only
    // exposed ids are accepted, and the rejection happens on every profile —
    // global, base and per-application alike — regardless of value or location.
    const NVAPI_SETTING_NOT_REGISTERED: i32 = -137;
    // Shares its numeric value with NVAPI_SETTING_NOT_REGISTERED; DRS_CreateApplication
    // reports it when the executable is already owned by a profile.
    const NVAPI_EXECUTABLE_ALREADY_IN_USE: i32 = -137;
    const NVAPI_UNICODE_STRING_MAX: usize = 2048;
    const NVAPI_SHORT_STRING_MAX: usize = 64;
    const NVAPI_SETTING_MAX_VALUES: usize = 100;
    const VALUE_RAW_SIZE: usize = 4100;

    type Handle = *mut c_void;
    type QueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;
    type InitializeFn = unsafe extern "C" fn() -> i32;
    type UnloadFn = unsafe extern "C" fn() -> i32;
    type DriverVersionFn = unsafe extern "C" fn(*mut u32, *mut c_char) -> i32;
    type CreateSessionFn = unsafe extern "C" fn(*mut Handle) -> i32;
    type DestroySessionFn = unsafe extern "C" fn(Handle) -> i32;
    type SessionFn = unsafe extern "C" fn(Handle) -> i32;
    type FileFn = unsafe extern "C" fn(Handle, *const u16) -> i32;
    type CreateProfileFn = unsafe extern "C" fn(Handle, *mut NvProfile, *mut Handle) -> i32;
    type DeleteProfileFn = unsafe extern "C" fn(Handle, Handle) -> i32;
    type GetCurrentGlobalProfileFn = unsafe extern "C" fn(Handle, *mut Handle) -> i32;
    type ProfileInfoFn = unsafe extern "C" fn(Handle, Handle, *mut NvProfile) -> i32;
    type FindProfileByNameFn = unsafe extern "C" fn(Handle, *const u16, *mut Handle) -> i32;
    type EnumProfilesFn = unsafe extern "C" fn(Handle, u32, *mut Handle) -> i32;
    type GetNumProfilesFn = unsafe extern "C" fn(Handle, *mut u32) -> i32;
    type CreateApplicationFn = unsafe extern "C" fn(Handle, Handle, *mut NvApplicationV4) -> i32;
    type DeleteApplicationFn = unsafe extern "C" fn(Handle, Handle, *const u16) -> i32;
    type EnumApplicationsFn =
        unsafe extern "C" fn(Handle, Handle, u32, *mut u32, *mut NvApplicationV4) -> i32;
    type FindApplicationByNameFn =
        unsafe extern "C" fn(Handle, *const u16, *mut Handle, *mut NvApplicationV4) -> i32;
    type SetSettingFn = unsafe extern "C" fn(Handle, Handle, *mut NvSetting, u32, u32) -> i32;
    type GetSettingFn = unsafe extern "C" fn(Handle, Handle, u32, *mut NvSetting, *mut u32) -> i32;
    type EnumSettingsFn =
        unsafe extern "C" fn(Handle, Handle, u32, *mut u32, *mut NvSetting) -> i32;
    type EnumSettingIdsFn = unsafe extern "C" fn(*mut u32, *mut u32) -> i32;
    type EnumSettingValuesFn = unsafe extern "C" fn(u32, *mut u32, *mut NvSettingValues) -> i32;
    type GetSettingNameFn = unsafe extern "C" fn(u32, *mut u16) -> i32;
    type DeleteSettingFn = unsafe extern "C" fn(Handle, Handle, u32) -> i32;
    type RestoreAllFn = unsafe extern "C" fn(Handle) -> i32;
    type RestoreProfileFn = unsafe extern "C" fn(Handle, Handle) -> i32;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NvSettingValue {
        raw: [u8; VALUE_RAW_SIZE],
    }

    impl Default for NvSettingValue {
        fn default() -> Self {
            Self {
                raw: [0; VALUE_RAW_SIZE],
            }
        }
    }

    impl NvSettingValue {
        fn dword(self) -> u32 {
            u32::from_le_bytes(self.raw[..4].try_into().unwrap())
        }
        fn qword(self) -> u64 {
            u64::from_le_bytes(self.raw[..8].try_into().unwrap())
        }
        fn binary(self) -> Vec<u8> {
            let len = self.dword() as usize;
            let len = len.min(VALUE_RAW_SIZE.saturating_sub(4));
            self.raw[4..4 + len].to_vec()
        }
        fn ansi(self) -> String {
            let end = self
                .raw
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(self.raw.len());
            codepage::bytes_to_string(&self.raw[..end])
        }
        fn wide(self) -> String {
            let words = self
                .raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .take_while(|word| *word != 0)
                .collect::<Vec<_>>();
            String::from_utf16_lossy(&words)
        }
        fn from_value(ty: SettingType, value: &SettingValue) -> Result<Self> {
            let mut raw = [0u8; VALUE_RAW_SIZE];
            match (ty, value) {
                (SettingType::Dword, SettingValue::Dword(value)) => {
                    raw[..4].copy_from_slice(&value.to_le_bytes())
                }
                (SettingType::Qword, SettingValue::Qword(value)) => {
                    raw[..8].copy_from_slice(&value.to_le_bytes())
                }
                (SettingType::Binary, SettingValue::Binary(value)) => {
                    if value.len() > VALUE_RAW_SIZE - 4 {
                        return Err(NvApiError::InvalidValue(format!(
                            "binary value is {} bytes; maximum is {}",
                            value.len(),
                            VALUE_RAW_SIZE - 4
                        )));
                    }
                    raw[..4].copy_from_slice(&(value.len() as u32).to_le_bytes());
                    raw[4..4 + value.len()].copy_from_slice(value);
                }
                (SettingType::AnsiString, SettingValue::AnsiString(value)) => {
                    let bytes = codepage::string_to_bytes(value);
                    if bytes.len() >= raw.len() {
                        return Err(NvApiError::InvalidValue("ANSI string is too long".into()));
                    }
                    raw[..bytes.len()].copy_from_slice(&bytes);
                }
                (SettingType::WideString, SettingValue::WideString(value)) => {
                    write_utf16_bytes(&mut raw, value)?;
                }
                _ => {
                    return Err(NvApiError::InvalidValue(
                        "setting type/value mismatch".into(),
                    ));
                }
            }
            Ok(Self { raw })
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NvSetting {
        version: u32,
        setting_name: [u16; NVAPI_UNICODE_STRING_MAX],
        setting_id: u32,
        setting_type: i32,
        setting_location: i32,
        is_current_predefined: u32,
        is_predefined_valid: u32,
        predefined_value: NvSettingValue,
        current_value: NvSettingValue,
    }

    impl Default for NvSetting {
        fn default() -> Self {
            Self {
                version: nv_version::<Self>(1),
                setting_name: [0; NVAPI_UNICODE_STRING_MAX],
                setting_id: 0,
                setting_type: 0,
                setting_location: 0,
                is_current_predefined: 0,
                is_predefined_valid: 0,
                predefined_value: NvSettingValue::default(),
                current_value: NvSettingValue::default(),
            }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NvApplicationV4 {
        version: u32,
        is_predefined: u32,
        app_name: [u16; NVAPI_UNICODE_STRING_MAX],
        user_friendly_name: [u16; NVAPI_UNICODE_STRING_MAX],
        launcher: [u16; NVAPI_UNICODE_STRING_MAX],
        file_in_folder: [u16; NVAPI_UNICODE_STRING_MAX],
        bitvector1: u32,
        command_line: [u16; NVAPI_UNICODE_STRING_MAX],
    }

    impl Default for NvApplicationV4 {
        fn default() -> Self {
            Self {
                version: nv_version::<Self>(4),
                is_predefined: 0,
                app_name: [0; NVAPI_UNICODE_STRING_MAX],
                user_friendly_name: [0; NVAPI_UNICODE_STRING_MAX],
                launcher: [0; NVAPI_UNICODE_STRING_MAX],
                file_in_folder: [0; NVAPI_UNICODE_STRING_MAX],
                bitvector1: 0,
                command_line: [0; NVAPI_UNICODE_STRING_MAX],
            }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NvProfile {
        version: u32,
        profile_name: [u16; NVAPI_UNICODE_STRING_MAX],
        gpu_support: u32,
        is_predefined: u32,
        num_of_apps: u32,
        num_of_settings: u32,
    }

    impl Default for NvProfile {
        fn default() -> Self {
            Self {
                version: nv_version::<Self>(1),
                profile_name: [0; NVAPI_UNICODE_STRING_MAX],
                gpu_support: 0,
                is_predefined: 0,
                num_of_apps: 0,
                num_of_settings: 0,
            }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NvSettingValues {
        version: u32,
        num_setting_values: u32,
        setting_type: i32,
        default_value: NvSettingValue,
        setting_values: [NvSettingValue; NVAPI_SETTING_MAX_VALUES],
    }

    impl Default for NvSettingValues {
        fn default() -> Self {
            Self {
                version: nv_version::<Self>(1),
                num_setting_values: 0,
                setting_type: 0,
                default_value: NvSettingValue::default(),
                setting_values: [NvSettingValue::default(); NVAPI_SETTING_MAX_VALUES],
            }
        }
    }

    pub struct NvApi {
        _library: Library,
        unload: Option<UnloadFn>,
        driver_version_fn: DriverVersionFn,
        create_session: CreateSessionFn,
        destroy_session: DestroySessionFn,
        load_settings: SessionFn,
        save_settings: SessionFn,
        load_file_ex: FileFn,
        save_file_ex: FileFn,
        create_profile_fn: CreateProfileFn,
        delete_profile_fn: DeleteProfileFn,
        get_current_global_profile: GetCurrentGlobalProfileFn,
        get_profile_info: ProfileInfoFn,
        find_profile_by_name: FindProfileByNameFn,
        enum_profiles: EnumProfilesFn,
        get_num_profiles: GetNumProfilesFn,
        create_application: CreateApplicationFn,
        delete_application_fn: DeleteApplicationFn,
        enum_applications: EnumApplicationsFn,
        find_application_by_name: Option<FindApplicationByNameFn>,
        set_setting_fn: SetSettingFn,
        get_setting_fn: GetSettingFn,
        enum_settings: EnumSettingsFn,
        enum_setting_ids: EnumSettingIdsFn,
        _enum_setting_values: EnumSettingValuesFn,
        get_setting_name: GetSettingNameFn,
        delete_setting_fn: DeleteSettingFn,
        restore_all_fn: RestoreAllFn,
        restore_profile_fn: RestoreProfileFn,
        internal_settings: InternalSettingMap,
        /// Captured once at construction; the driver gates legacy-setting writes
        /// on the process token, so errors can explain the actual remedy.
        elevated: bool,
    }

    impl std::fmt::Debug for NvApi {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("NvApi").finish_non_exhaustive()
        }
    }

    impl NvApi {
        pub fn new() -> Result<Self> {
            unsafe {
                let library =
                    Library::new("nvapi64.dll").map_err(|e| NvApiError::Library(e.to_string()))?;
                let query: QueryInterface = *library
                    .get::<QueryInterface>(b"nvapi_QueryInterface\0")
                    .map_err(|e| NvApiError::Library(e.to_string()))?;
                let initialize: InitializeFn =
                    resolve_required(query, 0x0150_E828, "NvAPI_Initialize")?;
                check(initialize(), "Initialize")?;
                let mut api = Self {
                    unload: resolve_optional(query, 0xD22B_DD7E),
                    driver_version_fn: resolve_required(
                        query,
                        0x2926_AAAD,
                        "SYS_GetDriverAndBranchVersion",
                    )?,
                    create_session: resolve_required(query, 0x0694_D52E, "DRS_CreateSession")?,
                    destroy_session: resolve_required(query, 0xDAD9_CFF8, "DRS_DestroySession")?,
                    load_settings: resolve_required(query, 0x375D_BD6B, "DRS_LoadSettings")?,
                    save_settings: resolve_required(query, 0xFCBC_7E14, "DRS_SaveSettings")?,
                    load_file_ex: resolve_required(
                        query,
                        0xC63C_045B,
                        "DRS_LoadSettingsFromFileEx",
                    )?,
                    save_file_ex: resolve_required(query, 0x1267_818E, "DRS_SaveSettingsToFileEx")?,
                    create_profile_fn: resolve_required(query, 0xCC17_6068, "DRS_CreateProfile")?,
                    delete_profile_fn: resolve_required(query, 0x1709_3206, "DRS_DeleteProfile")?,
                    get_current_global_profile: resolve_required(
                        query,
                        0x617B_FF9F,
                        "DRS_GetCurrentGlobalProfile",
                    )?,
                    get_profile_info: resolve_required(query, 0x61CD_6FD6, "DRS_GetProfileInfo")?,
                    find_profile_by_name: resolve_required(
                        query,
                        0x7E4A_9A0B,
                        "DRS_FindProfileByName",
                    )?,
                    enum_profiles: resolve_required(query, 0xBC37_1EE0, "DRS_EnumProfiles")?,
                    get_num_profiles: resolve_required(query, 0x1DAE_4FBC, "DRS_GetNumProfiles")?,
                    create_application: resolve_required(
                        query,
                        0x4347_A9DE,
                        "DRS_CreateApplication",
                    )?,
                    delete_application_fn: resolve_required(
                        query,
                        0x2C69_4BC6,
                        "DRS_DeleteApplication",
                    )?,
                    enum_applications: resolve_required(
                        query,
                        0x7FA2_173A,
                        "DRS_EnumApplications",
                    )?,
                    find_application_by_name: resolve_optional(query, 0xEEE5_66B2),
                    set_setting_fn: resolve_required_fallback(
                        query,
                        0x8A2C_F5F5,
                        0x577D_D202,
                        "DRS_SetSetting",
                    )?,
                    get_setting_fn: resolve_required_fallback(
                        query,
                        0xEA99_498D,
                        0x73BF_8338,
                        "DRS_GetSetting",
                    )?,
                    enum_settings: resolve_required_fallback(
                        query,
                        0xCFD6_983E,
                        0xAE30_39DA,
                        "DRS_EnumSettings",
                    )?,
                    enum_setting_ids: resolve_required_fallback(
                        query,
                        0xE5DE_48E5,
                        0xF020_614A,
                        "DRS_EnumAvailableSettingIds",
                    )?,
                    _enum_setting_values: resolve_required(
                        query,
                        0x2EC3_9F90,
                        "DRS_EnumAvailableSettingValues",
                    )?,
                    get_setting_name: resolve_required_fallback(
                        query,
                        0x1EB1_3791,
                        0xD61C_BE6E,
                        "DRS_GetSettingNameFromId",
                    )?,
                    delete_setting_fn: resolve_required_fallback(
                        query,
                        0xD20D_29DF,
                        0xE4A2_6362,
                        "DRS_DeleteProfileSetting",
                    )?,
                    restore_all_fn: resolve_required(query, 0x5927_B094, "DRS_RestoreAllDefaults")?,
                    restore_profile_fn: resolve_required(
                        query,
                        0xFA5F_6134,
                        "DRS_RestoreProfileDefault",
                    )?,
                    internal_settings: InternalSettingMap::default(),
                    elevated: crate::elevation::is_elevated(),
                    _library: library,
                };
                api.internal_settings = api.build_internal_setting_map().unwrap_or_default();
                Ok(api)
            }
        }

        pub fn driver_version(&self) -> Result<(u32, String)> {
            let mut version = 0u32;
            let mut branch = [0i8; NVAPI_SHORT_STRING_MAX];
            let status = unsafe { (self.driver_version_fn)(&mut version, branch.as_mut_ptr()) };
            check(status, "SYS_GetDriverAndBranchVersion")?;
            let bytes = branch
                .iter()
                .take_while(|value| **value != 0)
                .map(|value| *value as u8)
                .collect::<Vec<_>>();
            Ok((version, String::from_utf8_lossy(&bytes).into_owned()))
        }

        pub fn profiles(&self) -> Result<Vec<ProfileSummary>> {
            self.all_profiles().map(|profiles| {
                // GetProfileNames parity: only user profiles or predefined profiles that
                // actually reference applications belong in the selection list.
                let mut visible: Vec<ProfileSummary> = profiles
                    .into_iter()
                    .filter(|profile| !profile.predefined || profile.application_count > 0)
                    .collect();
                visible.sort_by_key(|a| a.name.to_lowercase());
                visible
            })
        }

        pub fn all_profiles(&self) -> Result<Vec<ProfileSummary>> {
            self.with_session(true, |session| {
                let mut count = 0u32;
                check(
                    unsafe { (self.get_num_profiles)(session, &mut count) },
                    "DRS_GetNumProfiles",
                )?;
                let mut profiles = Vec::with_capacity(count.min(4096) as usize);
                for index in 0..count {
                    let mut handle = null_mut();
                    let status = unsafe { (self.enum_profiles)(session, index, &mut handle) };
                    if status == NVAPI_END_ENUMERATION {
                        break;
                    }
                    check(status, "DRS_EnumProfiles")?;
                    let raw = self.profile_info(session, handle)?;
                    profiles.push(profile_summary(&raw));
                }
                Ok(profiles)
            })
        }

        pub fn total_profile_count(&self) -> Result<usize> {
            self.with_session(true, |session| {
                let mut count = 0u32;
                check(
                    unsafe { (self.get_num_profiles)(session, &mut count) },
                    "DRS_GetNumProfiles",
                )?;
                Ok(count as usize)
            })
        }

        /// Driver-source metadata snapshot per id, mirroring the parts of
        /// `DriverSettingMetaService.GetDriverSettingMetaInternal` the UI needs:
        /// resolved name, reported type (only trustworthy when values exist), defaults
        /// and all enumerated predefined values.
        pub fn describe_settings(&self, ids: &[u32]) -> Vec<(u32, DriverMetaEntry)> {
            let mut output = Vec::with_capacity(ids.len());
            for &id in ids {
                // Upstream's 571.96 overflow workaround.
                if (id & 0xFFFF_F000) == 0x10C7_D000 {
                    continue;
                }
                if let Some(entry) = self.driver_meta_entry(id) {
                    output.push((id, entry));
                }
            }
            output
        }

        fn driver_meta_entry(&self, id: u32) -> Option<DriverMetaEntry> {
            unsafe {
                // `NVDRS_SETTING_VALUES` carries exactly NVAPI_SETTING_MAX_VALUES slots and
                // `pMaxNumValues` is the *capacity* the driver may fill, so it must never
                // exceed that: a larger value invites the driver to write past the struct.
                // Boxed because the struct is ~414 KB and this runs once per setting id.
                let mut values = Box::new(NvSettingValues::default());
                let mut value_count = NVAPI_SETTING_MAX_VALUES as u32;
                // DRS_EnumAvailableSettingValues / DRS_GetSettingNameFromId are session-less queries.
                let status = (self._enum_setting_values)(id, &mut value_count, &mut *values);
                if status != NVAPI_OK && status != NVAPI_END_ENUMERATION {
                    // e.g. NVAPI_SETTING_NOT_FOUND: unknown to the driver at all.
                    return None;
                }

                let mut name_buffer = [0u16; NVAPI_UNICODE_STRING_MAX];
                let name_status = (self.get_setting_name)(id, name_buffer.as_mut_ptr());
                if name_status != NVAPI_OK {
                    return None;
                }
                let mut setting_name = wide_to_string(&name_buffer);
                if setting_name.trim().is_empty() {
                    setting_name = format!("0x{id:08X}");
                }

                let reliable_type = status == NVAPI_OK && value_count > 0;
                let raw_type = if reliable_type {
                    values.setting_type
                } else {
                    -1
                };
                let default_value = (values.num_setting_values > 0)
                    .then(|| raw_to_driver_value(raw_type, &values.default_value));
                let mut list = Vec::with_capacity(
                    values
                        .num_setting_values
                        .min(NVAPI_SETTING_MAX_VALUES as u32) as usize,
                );
                if reliable_type {
                    for raw in values.setting_values.iter().take(
                        values
                            .num_setting_values
                            .min(NVAPI_SETTING_MAX_VALUES as u32) as usize,
                    ) {
                        list.push(raw_to_driver_value(raw_type, raw));
                    }
                }
                Some(DriverMetaEntry {
                    name: setting_name,
                    reported_type_raw: raw_type,
                    reliable_type,
                    default_value,
                    values: list,
                })
            }
        }

        pub fn profile(&self, name: &str, resolve_ids: &[u32]) -> Result<ProfileData> {
            self.with_session(true, |session| {
                let handle = self.profile_handle(session, name)?;
                let raw_info = self.profile_info(session, handle)?;
                let summary = profile_summary(&raw_info);
                let applications = self.enum_apps(session, handle, raw_info.num_of_apps)?;
                let settings = self.enum_profile_settings(
                    session,
                    handle,
                    raw_info.num_of_settings,
                    &summary.name,
                )?;
                let mut map: std::collections::HashMap<u32, SettingState> = settings
                    .into_iter()
                    .map(|state| (state.id, state))
                    .collect();
                // Upstream's GetSettingsForProfile reads *every* known setting id with
                // DRS_GetSetting, which resolves through profile -> global -> base, so
                // rows show the effective value instead of looking unset. A single
                // bad id must not fail the whole profile load: the driver can
                // reject a stale or driver-removed id, and that only means the row
                // stays unset (upstream skips the same way).
                for &id in resolve_ids {
                    if id == 0 || map.contains_key(&id) {
                        continue;
                    }
                    match self.get_setting(session, handle, id, &summary.name) {
                        Ok(Some(state)) => {
                            map.insert(id, state);
                        }
                        Ok(None) => {}
                        Err(crate::nvapi::NvApiError::Status { .. }) => {}
                        Err(error) => return Err(error),
                    }
                }
                Ok(ProfileData {
                    summary,
                    applications,
                    settings: map,
                })
            })
        }

        pub fn apply_edits(&self, profile: &str, edits: &ProfileEdits) -> Result<()> {
            if edits.is_empty() {
                return Ok(());
            }
            self.with_session(true, |session| {
                let handle = self.profile_handle(session, profile)?;
                for (id, edit) in &edits.settings {
                    match edit {
                        SettingEdit::Set {
                            setting_type,
                            value,
                        } => {
                            // Name the offending row: a failed write inside a
                            // multi-edit batch is otherwise unattributable.
                            self.set_setting_session(session, handle, *id, *setting_type, value)
                                .map_err(|error| NvApiError::SettingWrite {
                                    setting_id: *id,
                                    source: Box::new(error),
                                })?;
                        }
                        SettingEdit::Reset => {
                            let status = unsafe { (self.delete_setting_fn)(session, handle, *id) };
                            // Not-found means there is nothing to reset; -137 additionally
                            // covers settings the running driver no longer exposes.
                            if status != NVAPI_SETTING_NOT_FOUND
                                && status != NVAPI_SETTING_NOT_REGISTERED
                            {
                                check(status, "DRS_DeleteProfileSetting")?;
                            }
                        }
                    }
                }
                check(unsafe { (self.save_settings)(session) }, "DRS_SaveSettings")
            })
        }

        pub fn import_nip(&self, profiles: &NipProfiles, mode: NipImportMode) -> Result<()> {
            // Pre-validate every setting of every profile before touching the
            // driver: one unparsable value must not abort the import after
            // Replace-mode deletions already happened, and the error must name
            // the offending profile and setting.
            for profile in &profiles.profiles {
                for setting in &profile.settings.items {
                    if let Err(error) = nip_setting_value(setting) {
                        return Err(NvApiError::InvalidValue(format!(
                            "profile '{}', setting 0x{:08X} ({}): {error}",
                            profile.profile_name, setting.setting_id, setting.setting_name_info
                        )));
                    }
                }
            }
            self.with_session(true, |session| {
                for profile in &profiles.profiles {
                    self.import_nip_profile(session, profile, mode)?;
                }
                check(unsafe { (self.save_settings)(session) }, "DRS_SaveSettings")
            })
        }

        pub fn restore_profile(&self, profile: &str) -> Result<()> {
            self.with_session(true, |session| {
                let handle = self.profile_handle(session, profile)?;
                let info = self.profile_info(session, handle)?;
                if info.is_predefined != 0 {
                    // Predefined profiles go through DRS_RestoreProfileDefault:
                    // the driver reverts their current values to the predefined
                    // ones.
                    check(
                        unsafe { (self.restore_profile_fn)(session, handle) },
                        "DRS_RestoreProfileDefault",
                    )?;
                    check(unsafe { (self.save_settings)(session) }, "DRS_SaveSettings")
                } else {
                    // Upstream ResetProfile parity: user-created profiles are
                    // reset by deleting each CurrentProfile setting
                    // individually; saving is only needed when something was
                    // actually removed.
                    let settings =
                        self.enum_profile_settings(session, handle, info.num_of_settings, profile)?;
                    let mut removed = 0usize;
                    for setting in settings {
                        if setting.location != SettingLocation::CurrentProfile {
                            continue;
                        }
                        let status =
                            unsafe { (self.delete_setting_fn)(session, handle, setting.id) };
                        // Not-found means there is nothing to reset; -137
                        // additionally covers settings the running driver no
                        // longer exposes.
                        if status == NVAPI_SETTING_NOT_FOUND
                            || status == NVAPI_SETTING_NOT_REGISTERED
                        {
                            continue;
                        }
                        check(status, "DRS_DeleteProfileSetting")?;
                        removed += 1;
                    }
                    if removed > 0 {
                        check(unsafe { (self.save_settings)(session) }, "DRS_SaveSettings")?;
                    }
                    Ok(())
                }
            })
        }

        pub fn restore_all(&self) -> Result<()> {
            self.with_session(true, |session| {
                check(
                    unsafe { (self.restore_all_fn)(session) },
                    "DRS_RestoreAllDefaults",
                )?;
                check(unsafe { (self.save_settings)(session) }, "DRS_SaveSettings")
            })
        }

        pub fn create_profile(&self, name: &str) -> Result<()> {
            self.with_session(true, |session| {
                let mut profile = NvProfile::default();
                write_wide(&mut profile.profile_name, name)?;
                let mut handle = null_mut();
                check(
                    unsafe { (self.create_profile_fn)(session, &mut profile, &mut handle) },
                    "DRS_CreateProfile",
                )?;
                check(unsafe { (self.save_settings)(session) }, "DRS_SaveSettings")
            })
        }

        pub fn delete_profile(&self, name: &str) -> Result<()> {
            self.with_session(true, |session| {
                let handle = self.profile_handle(session, name)?;
                // Upstream parity: the current global profile is never
                // deletable, and every application must be removed first —
                // otherwise orphaned app entries keep blocking
                // DRS_CreateApplication with EXECUTABLE_ALREADY_IN_USE later.
                let mut global = null_mut();
                let global_status =
                    unsafe { (self.get_current_global_profile)(session, &mut global) };
                if global_status == NVAPI_OK && global == handle {
                    return Err(NvApiError::GlobalProfileUndeletable);
                }
                let info = self.profile_info(session, handle)?;
                for app in self.enum_apps(session, handle, info.num_of_apps)? {
                    let wide = to_wide_vec(&app.name)?;
                    check(
                        unsafe { (self.delete_application_fn)(session, handle, wide.as_ptr()) },
                        "DRS_DeleteApplication",
                    )?;
                }
                check(
                    unsafe { (self.delete_profile_fn)(session, handle) },
                    "DRS_DeleteProfile",
                )?;
                check(unsafe { (self.save_settings)(session) }, "DRS_SaveSettings")
            })
        }

        pub fn add_application(
            &self,
            profile: &str,
            name: &str,
            find_file: Option<&str>,
        ) -> Result<()> {
            self.with_session(true, |session| {
                let handle = self.profile_handle(session, profile)?;
                let mut status = self.create_application_raw(session, handle, name, find_file)?;
                if status == NVAPI_EXECUTABLE_ALREADY_IN_USE
                    && self.mitigate_already_in_use(session, handle, name, find_file)?
                {
                    status = NVAPI_OK;
                }
                if status != NVAPI_OK {
                    check(status, "DRS_CreateApplication")?;
                }
                check(unsafe { (self.save_settings)(session) }, "DRS_SaveSettings")
            })
        }

        fn create_application_raw(
            &self,
            session: Handle,
            profile: Handle,
            name: &str,
            find_file: Option<&str>,
        ) -> Result<i32> {
            let mut app = NvApplicationV4::default();
            write_wide(&mut app.app_name, name)?;
            if let Some(find_file) = find_file {
                write_wide(&mut app.file_in_folder, find_file)?;
            }
            Ok(unsafe { (self.create_application)(session, profile, &mut app) })
        }

        /// Port of `DrsSettingsServiceBase.MitigateNvapiAlreadyInUseBug`: the
        /// driver rejects a full-path name with NVAPI_EXECUTABLE_ALREADY_IN_USE
        /// when another profile already owns the bare executable name. The
        /// entry is moved into this profile and re-created in the other one
        /// best effort. Returns whether the workaround applied.
        fn mitigate_already_in_use(
            &self,
            session: Handle,
            handle: Handle,
            name: &str,
            find_file: Option<&str>,
        ) -> Result<bool> {
            let exe_only = exe_only_name(name);
            let Some(owner) = self.find_profile_owing_application(session, exe_only)? else {
                return Ok(false);
            };
            if owner == handle {
                return Ok(false);
            }
            let wide = to_wide_vec(exe_only)?;
            check(
                unsafe { (self.delete_application_fn)(session, owner, wide.as_ptr()) },
                "DRS_DeleteApplication",
            )?;
            check(
                self.create_application_raw(session, handle, name, find_file)?,
                "DRS_CreateApplication",
            )?;
            // Best-effort restore of the moved entry; its failure must not
            // fail the whole operation (upstream ignores it as well).
            let _ = self.create_application_raw(session, owner, exe_only, None);
            Ok(true)
        }

        /// Enumerates every profile and returns the handle of the one owning
        /// `exe_only` as an application, if any (upstream resolves this with
        /// DRS_FindApplicationByName).
        fn find_profile_owing_application(
            &self,
            session: Handle,
            exe_only: &str,
        ) -> Result<Option<Handle>> {
            let mut count = 0u32;
            check(
                unsafe { (self.get_num_profiles)(session, &mut count) },
                "DRS_GetNumProfiles",
            )?;
            for index in 0..count {
                let mut handle = null_mut();
                let status = unsafe { (self.enum_profiles)(session, index, &mut handle) };
                if status == NVAPI_END_ENUMERATION {
                    break;
                }
                check(status, "DRS_EnumProfiles")?;
                // One unreadable profile must not abort the ownership search.
                let Ok(info) = self.profile_info(session, handle) else {
                    continue;
                };
                let Ok(apps) = self.enum_apps(session, handle, info.num_of_apps) else {
                    continue;
                };
                if apps
                    .iter()
                    .any(|app| app.name.eq_ignore_ascii_case(exe_only))
                {
                    return Ok(Some(handle));
                }
            }
            Ok(None)
        }

        pub fn delete_application(&self, profile: &str, name: &str) -> Result<()> {
            self.with_session(true, |session| {
                let handle = self.profile_handle(session, profile)?;
                let wide = to_wide_vec(name)?;
                check(
                    unsafe { (self.delete_application_fn)(session, handle, wide.as_ptr()) },
                    "DRS_DeleteApplication",
                )?;
                check(unsafe { (self.save_settings)(session) }, "DRS_SaveSettings")
            })
        }

        pub fn save_text(&self, path: &Path) -> Result<()> {
            let path = path.to_string_lossy();
            let wide = to_wide_vec(&path)?;
            self.with_session(true, |session| {
                check(
                    unsafe { (self.save_file_ex)(session, wide.as_ptr()) },
                    "DRS_SaveSettingsToFileEx",
                )
            })
        }

        pub fn load_text(&self, path: &Path) -> Result<()> {
            let path = path.to_string_lossy();
            let wide = to_wide_vec(&path)?;
            self.with_session(false, |session| {
                check(
                    unsafe { (self.load_file_ex)(session, wide.as_ptr()) },
                    "DRS_LoadSettingsFromFileEx",
                )?;
                check(unsafe { (self.save_settings)(session) }, "DRS_SaveSettings")
            })
        }

        pub fn available_setting_ids(&self) -> Result<Vec<u32>> {
            let mut values = vec![0u32; 16_384];
            let mut count = values.len() as u32;
            check(
                unsafe { (self.enum_setting_ids)(values.as_mut_ptr(), &mut count) },
                "DRS_EnumAvailableSettingIds",
            )?;
            values.truncate(count as usize);
            Ok(values)
        }

        pub fn setting_name(&self, id: u32) -> Result<String> {
            let mut name = [0u16; NVAPI_UNICODE_STRING_MAX];
            check(
                unsafe { (self.get_setting_name)(id, name.as_mut_ptr()) },
                "DRS_GetSettingNameFromId",
            )?;
            Ok(wide_to_string(&name))
        }

        fn with_session<T>(
            &self,
            load: bool,
            operation: impl FnOnce(Handle) -> Result<T>,
        ) -> Result<T> {
            let mut session = null_mut();
            check(
                unsafe { (self.create_session)(&mut session) },
                "DRS_CreateSession",
            )?;
            let result = (|| {
                if load {
                    check(unsafe { (self.load_settings)(session) }, "DRS_LoadSettings")?;
                }
                operation(session)
            })();
            let destroy = check(
                unsafe { (self.destroy_session)(session) },
                "DRS_DestroySession",
            );
            match (result, destroy) {
                (Ok(value), Ok(())) => Ok(value),
                (Err(error), _) => Err(error),
                (Ok(_), Err(error)) => Err(error),
            }
        }

        fn profile_handle(&self, session: Handle, name: &str) -> Result<Handle> {
            // A user-created profile may be named exactly like the reserved
            // global one: the exact-name lookup wins, and the current global
            // profile is only the fallback for the reserved name when the
            // driver has no profile with it.
            let wide = to_wide_vec(name)?;
            let mut handle = null_mut();
            let status =
                unsafe { (self.find_profile_by_name)(session, wide.as_ptr(), &mut handle) };
            if status == NVAPI_OK {
                return Ok(handle);
            }
            if status != NVAPI_PROFILE_NOT_FOUND {
                check(status, "DRS_FindProfileByName")?;
            }
            if name.eq_ignore_ascii_case("Global Driver Profile") {
                let mut global = null_mut();
                let global_status =
                    unsafe { (self.get_current_global_profile)(session, &mut global) };
                if global_status == NVAPI_OK {
                    return Ok(global);
                }
            }
            Err(NvApiError::ProfileNotFound(name.to_owned()))
        }

        fn profile_info(&self, session: Handle, handle: Handle) -> Result<NvProfile> {
            let mut info = NvProfile::default();
            check(
                unsafe { (self.get_profile_info)(session, handle, &mut info) },
                "DRS_GetProfileInfo",
            )?;
            Ok(info)
        }

        fn set_setting_session(
            &self,
            session: Handle,
            profile: Handle,
            id: u32,
            ty: SettingType,
            value: &SettingValue,
        ) -> Result<()> {
            let mut setting = NvSetting {
                current_value: NvSettingValue::from_value(ty, value)?,
                setting_id: id,
                setting_type: type_to_raw(ty),
                ..NvSetting::default()
            };
            let status = unsafe { (self.set_setting_fn)(session, profile, &mut setting, 0, 0) };
            if status == NVAPI_OK {
                return Ok(());
            }
            if status == NVAPI_SETTING_NOT_FOUND || status == NVAPI_SETTING_NOT_REGISTERED {
                // The driver does not accept this setting id. When unelevated that
                // is usually the process-token gate on legacy settings (verified:
                // the very same writes succeed once elevated); elevated it means
                // the driver no longer exposes the id at all.
                if self.elevated {
                    return Err(NvApiError::SettingUnsupported {
                        setting_id: id,
                        status,
                    });
                }
                return Err(NvApiError::SettingNeedsElevation {
                    setting_id: id,
                    status,
                });
            }
            check(status, "DRS_SetSetting")
        }

        fn find_profile_optional(&self, session: Handle, name: &str) -> Result<Option<Handle>> {
            let wide = to_wide_vec(name)?;
            let mut handle = null_mut();
            let status =
                unsafe { (self.find_profile_by_name)(session, wide.as_ptr(), &mut handle) };
            if status == NVAPI_PROFILE_NOT_FOUND {
                return Ok(None);
            }
            check(status, "DRS_FindProfileByName")?;
            Ok(Some(handle))
        }

        fn import_nip_profile(
            &self,
            session: Handle,
            profile: &NipProfile,
            mode: NipImportMode,
        ) -> Result<()> {
            let handle = match self.find_profile_optional(session, &profile.profile_name)? {
                Some(handle) => handle,
                None => {
                    let mut raw = NvProfile::default();
                    write_wide(&mut raw.profile_name, &profile.profile_name)?;
                    let mut handle = null_mut();
                    check(
                        unsafe { (self.create_profile_fn)(session, &mut raw, &mut handle) },
                        "DRS_CreateProfile",
                    )?;
                    handle
                }
            };

            let info = self.profile_info(session, handle)?;
            let existing_apps = self.enum_apps(session, handle, info.num_of_apps)?;
            if mode == NipImportMode::Replace {
                for app in &existing_apps {
                    if !profile
                        .executables
                        .items
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(&app.name))
                    {
                        let wide = to_wide_vec(&app.name)?;
                        check(
                            unsafe { (self.delete_application_fn)(session, handle, wide.as_ptr()) },
                            "DRS_DeleteApplication",
                        )?;
                    }
                }
            }
            for app_name in &profile.executables.items {
                if existing_apps
                    .iter()
                    .any(|app| app.name.eq_ignore_ascii_case(app_name))
                {
                    continue;
                }
                let mut app = NvApplicationV4::default();
                write_wide(&mut app.app_name, app_name)?;
                if let Some(find_file) = find_file_for(profile, app_name) {
                    write_wide(&mut app.file_in_folder, find_file)?;
                }
                check(
                    unsafe { (self.create_application)(session, handle, &mut app) },
                    "DRS_CreateApplication",
                )?;
            }

            let current = self.enum_profile_settings(
                session,
                handle,
                info.num_of_settings,
                &profile.profile_name,
            )?;
            if mode == NipImportMode::Replace {
                for setting in current {
                    if setting.location == SettingLocation::CurrentProfile
                        && !setting.current_is_predefined
                        && !profile
                            .settings
                            .items
                            .iter()
                            .any(|item| item.setting_id == setting.id)
                    {
                        let status =
                            unsafe { (self.delete_setting_fn)(session, handle, setting.id) };
                        if status != NVAPI_SETTING_NOT_FOUND
                            && status != NVAPI_SETTING_NOT_REGISTERED
                        {
                            check(status, "DRS_DeleteProfileSetting")?;
                        }
                    }
                }
            }
            for setting in &profile.settings.items {
                let ty: SettingType = setting.value_type.into();
                let value = nip_setting_value(setting).map_err(NvApiError::InvalidValue)?;
                let result =
                    self.set_setting_session(session, handle, setting.setting_id, ty, &value);
                if let Err(
                    NvApiError::SettingUnsupported { .. }
                    | NvApiError::SettingNeedsElevation { .. },
                ) = result
                {
                    // Skip settings the running driver does not accept right now
                    // (removed from the driver, or the process runs unelevated).
                    continue;
                }
                result?;
            }
            Ok(())
        }

        fn enum_apps(
            &self,
            session: Handle,
            profile: Handle,
            expected: u32,
        ) -> Result<Vec<Application>> {
            // Driver-reported counts are clamped: a corrupt count (e.g. 0xFFFFFFFF)
            // must not abort the process on the reservation; the loops grow in batches.
            let mut output = Vec::with_capacity(expected.min(4096) as usize);
            let mut start = 0u32;
            loop {
                let mut raw = vec![NvApplicationV4::default(); 32];
                let mut count = raw.len() as u32;
                let status = unsafe {
                    (self.enum_applications)(session, profile, start, &mut count, raw.as_mut_ptr())
                };
                if status == NVAPI_END_ENUMERATION {
                    break;
                }
                check(status, "DRS_EnumApplications")?;
                if count == 0 {
                    break;
                }
                for app in raw.into_iter().take(count as usize) {
                    output.push(Application {
                        name: wide_to_string(&app.app_name),
                        friendly_name: wide_to_string(&app.user_friendly_name),
                        launcher: wide_to_string(&app.launcher),
                        file_in_folder: wide_to_string(&app.file_in_folder),
                        command_line: wide_to_string(&app.command_line),
                        predefined: app.is_predefined != 0,
                        metro: app.bitvector1 & 1 != 0,
                        command_line_app: app.bitvector1 & 2 != 0,
                    });
                }
                start = start.saturating_add(count);
                if count < 32 {
                    break;
                }
            }
            Ok(output)
        }

        fn enum_profile_settings(
            &self,
            session: Handle,
            profile: Handle,
            expected: u32,
            profile_name: &str,
        ) -> Result<Vec<SettingState>> {
            let mut output = Vec::with_capacity(expected.min(4096) as usize + 64);
            let mut start = 0u32;
            loop {
                let mut raw = vec![NvSetting::default(); 32];
                let mut count = raw.len() as u32;
                let status = unsafe {
                    (self.enum_settings)(session, profile, start, &mut count, raw.as_mut_ptr())
                };
                if status == NVAPI_END_ENUMERATION {
                    break;
                }
                check(status, "DRS_EnumSettings")?;
                if count == 0 {
                    break;
                }
                for setting in raw.into_iter().take(count as usize) {
                    output.push(setting_to_model(
                        setting,
                        profile_name,
                        &self.internal_settings,
                    )?);
                }
                start = start.saturating_add(count);
                if count < 32 {
                    break;
                }
            }
            Ok(output)
        }

        /// Port of DrsScannerService.ScanProfileSettingsAsync.
        pub fn scan_profiles(
            &self,
            just_modified: bool,
            progress: &mut dyn FnMut(u32),
        ) -> Result<ScanOutput> {
            const COMMON_SETTING_IDS: [u32; 18] = [
                0x1095_DEF8,
                0x1033_DCD2,
                0x1033_CEC1,
                0x1093_0F46,
                0x00A0_6946,
                0x10EC_DB82,
                0x20EB_D7B8,
                0x0095_DEF9,
                0x00D5_5F7D,
                0x1033_DCD3,
                0x1033_CEC2,
                0x2072_F036,
                0x0066_4339,
                0x002C_7F45,
                0x2097_46C1,
                0x0076_E164,
                0x20FF_7493,
                0x204C_FF7B,
            ];

            let mut output = ScanOutput::default();
            let mut cached_index: HashMap<u32, usize> = HashMap::new();

            // Pushes one observed predefined value into the cache (AddScannedSettingToCache).
            fn add_scanned(
                output: &mut ScanOutput,
                cached_index: &mut HashMap<u32, usize>,
                profile_name: &str,
                state: &SettingState,
            ) {
                let allow_add_value = (state.id & 0x7000_0000) != 0x7000_0000;
                let entry_pos = match cached_index.entry(state.id) {
                    std::collections::hash_map::Entry::Occupied(occupied) => *occupied.get(),
                    std::collections::hash_map::Entry::Vacant(vacant) => {
                        let position = output.cached.len();
                        output.cached.push(ScannedSettingCache {
                            id: state.id,
                            setting_type: state.setting_type,
                            profile_count: 0,
                            values: Vec::new(),
                        });
                        vacant.insert(position);
                        position
                    }
                };

                if !state.predefined_valid {
                    return;
                }

                let entry = &mut output.cached[entry_pos];
                let append =
                    |entry: &mut ScannedSettingCache, value: ScannedValue, profile_name: &str| {
                        if let Some(existing) =
                            entry.values.iter_mut().find(|cached| cached.value == value)
                        {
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
                        entry.profile_count += 1;
                    };

                if !allow_add_value {
                    entry.profile_count += 1;
                    return;
                }
                match &state.predefined_value {
                    SettingValue::Dword(value) => {
                        append(entry, ScannedValue::Dword(*value), profile_name)
                    }
                    SettingValue::Qword(value) => {
                        append(entry, ScannedValue::Qword(*value), profile_name)
                    }
                    SettingValue::WideString(value) => {
                        append(entry, ScannedValue::String(value.clone()), profile_name)
                    }
                    SettingValue::Binary(bytes) => {
                        append(entry, ScannedValue::Binary(bytes.clone()), profile_name)
                    }
                    // Upstream's Add*Value handling never feeds ANSI strings
                    // into the scan cache.
                    SettingValue::AnsiString(_) => {}
                }
            }

            self.with_session(true, |session| {
                let handles = self.enum_profile_handles(session)?;
                let total = handles.len().max(1);
                let mut known_predefines = COMMON_SETTING_IDS.to_vec();
                let mut modified_set: Vec<String> = Vec::new();
                let mut user_profiles: Vec<String> = Vec::new();

                for (position, handle) in handles.into_iter().enumerate() {
                    progress((position as u64 * 100 / total as u64) as u32);
                    // One corrupt/nameless profile must not abort the whole scan:
                    // skip it and continue with the rest, like upstream's
                    // per-profile try/catch in ScanProfileSettingsAsync.
                    let raw = match self.profile_info(session, handle) {
                        Ok(raw) => raw,
                        Err(crate::nvapi::NvApiError::Status { .. }) => continue,
                        Err(error) => return Err(error),
                    };
                    let profile_name = wide_to_string(&raw.profile_name);

                    let mut checked_settings = 0usize;
                    let mut already_checked: Vec<u32> = Vec::new();
                    let mut found_modified = false;

                    if raw.is_predefined == 0 {
                        modified_set.push(profile_name.clone());
                        user_profiles.push(profile_name.clone());
                        found_modified = true;
                        if just_modified {
                            continue;
                        }
                    }

                    // Per-id errors are per-setting skips. A removed/stale common id
                    // erroring out must not abort the scan or hide later results.
                    let get_optional = |api: &Self, id: u32| -> Result<Option<SettingState>> {
                        match api.get_setting(session, handle, id, &profile_name) {
                            Ok(state) => Ok(state),
                            Err(crate::nvapi::NvApiError::Status { .. }) => Ok(None),
                            Err(error) => Err(error),
                        }
                    };

                    for &common_id in &known_predefines {
                        // CheckCommonSetting parity: in the full scan every present
                        // common setting counts AND feeds the scan cache (upstream
                        // passes addToScanResult = !justModified), and marks it as
                        // already checked so the enum loop skips it. In the
                        // just-modified scan nothing is added to the cache; only
                        // non-predefined values mark the profile as modified.
                        if checked_settings >= raw.num_of_settings as usize {
                            break;
                        }
                        let Some(state) = get_optional(self, common_id)? else {
                            continue;
                        };
                        if state.location != SettingLocation::CurrentProfile {
                            continue;
                        }
                        if just_modified {
                            if state.current_is_predefined {
                                checked_settings += 1;
                            } else {
                                if !found_modified {
                                    found_modified = true;
                                    modified_set.push(profile_name.clone());
                                }
                                break;
                            }
                        } else {
                            checked_settings += 1;
                            add_scanned(&mut output, &mut cached_index, &profile_name, &state);
                            already_checked.push(common_id);
                            if !state.current_is_predefined && !found_modified {
                                found_modified = true;
                                modified_set.push(profile_name.clone());
                            }
                        }
                    }
                    if (found_modified && just_modified)
                        || checked_settings >= raw.num_of_settings as usize
                    {
                        continue;
                    }

                    let settings = match self.enum_profile_settings(
                        session,
                        handle,
                        raw.num_of_settings,
                        &profile_name,
                    ) {
                        Ok(settings) => settings,
                        Err(crate::nvapi::NvApiError::Status { .. }) => Vec::new(),
                        Err(error) => return Err(error),
                    };
                    for setting in settings {
                        if !known_predefines.contains(&setting.id) {
                            known_predefines.push(setting.id);
                        }
                        if !just_modified && !already_checked.contains(&setting.id) {
                            add_scanned(&mut output, &mut cached_index, &profile_name, &setting);
                        }
                        if !setting.current_is_predefined && !found_modified {
                            found_modified = true;
                            modified_set.push(profile_name.clone());
                        }
                    }
                }

                progress(100);
                modified_set.sort_by_key(|name| name.to_lowercase());
                user_profiles.sort_by_key(|name| name.to_lowercase());
                output.modified_profiles = modified_set;
                output.user_profiles = user_profiles;
                Ok(output)
            })
        }

        fn enum_profile_handles(&self, session: Handle) -> Result<Vec<Handle>> {
            let mut count = 0u32;
            check(
                unsafe { (self.get_num_profiles)(session, &mut count) },
                "DRS_GetNumProfiles",
            )?;
            let mut handles = Vec::with_capacity(count.min(4096) as usize);
            for index in 0..count {
                let mut handle = null_mut();
                let status = unsafe { (self.enum_profiles)(session, index, &mut handle) };
                if status == NVAPI_END_ENUMERATION {
                    break;
                }
                check(status, "DRS_EnumProfiles")?;
                handles.push(handle);
            }
            Ok(handles)
        }

        /// The profile that the driver applies to each executable of each game, if
        /// any. Asks with full paths, because many entries only apply together with
        /// a file or folder next to the executable.
        pub fn find_profiles_by_path(
            &self,
            games: &[Vec<PathBuf>],
        ) -> Result<Vec<Vec<Option<String>>>> {
            let find = self
                .find_application_by_name
                .ok_or(NvApiError::MissingFunction("DRS_FindApplicationByName"))?;
            self.with_session(true, |session| {
                let mut application = Box::new(NvApplicationV4::default());
                let mut failure = None;
                let mut output = Vec::with_capacity(games.len());
                for executables in games {
                    let mut names = Vec::with_capacity(executables.len());
                    for executable in executables {
                        // Paths longer than the driver's strings have no profile.
                        let Ok(wide) = to_wide_vec(&executable.to_string_lossy()) else {
                            names.push(None);
                            continue;
                        };
                        *application = NvApplicationV4::default();
                        let mut handle = null_mut();
                        let status =
                            unsafe { find(session, wide.as_ptr(), &mut handle, &mut *application) };
                        if let Err(error) = check(status, "DRS_FindApplicationByName") {
                            if status != NVAPI_EXECUTABLE_NOT_FOUND {
                                failure.get_or_insert(error);
                            }
                            names.push(None);
                            continue;
                        }
                        names.push(Some(wide_to_string(
                            &self.profile_info(session, handle)?.profile_name,
                        )));
                    }
                    output.push(names);
                }
                // Single failures only cost that executable; if nothing worked,
                // the reason matters.
                match failure {
                    Some(error) if output.iter().flatten().all(Option::is_none) => Err(error),
                    _ => Ok(output),
                }
            })
        }

        /// Port of DrsScannerService.FindProfilesUsingApplication via the DRS dump text.
        #[allow(dead_code)]
        pub fn find_profiles_using_application(&self, application: &str) -> Vec<String> {
            let lower_application = application.to_lowercase();
            let Some(content) = self.dump_settings_text() else {
                return Vec::new();
            };

            let mut matching = Vec::new();
            for block in split_profile_blocks(&content) {
                let mut hit_in_block = false;
                let mut has_executable_scope = false;
                for line in block.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("Executable") {
                        has_executable_scope = true;
                        let name = trimmed.split('"').nth(1).unwrap_or_default().to_lowercase();
                        if name == lower_application {
                            hit_in_block = true;
                        }
                    }
                }
                if !(has_executable_scope && hit_in_block) {
                    continue;
                }
                if let Some(profile_name) = block
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("Profile "))
                    .map(|rest| rest.trim().trim_matches('"').to_owned())
                    .filter(|name| !name.is_empty())
                    && !matching.contains(&profile_name)
                {
                    matching.push(profile_name);
                }
            }
            matching
        }

        /// Saves the current driver settings into NVIDIA text format and returns its content.
        #[allow(dead_code)]
        pub fn dump_settings_text(&self) -> Option<String> {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let path = std::env::temp_dir()
                .join(format!("npi-rs-dump-{}-{stamp}.txt", std::process::id()));
            let saved = self.with_session(true, |session| {
                let wide = to_wide_vec(path.to_string_lossy().as_ref())?;
                check(
                    unsafe { (self.save_file_ex)(session, wide.as_ptr()) },
                    "DRS_SaveSettingsToFileEx",
                )
            });
            if saved.is_err() {
                let _ = std::fs::remove_file(&path);
                return None;
            }
            let content = std::fs::read(&path).ok().map(|raw| decode_text(&raw));
            let _ = std::fs::remove_file(&path);
            content
        }

        fn build_internal_setting_map(&self) -> Result<InternalSettingMap> {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "npi-rs-internal-{}-{stamp}.txt",
                std::process::id()
            ));
            let result = (|| {
                self.save_text(&path)?;
                let raw = std::fs::read(&path).map_err(|e| NvApiError::Io(e.to_string()))?;
                let text = decode_text(&raw);
                Ok(InternalSettingMap::parse_dump(&text))
            })();
            let _ = std::fs::remove_file(&path);
            result
        }

        fn get_setting(
            &self,
            session: Handle,
            profile: Handle,
            id: u32,
            profile_name: &str,
        ) -> Result<Option<SettingState>> {
            let mut raw = NvSetting::default();
            let mut reserved = 0u32;
            let status =
                unsafe { (self.get_setting_fn)(session, profile, id, &mut raw, &mut reserved) };
            if status == NVAPI_SETTING_NOT_FOUND {
                return Ok(None);
            }
            check(status, "DRS_GetSetting")?;
            Ok(Some(setting_to_model(
                raw,
                profile_name,
                &self.internal_settings,
            )?))
        }
    }

    impl Drop for NvApi {
        fn drop(&mut self) {
            if let Some(unload) = self.unload {
                unsafe {
                    let _ = unload();
                }
            }
        }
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

    /// The bare executable file name of a full path (upstream
    /// `Path.GetFileName`), used by the already-in-use mitigation.
    fn exe_only_name(name: &str) -> &str {
        name.rsplit(['\\', '/']).next().unwrap_or(name)
    }

    fn setting_to_model(
        raw: NvSetting,
        profile_name: &str,
        internal: &InternalSettingMap,
    ) -> Result<SettingState> {
        let ty = type_from_raw(raw.setting_type)?;
        let mut predefined_value = value_from_raw(ty, raw.predefined_value);
        let mut current_value = value_from_raw(ty, raw.current_value);
        if raw.is_predefined_valid != 0 && internal.contains(profile_name, raw.setting_id) {
            match ty {
                SettingType::Dword => {
                    predefined_value = SettingValue::Dword(decrypt_dword(
                        raw.predefined_value.dword(),
                        raw.setting_id,
                    ));
                    if raw.is_current_predefined != 0 {
                        current_value = SettingValue::Dword(decrypt_dword(
                            raw.current_value.dword(),
                            raw.setting_id,
                        ));
                    }
                }
                SettingType::WideString => {
                    predefined_value = SettingValue::WideString(decrypt_wide_raw(
                        &raw.predefined_value.raw,
                        raw.setting_id,
                    ));
                    if raw.is_current_predefined != 0 {
                        current_value = SettingValue::WideString(decrypt_wide_raw(
                            &raw.current_value.raw,
                            raw.setting_id,
                        ));
                    }
                }
                _ => {}
            }
        }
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
            current_is_predefined: raw.is_current_predefined != 0,
            predefined_valid: raw.is_predefined_valid != 0,
            predefined_value,
            current_value,
        })
    }

    fn value_from_raw(ty: SettingType, value: NvSettingValue) -> SettingValue {
        match ty {
            SettingType::Dword => SettingValue::Dword(value.dword()),
            SettingType::Binary => SettingValue::Binary(value.binary()),
            SettingType::AnsiString => SettingValue::AnsiString(value.ansi()),
            SettingType::WideString => SettingValue::WideString(value.wide()),
            SettingType::Qword => SettingValue::Qword(value.qword()),
        }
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

    fn nv_version<T>(version: u32) -> u32 {
        size_of::<T>() as u32 | (version << 16)
    }

    fn check(status: i32, operation: &'static str) -> Result<()> {
        if status == NVAPI_OK {
            Ok(())
        } else {
            Err(NvApiError::Status { operation, status })
        }
    }

    unsafe fn resolve_required<T: Copy>(
        query: QueryInterface,
        id: u32,
        name: &'static str,
    ) -> Result<T> {
        let raw = unsafe { query(id) };
        if raw.is_null() {
            return Err(NvApiError::MissingFunction(name));
        }
        Ok(unsafe { transmute_copy_ptr(raw) })
    }

    unsafe fn resolve_required_fallback<T: Copy>(
        query: QueryInterface,
        id: u32,
        fallback: u32,
        name: &'static str,
    ) -> Result<T> {
        let mut raw = unsafe { query(id) };
        if raw.is_null() {
            raw = unsafe { query(fallback) };
        }
        if raw.is_null() {
            return Err(NvApiError::MissingFunction(name));
        }
        Ok(unsafe { transmute_copy_ptr(raw) })
    }

    unsafe fn resolve_optional<T: Copy>(query: QueryInterface, id: u32) -> Option<T> {
        let raw = unsafe { query(id) };
        if raw.is_null() {
            None
        } else {
            Some(unsafe { transmute_copy_ptr(raw) })
        }
    }

    unsafe fn transmute_copy_ptr<T: Copy>(raw: *mut c_void) -> T {
        // All NVAPI QueryInterface results used here are function pointers, which are pointer-sized on Windows.
        debug_assert_eq!(size_of::<T>(), size_of::<*mut c_void>());
        unsafe { std::mem::transmute_copy(&raw) }
    }

    /// System-ANSI-codepage marshalling for `NVANSI_STRING` values (upstream
    /// converts through the active codepage, not UTF-8). Resolved at runtime
    /// from kernel32 like every other dynamic import in this file. Only built
    /// for Windows targets — the whole `imp` module is cfg(windows) — and it
    /// falls back to UTF-8 handling if the exports cannot be resolved.
    mod codepage {
        use std::sync::OnceLock;

        use libloading::Library;

        const CP_ACP: u32 = 0;
        type MultiByteToWideCharFn =
            unsafe extern "system" fn(u32, u32, *const u8, i32, *mut u16, i32) -> i32;
        type WideCharToMultiByteFn = unsafe extern "system" fn(
            u32,
            u32,
            u32,
            *const u16,
            i32,
            *mut u8,
            i32,
            *const u8,
            *mut i32,
        ) -> i32;

        fn functions() -> Option<(MultiByteToWideCharFn, WideCharToMultiByteFn)> {
            static FUNCTIONS: OnceLock<Option<(MultiByteToWideCharFn, WideCharToMultiByteFn)>> =
                OnceLock::new();
            *FUNCTIONS.get_or_init(|| {
                // SAFETY: Library::new merely loads the (always present) system
                // library; the export lookups touch only static kernel32 data.
                let library = unsafe { Library::new("kernel32.dll") }.ok()?;
                let pointers = unsafe {
                    let multi_byte_to_wide: libloading::Symbol<MultiByteToWideCharFn> =
                        library.get(b"MultiByteToWideChar\0").ok()?;
                    let wide_to_multi_byte: libloading::Symbol<WideCharToMultiByteFn> =
                        library.get(b"WideCharToMultiByte\0").ok()?;
                    (*multi_byte_to_wide, *wide_to_multi_byte)
                };
                // kernel32 stays loaded for the whole process lifetime, so the
                // resolved pointers outlive this deliberately leaked handle.
                std::mem::forget(library);
                Some(pointers)
            })
        }

        /// Decodes driver ANSI bytes through the system codepage.
        pub fn bytes_to_string(bytes: &[u8]) -> String {
            if bytes.is_empty() {
                return String::new();
            }
            let Some((multi_byte_to_wide, _)) = functions() else {
                return String::from_utf8_lossy(bytes).into_owned();
            };
            // SAFETY: the input points at `bytes.len()` readable bytes and the
            // output buffer is sized by the first (length-query) call.
            unsafe {
                let length = multi_byte_to_wide(
                    CP_ACP,
                    0,
                    bytes.as_ptr(),
                    bytes.len() as i32,
                    std::ptr::null_mut(),
                    0,
                );
                if length <= 0 {
                    return String::from_utf8_lossy(bytes).into_owned();
                }
                let mut buffer = vec![0u16; length as usize];
                let written = multi_byte_to_wide(
                    CP_ACP,
                    0,
                    bytes.as_ptr(),
                    bytes.len() as i32,
                    buffer.as_mut_ptr(),
                    length,
                );
                if written <= 0 {
                    return String::from_utf8_lossy(bytes).into_owned();
                }
                buffer.truncate(written as usize);
                String::from_utf16_lossy(&buffer)
            }
        }

        /// Encodes a value into driver ANSI bytes through the system codepage.
        pub fn string_to_bytes(value: &str) -> Vec<u8> {
            let words: Vec<u16> = value.encode_utf16().collect();
            if words.is_empty() {
                return Vec::new();
            }
            let Some((_, wide_to_multi_byte)) = functions() else {
                return value.as_bytes().to_vec();
            };
            // SAFETY: the input points at `words.len()` readable UTF-16 code
            // units and the output buffer is sized by the first (length-query) call.
            unsafe {
                let length = wide_to_multi_byte(
                    CP_ACP,
                    0,
                    0,
                    words.as_ptr(),
                    words.len() as i32,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                );
                if length <= 0 {
                    return value.as_bytes().to_vec();
                }
                let mut buffer = vec![0u8; length as usize];
                let written = wide_to_multi_byte(
                    CP_ACP,
                    0,
                    0,
                    words.as_ptr(),
                    words.len() as i32,
                    buffer.as_mut_ptr(),
                    length,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                );
                if written <= 0 {
                    return value.as_bytes().to_vec();
                }
                buffer.truncate(written as usize);
                buffer
            }
        }
    }

    fn wide_to_string(value: &[u16]) -> String {
        let end = value
            .iter()
            .position(|word| *word == 0)
            .unwrap_or(value.len());
        String::from_utf16_lossy(&value[..end])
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

    fn to_wide_vec(value: &str) -> Result<Vec<u16>> {
        let encoded = value.encode_utf16().collect::<Vec<_>>();
        if encoded.len() >= NVAPI_UNICODE_STRING_MAX {
            return Err(NvApiError::InvalidValue(format!(
                "string exceeds {} UTF-16 code units",
                NVAPI_UNICODE_STRING_MAX - 1
            )));
        }
        let mut output = encoded;
        output.push(0);
        Ok(output)
    }

    fn write_wide(target: &mut [u16; NVAPI_UNICODE_STRING_MAX], value: &str) -> Result<()> {
        let encoded = value.encode_utf16().collect::<Vec<_>>();
        if encoded.len() >= target.len() {
            return Err(NvApiError::InvalidValue(format!(
                "string exceeds {} UTF-16 code units",
                target.len() - 1
            )));
        }
        target.fill(0);
        target[..encoded.len()].copy_from_slice(&encoded);
        Ok(())
    }

    fn write_utf16_bytes(target: &mut [u8; VALUE_RAW_SIZE], value: &str) -> Result<()> {
        let words = value.encode_utf16().collect::<Vec<_>>();
        if words.len() * 2 >= target.len() {
            return Err(NvApiError::InvalidValue("wide string is too long".into()));
        }
        for (index, word) in words.into_iter().enumerate() {
            let bytes = word.to_le_bytes();
            target[index * 2] = bytes[0];
            target[index * 2 + 1] = bytes[1];
        }
        Ok(())
    }

    fn decode_text(raw: &[u8]) -> String {
        if raw.starts_with(&[0xFF, 0xFE]) {
            let words = raw[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>();
            String::from_utf16_lossy(&words)
        } else if raw.starts_with(&[0xFE, 0xFF]) {
            let words = raw[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| u16::from_be_bytes([p[0], p[1]]))
                .collect::<Vec<_>>();
            String::from_utf16_lossy(&words)
        } else {
            String::from_utf8_lossy(raw).into_owned()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn ffi_sizes_match_nvapi() {
            assert_eq!(size_of::<NvSettingValue>(), 4100);
            assert_eq!(size_of::<NvProfile>(), 4116);
            assert_eq!(size_of::<NvApplicationV4>(), 20492);
            assert_eq!(size_of::<NvSetting>(), 12320);
            assert_eq!(size_of::<NvSettingValues>(), 414112);
        }

        /// The capacity handed to DRS_EnumAvailableSettingValues must match the
        /// number of slots the struct actually has; anything larger lets the
        /// driver write past it.
        #[test]
        fn enum_value_capacity_matches_the_struct() {
            let values = NvSettingValues::default();
            assert_eq!(values.setting_values.len(), NVAPI_SETTING_MAX_VALUES);
            assert_eq!(
                size_of::<NvSettingValues>(),
                12 + size_of::<NvSettingValue>() * (NVAPI_SETTING_MAX_VALUES + 1)
            );
        }

        /// ANSI values marshal through the system codepage (upstream parity);
        /// ASCII must round-trip byte-exact in every codepage.
        #[test]
        fn ansi_strings_round_trip_through_the_system_codepage() {
            let values = [
                "C:\\Program Files\\NVIDIA Corporation\\nvngx.dll",
                "game.exe",
                "",
                "plain ascii value 0123456789",
            ];
            for value in values {
                let raw = NvSettingValue::from_value(
                    SettingType::AnsiString,
                    &SettingValue::AnsiString(value.into()),
                )
                .unwrap();
                assert_eq!(raw.ansi(), value, "ANSI round-trip for {value:?}");
            }
        }
    }
}

pub use imp::NvApi;

#[cfg(target_os = "windows")]
impl crate::driver::Backend for NvApi {
    fn driver_version(&mut self) -> Result<(u32, String)> {
        imp::NvApi::driver_version(self)
    }
    fn profiles(&mut self) -> Result<Vec<ProfileSummary>> {
        imp::NvApi::profiles(self)
    }
    fn all_profiles(&mut self) -> Result<Vec<ProfileSummary>> {
        imp::NvApi::all_profiles(self)
    }
    fn total_profile_count(&mut self) -> Result<usize> {
        imp::NvApi::total_profile_count(self)
    }
    fn profile(&mut self, name: &str, resolve_ids: &[u32]) -> Result<ProfileData> {
        imp::NvApi::profile(self, name, resolve_ids)
    }
    fn apply_edits(&mut self, profile: &str, edits: &ProfileEdits) -> Result<()> {
        imp::NvApi::apply_edits(self, profile, edits)
    }
    fn import_nip(&mut self, profiles: &NipProfiles, mode: NipImportMode) -> Result<()> {
        imp::NvApi::import_nip(self, profiles, mode)
    }
    fn restore_profile(&mut self, profile: &str) -> Result<()> {
        imp::NvApi::restore_profile(self, profile)
    }
    fn restore_all(&mut self) -> Result<()> {
        imp::NvApi::restore_all(self)
    }
    fn create_profile(&mut self, name: &str) -> Result<()> {
        imp::NvApi::create_profile(self, name)
    }
    fn delete_profile(&mut self, name: &str) -> Result<()> {
        imp::NvApi::delete_profile(self, name)
    }
    fn add_application(
        &mut self,
        profile: &str,
        executable: &str,
        find_file: Option<&str>,
    ) -> Result<()> {
        imp::NvApi::add_application(self, profile, executable, find_file)
    }
    fn delete_application(&mut self, profile: &str, executable: &str) -> Result<()> {
        imp::NvApi::delete_application(self, profile, executable)
    }
    fn save_text(&mut self, path: &Path) -> Result<()> {
        imp::NvApi::save_text(self, path)
    }
    fn load_text(&mut self, path: &Path) -> Result<()> {
        imp::NvApi::load_text(self, path)
    }
    fn available_setting_ids(&mut self) -> Result<Vec<u32>> {
        imp::NvApi::available_setting_ids(self)
    }
    fn setting_name(&mut self, id: u32) -> Result<String> {
        imp::NvApi::setting_name(self, id)
    }
    fn describe_settings(&mut self, ids: &[u32]) -> Vec<(u32, DriverMetaEntry)> {
        imp::NvApi::describe_settings(self, ids)
    }
    fn scan_profiles(
        &mut self,
        just_modified: bool,
        progress: &mut dyn FnMut(u32),
    ) -> Result<ScanOutput> {
        imp::NvApi::scan_profiles(self, just_modified, progress)
    }
    fn find_profiles_by_path(
        &mut self,
        games: &[Vec<PathBuf>],
    ) -> Result<Vec<Vec<Option<String>>>> {
        Self::find_profiles_by_path(self, games)
    }
    fn find_profiles_using_application(&mut self, application: &str) -> Vec<String> {
        imp::NvApi::find_profiles_using_application(self, application)
    }
}
