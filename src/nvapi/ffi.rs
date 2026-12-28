//! Safe wrappers around NVIDIA's `nvapi64.dll`. All unsafe code of the driver access is
//! in this file.
//!
//! What the wrappers guarantee, so that no caller can break memory safety:
//!
//! - The library stays loaded and initialized as long as a [`Session`] exists.
//! - A session handle is only used while its [`Session`] lives, on the thread it belongs to.
//! - A [`Profile`] only works with the session that returned it, and no longer after a
//!   call that can delete profiles.
//! - Strings passed to the driver end with a zero ([`WideName`]), and buffers are as large
//!   as the driver is told.

use std::{
    ffi::{c_char, c_void},
    mem::size_of,
    ptr::{NonNull, null_mut},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use bytemuck::Zeroable;
use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};

use super::{NvApiError, Result};

const NVAPI_OK: i32 = 0;
const NVAPI_END_ENUMERATION: i32 = -7;
/// Returned by DRS_SetSetting / DRS_DeleteProfileSetting without administrator rights, and
/// also with them for setting ids the driver does not expose at all (the same ids report
/// `SETTING_NOT_FOUND` from DRS_GetSetting and are missing from
/// DRS_EnumAvailableSettingIds). Empirically established on 6xx drivers: only exposed ids
/// are accepted, on every profile alike, regardless of value or location.
pub const NVAPI_INVALID_USER_PRIVILEGE: i32 = -137;
/// Another entry for the executable exists; see `programs`.
pub const NVAPI_EXECUTABLE_ALREADY_IN_USE: i32 = -167;
pub const NVAPI_SETTING_NOT_FOUND: i32 = -160;
const NVAPI_PROFILE_NOT_FOUND: i32 = -163;
pub const NVAPI_PROFILE_NAME_IN_USE: i32 = -164;
const NVAPI_EXECUTABLE_NOT_FOUND: i32 = -166;

pub const NVAPI_UNICODE_STRING_MAX: usize = 2048;
const NVAPI_SHORT_STRING_MAX: usize = 64;
pub const NVAPI_SETTING_MAX_VALUES: usize = 100;
pub const VALUE_RAW_SIZE: usize = 4100;

/// How many entries the driver is asked for at once. Most profiles have fewer.
const SETTINGS_PER_CALL: usize = 32;
const APPLICATIONS_PER_CALL: usize = 8;

type Handle = *mut c_void;
type WideBuffer = [u16; NVAPI_UNICODE_STRING_MAX];

#[repr(C)]
#[derive(Clone, Copy, Zeroable)]
pub struct NvSettingValue {
    pub raw: [u8; VALUE_RAW_SIZE],
}

#[repr(C)]
#[derive(Clone, Copy, Zeroable)]
pub struct NvSetting {
    version: u32,
    pub setting_name: WideBuffer,
    pub setting_id: u32,
    pub setting_type: i32,
    pub setting_location: i32,
    pub is_current_predefined: u32,
    pub is_predefined_valid: u32,
    pub predefined_value: NvSettingValue,
    pub current_value: NvSettingValue,
}

#[repr(C)]
#[derive(Clone, Copy, Zeroable)]
pub struct NvApplicationV4 {
    version: u32,
    pub is_predefined: u32,
    pub app_name: WideBuffer,
    pub user_friendly_name: WideBuffer,
    pub launcher: WideBuffer,
    pub file_in_folder: WideBuffer,
    pub bitvector1: u32,
    pub command_line: WideBuffer,
}

#[repr(C)]
#[derive(Clone, Copy, Zeroable)]
pub struct NvProfile {
    version: u32,
    pub profile_name: WideBuffer,
    pub gpu_support: u32,
    pub is_predefined: u32,
    pub num_of_apps: u32,
    pub num_of_settings: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Zeroable)]
pub struct NvSettingValues {
    version: u32,
    num_setting_values: u32,
    pub setting_type: i32,
    pub default_value: NvSettingValue,
    setting_values: [NvSettingValue; NVAPI_SETTING_MAX_VALUES],
}

/// Structures that carry their size and version in front.
trait Versioned: Zeroable {
    const VERSION: u32;
    fn version_field(&mut self) -> &mut u32;

    fn new_boxed() -> Box<Self> {
        let mut value = bytemuck::zeroed_box::<Self>();
        value.stamp();
        value
    }

    fn new_boxed_slice(length: usize) -> Box<[Self]> {
        let mut values = bytemuck::zeroed_slice_box::<Self>(length);
        values.iter_mut().for_each(Self::stamp);
        values
    }

    fn stamp(&mut self) {
        *self.version_field() = size_of::<Self>() as u32 | (Self::VERSION << 16);
    }
}

macro_rules! versioned {
    ($($structure:ident: $version:literal),*) => {$(
        impl Versioned for $structure {
            const VERSION: u32 = $version;
            fn version_field(&mut self) -> &mut u32 {
                &mut self.version
            }
        }
    )*};
}
versioned!(NvSetting: 1, NvApplicationV4: 4, NvProfile: 1, NvSettingValues: 1);

impl NvSetting {
    /// Forgets the previous answer. The driver ends its strings with a zero and gives the
    /// length of binary values, so what is behind them does not matter.
    fn reset(&mut self) {
        self.stamp();
        self.setting_name[0] = 0;
        self.setting_id = 0;
        self.setting_type = 0;
        self.setting_location = 0;
        self.is_current_predefined = 0;
        self.is_predefined_valid = 0;
        self.predefined_value.raw[..8].fill(0);
        self.current_value.raw[..8].fill(0);
    }
}

impl NvApplicationV4 {
    fn reset(&mut self) {
        self.stamp();
        self.is_predefined = 0;
        self.bitvector1 = 0;
        for text in [
            &mut self.app_name,
            &mut self.user_friendly_name,
            &mut self.launcher,
            &mut self.file_in_folder,
            &mut self.command_line,
        ] {
            text[0] = 0;
        }
    }
}

impl NvSettingValues {
    pub fn values(&self) -> &[NvSettingValue] {
        let count = self.num_setting_values as usize;
        &self.setting_values[..count.min(NVAPI_SETTING_MAX_VALUES)]
    }
}

/// UTF-16 text that ends with its only zero and fits into the driver's strings.
#[derive(Clone, Copy)]
pub struct WideName<'a>(&'a [u16]);

impl<'a> WideName<'a> {
    pub fn new(text: &'a [u16]) -> Option<Self> {
        let end = text.iter().position(|unit| *unit == 0)?;
        (end + 1 == text.len() && text.len() <= NVAPI_UNICODE_STRING_MAX).then_some(Self(text))
    }

    fn as_ptr(self) -> *const u16 {
        self.0.as_ptr()
    }

    fn write_to(self, target: &mut WideBuffer) {
        target.fill(0);
        target[..self.0.len()].copy_from_slice(self.0);
    }
}

pub fn check(status: i32, operation: &'static str) -> Result<()> {
    if status == NVAPI_OK {
        Ok(())
    } else {
        Err(NvApiError::Status { operation, status })
    }
}

type QueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;
type SimpleFn = unsafe extern "C" fn() -> i32;
type SessionFn = unsafe extern "C" fn(Handle) -> i32;
type ProfileFn = unsafe extern "C" fn(Handle, Handle) -> i32;
type SettingFn = unsafe extern "C" fn(Handle, Handle, u32) -> i32;
type FileFn = unsafe extern "C" fn(Handle, *const u16) -> i32;

/// The functions of NVAPI that nvoxide uses.
struct Functions {
    unload: Option<SimpleFn>,
    driver_version: unsafe extern "C" fn(*mut u32, *mut c_char) -> i32,
    create_session: unsafe extern "C" fn(*mut Handle) -> i32,
    destroy_session: SessionFn,
    load_settings: SessionFn,
    save_settings: SessionFn,
    load_file: FileFn,
    save_file: FileFn,
    create_profile: unsafe extern "C" fn(Handle, *mut NvProfile, *mut Handle) -> i32,
    delete_profile: ProfileFn,
    global_profile: unsafe extern "C" fn(Handle, *mut Handle) -> i32,
    profile_info: unsafe extern "C" fn(Handle, Handle, *mut NvProfile) -> i32,
    find_profile: unsafe extern "C" fn(Handle, *const u16, *mut Handle) -> i32,
    enum_profiles: unsafe extern "C" fn(Handle, u32, *mut Handle) -> i32,
    profile_count: unsafe extern "C" fn(Handle, *mut u32) -> i32,
    create_application: unsafe extern "C" fn(Handle, Handle, *mut NvApplicationV4) -> i32,
    delete_application: unsafe extern "C" fn(Handle, Handle, *mut NvApplicationV4) -> i32,
    enum_applications:
        unsafe extern "C" fn(Handle, Handle, u32, *mut u32, *mut NvApplicationV4) -> i32,
    find_application:
        Option<unsafe extern "C" fn(Handle, *const u16, *mut Handle, *mut NvApplicationV4) -> i32>,
    set_setting: unsafe extern "C" fn(Handle, Handle, *mut NvSetting, u32, u32) -> i32,
    get_setting: unsafe extern "C" fn(Handle, Handle, u32, *mut NvSetting, *mut u32) -> i32,
    enum_settings: unsafe extern "C" fn(Handle, Handle, u32, *mut u32, *mut NvSetting) -> i32,
    enum_setting_ids: unsafe extern "C" fn(*mut u32, *mut u32) -> i32,
    enum_setting_values: unsafe extern "C" fn(u32, *mut u32, *mut NvSettingValues) -> i32,
    setting_name: unsafe extern "C" fn(u32, *mut u16) -> i32,
    delete_setting: SettingFn,
    restore_setting: SettingFn,
    restore_all: SessionFn,
    restore_profile: ProfileFn,
}

impl Functions {
    /// # Safety
    ///
    /// `query` must be `nvapi_QueryInterface` of an initialized NVAPI.
    unsafe fn resolve(query: QueryInterface) -> Result<Self> {
        /// Finds the function with the first id that this driver knows.
        ///
        /// # Safety
        ///
        /// `T` must be the type of the functions with these ids.
        unsafe fn optional<T: Copy>(query: QueryInterface, ids: &[u32]) -> Option<T> {
            const { assert!(size_of::<T>() == size_of::<*mut c_void>()) };
            ids.iter().find_map(|id| {
                // SAFETY: any number may be asked for; unknown ones give null.
                let address = NonNull::new(unsafe { query(*id) })?;
                // SAFETY: the address of a function is a valid function pointer of its
                // type, which the caller vouches for, and the sizes are equal.
                Some(unsafe { std::mem::transmute_copy::<NonNull<c_void>, T>(&address) })
            })
        }
        macro_rules! required {
            ($name:literal, $($id:literal),+) => {
                // SAFETY: the field's type is the signature of $name in NVIDIA's nvapi.h.
                unsafe { optional(query, &[$($id),+]) }.ok_or(NvApiError::MissingFunction($name))?
            };
        }
        Ok(Self {
            // SAFETY: NvAPI_Unload has no parameters.
            unload: unsafe { optional(query, &[0xD22B_DD7E]) },
            driver_version: required!("SYS_GetDriverAndBranchVersion", 0x2926_AAAD),
            create_session: required!("DRS_CreateSession", 0x0694_D52E),
            destroy_session: required!("DRS_DestroySession", 0xDAD9_CFF8),
            load_settings: required!("DRS_LoadSettings", 0x375D_BD6B),
            save_settings: required!("DRS_SaveSettings", 0xFCBC_7E14),
            load_file: required!("DRS_LoadSettingsFromFileEx", 0xC63C_045B),
            save_file: required!("DRS_SaveSettingsToFileEx", 0x1267_818E),
            create_profile: required!("DRS_CreateProfile", 0xCC17_6068),
            delete_profile: required!("DRS_DeleteProfile", 0x1709_3206),
            global_profile: required!("DRS_GetCurrentGlobalProfile", 0x617B_FF9F),
            profile_info: required!("DRS_GetProfileInfo", 0x61CD_6FD6),
            find_profile: required!("DRS_FindProfileByName", 0x7E4A_9A0B),
            enum_profiles: required!("DRS_EnumProfiles", 0xBC37_1EE0),
            profile_count: required!("DRS_GetNumProfiles", 0x1DAE_4FBC),
            create_application: required!("DRS_CreateApplication", 0x4347_A9DE),
            delete_application: required!("DRS_DeleteApplicationEx", 0xC5EA_85A1),
            enum_applications: required!("DRS_EnumApplications", 0x7FA2_173A),
            // SAFETY: the field's type is the signature of DRS_FindApplicationByName.
            find_application: unsafe { optional(query, &[0xEEE5_66B2]) },
            set_setting: required!("DRS_SetSetting", 0x8A2C_F5F5, 0x577D_D202),
            get_setting: required!("DRS_GetSetting", 0xEA99_498D, 0x73BF_8338),
            enum_settings: required!("DRS_EnumSettings", 0xCFD6_983E, 0xAE30_39DA),
            enum_setting_ids: required!("DRS_EnumAvailableSettingIds", 0xE5DE_48E5, 0xF020_614A),
            enum_setting_values: required!("DRS_EnumAvailableSettingValues", 0x2EC3_9F90),
            setting_name: required!("DRS_GetSettingNameFromId", 0x1EB1_3791, 0xD61C_BE6E),
            delete_setting: required!("DRS_DeleteProfileSetting", 0xD20D_29DF, 0xE4A2_6362),
            restore_setting: required!(
                "DRS_RestoreProfileDefaultSetting",
                0x7DD5_B261,
                0x53F0_381E
            ),
            restore_all: required!("DRS_RestoreAllDefaults", 0x5927_B094),
            restore_profile: required!("DRS_RestoreProfileDefault", 0xFA5F_6134),
        })
    }
}

/// The initialized library.
pub struct Driver {
    functions: Functions,
    /// Last, so it is unloaded after everything else is gone.
    _library: Library,
}

impl Driver {
    pub fn open() -> Result<Rc<Self>> {
        let library_error = |error: libloading::Error| NvApiError::Library(error.to_string());
        // Only from System32, where the driver installs it: nvoxide usually runs elevated,
        // and a file of this name next to the program must not run with it.
        // SAFETY: NVIDIA's library may be loaded and unloaded at any time.
        let library =
            unsafe { Library::load_with_flags("nvapi64.dll", LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .map_err(library_error)?;
        // SAFETY: this is the documented signature of the only exported function.
        let query = *unsafe { library.get::<QueryInterface>(b"nvapi_QueryInterface\0") }
            .map_err(library_error)?;
        // SAFETY: any number may be asked for; unknown ones give null.
        let initialize = NonNull::new(unsafe { query(0x0150_E828) })
            .ok_or(NvApiError::MissingFunction("NvAPI_Initialize"))?;
        // SAFETY: the address is that of NvAPI_Initialize, which has no parameters.
        let initialize = unsafe { std::mem::transmute::<NonNull<c_void>, SimpleFn>(initialize) };
        // SAFETY: may be called at any time; the library is loaded.
        check(unsafe { initialize() }, "Initialize")?;
        // SAFETY: NVAPI is initialized.
        let functions = unsafe { Functions::resolve(query) }?;
        Ok(Rc::new(Self {
            functions,
            _library: library,
        }))
    }

    pub fn version(&self) -> Result<(u32, String)> {
        let mut version = 0;
        let mut branch: [c_char; NVAPI_SHORT_STRING_MAX] = [0; NVAPI_SHORT_STRING_MAX];
        // SAFETY: the driver writes a number and a string of NVAPI_SHORT_STRING_MAX bytes.
        let status = unsafe { (self.functions.driver_version)(&mut version, branch.as_mut_ptr()) };
        check(status, "SYS_GetDriverAndBranchVersion")?;
        let bytes: Vec<u8> = branch
            .iter()
            .take_while(|byte| **byte != 0)
            .map(|byte| *byte as u8)
            .collect();
        Ok((version, String::from_utf8_lossy(&bytes).into_owned()))
    }

    pub fn setting_ids(&self) -> Result<Vec<u32>> {
        let mut ids = vec![0; 16_384];
        let mut count = ids.len() as u32;
        // SAFETY: `count` is the capacity of `ids`.
        let status = unsafe { (self.functions.enum_setting_ids)(ids.as_mut_ptr(), &mut count) };
        check(status, "DRS_EnumAvailableSettingIds")?;
        ids.truncate(count as usize);
        ids.shrink_to_fit();
        Ok(ids)
    }

    pub fn setting_name(&self, id: u32) -> Result<WideBuffer> {
        let mut name = [0; NVAPI_UNICODE_STRING_MAX];
        // SAFETY: the driver writes a string of at most NVAPI_UNICODE_STRING_MAX units.
        let status = unsafe { (self.functions.setting_name)(id, name.as_mut_ptr()) };
        check(status, "DRS_GetSettingNameFromId")?;
        Ok(name)
    }

    /// A buffer for [`Self::setting_values`]. It is large, so use it for many settings.
    pub fn values_buffer() -> Box<NvSettingValues> {
        NvSettingValues::new_boxed()
    }

    /// Reads the predefined values of a setting. `Some(true)` if the driver has a list for
    /// it, `Some(false)` if it only knows the setting, `None` if it does not know it.
    pub fn setting_values(&self, id: u32, values: &mut NvSettingValues) -> Option<bool> {
        values.stamp();
        values.num_setting_values = 0;
        values.setting_type = 0;
        values.default_value.raw[..8].fill(0);
        // The capacity: a larger number would let the driver write past the structure.
        let mut count = NVAPI_SETTING_MAX_VALUES as u32;
        // SAFETY: `values` has room for `count` values and its version tells its size.
        let status = unsafe { (self.functions.enum_setting_values)(id, &mut count, values) };
        match status {
            NVAPI_OK => Some(count > 0),
            NVAPI_END_ENUMERATION => Some(false),
            _ => None,
        }
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        if let Some(unload) = self.functions.unload {
            // SAFETY: matches the initialization in `open`. Sessions keep the driver
            // alive, so none is left.
            unsafe { unload() };
        }
    }
}

/// A profile of the session that returned it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Profile {
    handle: NonNull<c_void>,
    epoch: u64,
}

/// A copy of the driver's profile database in memory. Changes only reach the database
/// with [`Session::save`].
///
/// It contains a pointer and is therefore not `Send`: it stays on its thread.
pub struct Session {
    driver: Rc<Driver>,
    handle: NonNull<c_void>,
    /// Marks the profiles that are valid. No two sessions ever have the same number.
    epoch: u64,
    /// Buffers for the driver's answers, reused for all calls.
    info: Box<NvProfile>,
    settings: Box<[NvSetting]>,
    applications: Box<[NvApplicationV4]>,
}

fn next_epoch() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Session {
    /// An empty session, for [`Self::load`] or [`Self::load_file`].
    pub fn new(driver: &Rc<Driver>) -> Result<Self> {
        let mut handle = null_mut();
        // SAFETY: the driver writes one handle.
        let status = unsafe { (driver.functions.create_session)(&mut handle) };
        check(status, "DRS_CreateSession")?;
        Ok(Self {
            driver: Rc::clone(driver),
            handle: non_null(handle, "DRS_CreateSession")?,
            epoch: next_epoch(),
            info: NvProfile::new_boxed(),
            settings: NvSetting::new_boxed_slice(SETTINGS_PER_CALL),
            applications: NvApplicationV4::new_boxed_slice(APPLICATIONS_PER_CALL),
        })
    }

    /// Calls a function that needs nothing but the session.
    fn call(&self, function: SessionFn, operation: &'static str) -> Result<()> {
        // SAFETY: the session is open as long as `self` exists.
        check(unsafe { function(self.handle.as_ptr()) }, operation)
    }

    /// Reads the profile database.
    pub fn load(&mut self) -> Result<()> {
        self.epoch = next_epoch();
        self.call(self.driver.functions.load_settings, "DRS_LoadSettings")
    }

    /// Writes the profile database.
    pub fn save(&mut self) -> Result<()> {
        self.call(self.driver.functions.save_settings, "DRS_SaveSettings")
    }

    pub fn restore_all(&mut self) -> Result<()> {
        self.epoch = next_epoch();
        self.call(self.driver.functions.restore_all, "DRS_RestoreAllDefaults")
    }

    /// Reads or writes a file in NVIDIA's text format.
    fn call_file(&self, function: FileFn, path: WideName, operation: &'static str) -> Result<()> {
        // SAFETY: the session is open and the path ends with a zero.
        check(
            unsafe { function(self.handle.as_ptr(), path.as_ptr()) },
            operation,
        )
    }

    pub fn load_file(&mut self, path: WideName) -> Result<()> {
        self.epoch = next_epoch();
        self.call_file(
            self.driver.functions.load_file,
            path,
            "DRS_LoadSettingsFromFileEx",
        )
    }

    pub fn save_file(&self, path: WideName) -> Result<()> {
        self.call_file(
            self.driver.functions.save_file,
            path,
            "DRS_SaveSettingsToFileEx",
        )
    }

    fn profile(&self, handle: Handle, operation: &'static str) -> Result<Profile> {
        Ok(Profile {
            handle: non_null(handle, operation)?,
            epoch: self.epoch,
        })
    }

    /// The handle of a profile, unless it may have been deleted or is another session's.
    fn handle_of(&self, profile: Profile) -> Result<Handle> {
        if profile.epoch == self.epoch {
            Ok(profile.handle.as_ptr())
        } else {
            Err(NvApiError::InvalidValue(
                "the driver profile is no longer open".into(),
            ))
        }
    }

    pub fn profile_count(&self) -> Result<u32> {
        let mut count = 0;
        // SAFETY: the session is open; the driver writes one number.
        let status =
            unsafe { (self.driver.functions.profile_count)(self.handle.as_ptr(), &mut count) };
        check(status, "DRS_GetNumProfiles")?;
        Ok(count)
    }

    /// The profile at a position, `None` behind the last one. The driver walks through its
    /// list for this, so going through all profiles is slow.
    pub fn profile_at(&self, index: u32) -> Result<Option<Profile>> {
        let mut handle = null_mut();
        // SAFETY: the session is open; the driver writes one handle.
        let status = unsafe {
            (self.driver.functions.enum_profiles)(self.handle.as_ptr(), index, &mut handle)
        };
        if status == NVAPI_END_ENUMERATION {
            return Ok(None);
        }
        check(status, "DRS_EnumProfiles")?;
        self.profile(handle, "DRS_EnumProfiles").map(Some)
    }

    pub fn find_profile(&self, name: WideName) -> Result<Option<Profile>> {
        let mut handle = null_mut();
        // SAFETY: the session is open, the name ends with a zero, and the driver writes
        // one handle.
        let status = unsafe {
            (self.driver.functions.find_profile)(self.handle.as_ptr(), name.as_ptr(), &mut handle)
        };
        if status == NVAPI_PROFILE_NOT_FOUND {
            return Ok(None);
        }
        check(status, "DRS_FindProfileByName")?;
        self.profile(handle, "DRS_FindProfileByName").map(Some)
    }

    pub fn global_profile(&self) -> Result<Profile> {
        let mut handle = null_mut();
        // SAFETY: the session is open; the driver writes one handle.
        let status =
            unsafe { (self.driver.functions.global_profile)(self.handle.as_ptr(), &mut handle) };
        check(status, "DRS_GetCurrentGlobalProfile")?;
        self.profile(handle, "DRS_GetCurrentGlobalProfile")
    }

    pub fn info(&mut self, profile: Profile) -> Result<&NvProfile> {
        let handle = self.handle_of(profile)?;
        self.info.stamp();
        // SAFETY: session and profile are open; the version of `info` tells its size.
        let status = unsafe {
            (self.driver.functions.profile_info)(self.handle.as_ptr(), handle, &mut *self.info)
        };
        check(status, "DRS_GetProfileInfo")?;
        Ok(&self.info)
    }

    pub fn create_profile(&mut self, name: WideName) -> Result<Profile> {
        let mut description = NvProfile::new_boxed();
        name.write_to(&mut description.profile_name);
        let mut handle = null_mut();
        // SAFETY: the session is open, the version of `description` tells its size, and
        // the driver writes one handle.
        let status = unsafe {
            (self.driver.functions.create_profile)(
                self.handle.as_ptr(),
                &mut *description,
                &mut handle,
            )
        };
        check(status, "DRS_CreateProfile")?;
        self.profile(handle, "DRS_CreateProfile")
    }

    /// Deletes or resets a profile, which ends the validity of all [`Profile`]s.
    fn call_profile(
        &mut self,
        function: ProfileFn,
        profile: Profile,
        operation: &'static str,
    ) -> Result<()> {
        let handle = self.handle_of(profile)?;
        self.epoch = next_epoch();
        // SAFETY: session and profile are open.
        check(unsafe { function(self.handle.as_ptr(), handle) }, operation)
    }

    pub fn delete_profile(&mut self, profile: Profile) -> Result<()> {
        self.call_profile(
            self.driver.functions.delete_profile,
            profile,
            "DRS_DeleteProfile",
        )
    }

    pub fn restore_profile(&mut self, profile: Profile) -> Result<()> {
        let function = self.driver.functions.restore_profile;
        self.call_profile(function, profile, "DRS_RestoreProfileDefault")
    }

    /// Returns the driver's status, because callers handle some errors.
    pub fn create_application(
        &mut self,
        profile: Profile,
        name: WideName,
        file_in_folder: Option<WideName>,
    ) -> Result<i32> {
        let handle = self.handle_of(profile)?;
        let mut application = NvApplicationV4::new_boxed();
        name.write_to(&mut application.app_name);
        if let Some(file) = file_in_folder {
            file.write_to(&mut application.file_in_folder);
        }
        // SAFETY: session and profile are open; the version of `application` tells its size.
        Ok(unsafe {
            (self.driver.functions.create_application)(
                self.handle.as_ptr(),
                handle,
                &mut *application,
            )
        })
    }

    /// Deletes the first entry that `wanted` accepts. Returns whether there was one.
    ///
    /// DRS_DeleteApplication, which takes only a name, does not find entries that need a
    /// file in the same folder.
    pub fn delete_application(
        &mut self,
        profile: Profile,
        wanted: impl Fn(&NvApplicationV4) -> bool,
    ) -> Result<bool> {
        let mut found: Option<Box<NvApplicationV4>> = None;
        self.for_each_application(profile, |application| {
            if found.is_none() && wanted(application) {
                let mut copy = NvApplicationV4::new_boxed();
                *copy = *application;
                found = Some(copy);
            }
        })?;
        let Some(mut application) = found else {
            return Ok(false);
        };
        let handle = self.handle_of(profile)?;
        // SAFETY: session and profile are open; the version of `application` tells its size.
        let status = unsafe {
            (self.driver.functions.delete_application)(
                self.handle.as_ptr(),
                handle,
                &mut *application,
            )
        };
        check(status, "DRS_DeleteApplicationEx").map(|()| true)
    }

    pub fn for_each_application(
        &mut self,
        profile: Profile,
        mut visit: impl FnMut(&NvApplicationV4),
    ) -> Result<()> {
        let handle = self.handle_of(profile)?;
        let mut start = 0u32;
        loop {
            self.applications
                .iter_mut()
                .for_each(NvApplicationV4::reset);
            let mut count = self.applications.len() as u32;
            // SAFETY: session and profile are open; `count` is the capacity of the buffer,
            // whose entries tell their size by their version.
            let status = unsafe {
                (self.driver.functions.enum_applications)(
                    self.handle.as_ptr(),
                    handle,
                    start,
                    &mut count,
                    self.applications.as_mut_ptr(),
                )
            };
            if status == NVAPI_END_ENUMERATION {
                return Ok(());
            }
            check(status, "DRS_EnumApplications")?;
            self.applications
                .iter()
                .take(count as usize)
                .for_each(&mut visit);
            if (count as usize) < self.applications.len() {
                return Ok(());
            }
            start = start.saturating_add(count);
        }
    }

    /// The profile that the driver applies to an executable, given with its path.
    pub fn find_application(&mut self, path: WideName) -> Result<Option<Profile>> {
        let find = self
            .driver
            .functions
            .find_application
            .ok_or(NvApiError::MissingFunction("DRS_FindApplicationByName"))?;
        let application = &mut self.applications[0];
        application.reset();
        let mut handle = null_mut();
        // SAFETY: the session is open, the path ends with a zero, the driver writes one
        // handle, and the version of `application` tells its size.
        let status = unsafe {
            find(
                self.handle.as_ptr(),
                path.as_ptr(),
                &mut handle,
                application,
            )
        };
        if status == NVAPI_EXECUTABLE_NOT_FOUND {
            return Ok(None);
        }
        check(status, "DRS_FindApplicationByName")?;
        self.profile(handle, "DRS_FindApplicationByName").map(Some)
    }

    /// The settings that the profile itself contains.
    pub fn for_each_setting(
        &mut self,
        profile: Profile,
        mut visit: impl FnMut(&NvSetting) -> Result<()>,
    ) -> Result<()> {
        let handle = self.handle_of(profile)?;
        let mut start = 0u32;
        loop {
            self.settings.iter_mut().for_each(NvSetting::reset);
            let mut count = self.settings.len() as u32;
            // SAFETY: session and profile are open; `count` is the capacity of the buffer,
            // whose entries tell their size by their version.
            let status = unsafe {
                (self.driver.functions.enum_settings)(
                    self.handle.as_ptr(),
                    handle,
                    start,
                    &mut count,
                    self.settings.as_mut_ptr(),
                )
            };
            if status == NVAPI_END_ENUMERATION {
                return Ok(());
            }
            check(status, "DRS_EnumSettings")?;
            self.settings
                .iter()
                .take(count as usize)
                .try_for_each(&mut visit)?;
            if (count as usize) < self.settings.len() {
                return Ok(());
            }
            start = start.saturating_add(count);
        }
    }

    /// The value that is in force for a profile, wherever it comes from.
    pub fn setting(&mut self, profile: Profile, id: u32) -> Result<Option<&NvSetting>> {
        let handle = self.handle_of(profile)?;
        let setting = &mut self.settings[0];
        setting.reset();
        let mut reserved = 0;
        // SAFETY: session and profile are open; the version of `setting` tells its size.
        let status = unsafe {
            (self.driver.functions.get_setting)(
                self.handle.as_ptr(),
                handle,
                id,
                setting,
                &mut reserved,
            )
        };
        if status == NVAPI_SETTING_NOT_FOUND {
            return Ok(None);
        }
        check(status, "DRS_GetSetting")?;
        Ok(Some(setting))
    }

    /// Returns the driver's status, because callers handle some errors.
    pub fn set_setting(
        &mut self,
        profile: Profile,
        id: u32,
        setting_type: i32,
        value: &NvSettingValue,
    ) -> Result<i32> {
        let handle = self.handle_of(profile)?;
        let mut setting = NvSetting::new_boxed();
        setting.setting_id = id;
        setting.setting_type = setting_type;
        setting.current_value = *value;
        // SAFETY: session and profile are open; the version of `setting` tells its size.
        Ok(unsafe {
            (self.driver.functions.set_setting)(self.handle.as_ptr(), handle, &mut *setting, 0, 0)
        })
    }

    /// Removes a setting, also a value of NVIDIA. Returns the driver's status, because
    /// callers handle some errors.
    pub fn delete_setting(&mut self, profile: Profile, id: u32) -> Result<i32> {
        self.call_setting(self.driver.functions.delete_setting, profile, id)
    }

    /// Gives a setting the value of NVIDIA back, or removes it if there is none.
    pub fn restore_setting(&mut self, profile: Profile, id: u32) -> Result<i32> {
        self.call_setting(self.driver.functions.restore_setting, profile, id)
    }

    fn call_setting(&mut self, function: SettingFn, profile: Profile, id: u32) -> Result<i32> {
        let handle = self.handle_of(profile)?;
        // SAFETY: session and profile are open.
        Ok(unsafe { function(self.handle.as_ptr(), handle, id) })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Nothing can be done about a failure; the memory goes with the process.
        let _ = self.call(self.driver.functions.destroy_session, "DRS_DestroySession");
    }
}

fn non_null(handle: Handle, operation: &'static str) -> Result<NonNull<c_void>> {
    NonNull::new(handle).ok_or(NvApiError::Status {
        operation,
        status: NVAPI_OK,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_match_nvapi() {
        assert_eq!(size_of::<NvSettingValue>(), 4100);
        assert_eq!(size_of::<NvProfile>(), 4116);
        assert_eq!(size_of::<NvApplicationV4>(), 20492);
        assert_eq!(size_of::<NvSetting>(), 12320);
        assert_eq!(size_of::<NvSettingValues>(), 414112);
        assert_eq!(NvSetting::new_boxed().version, 0x0001_3020);
        assert_eq!(NvApplicationV4::new_boxed_slice(2)[1].version, 0x0004_500C);
    }

    #[test]
    fn a_corrupt_value_count_stays_inside_the_structure() {
        let mut values = NvSettingValues::new_boxed();
        values.num_setting_values = u32::MAX;
        assert_eq!(values.values().len(), NVAPI_SETTING_MAX_VALUES);
    }

    #[test]
    fn names_need_exactly_one_zero_at_the_end() {
        assert!(WideName::new(&[65, 66, 0]).is_some());
        assert!(WideName::new(&[0]).is_some());
        assert!(WideName::new(&[]).is_none());
        assert!(WideName::new(&[65, 66]).is_none());
        assert!(WideName::new(&[65, 0, 66, 0]).is_none());
        let mut longest = vec![65; NVAPI_UNICODE_STRING_MAX];
        longest[NVAPI_UNICODE_STRING_MAX - 1] = 0;
        assert!(WideName::new(&longest).is_some());
        longest.insert(0, 65);
        assert!(WideName::new(&longest).is_none());
    }
}
