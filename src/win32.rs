//! Safe wrappers around the few Windows functions that nvoxide calls directly. Together
//! with `nvapi/ffi.rs`, this file has all unsafe code of the program.

use std::path::Path;

use windows::{
    Win32::{
        Foundation::POINT,
        Globalization::{
            CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar, WideCharToMultiByte,
        },
        Graphics::{
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory,
                IDWriteRenderingParams1,
            },
            Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
        },
        Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives},
        System::Console::{ATTACH_PARENT_PROCESS, AttachConsole},
        UI::{
            Shell::{
                IsUserAnAdmin, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW,
            },
            WindowsAndMessaging::{
                FE_FONTSMOOTHINGCLEARTYPE, GetSystemMetrics, MB_ICONWARNING, MessageBoxW,
                SM_REMOTESESSION, SPI_GETFONTSMOOTHING, SPI_GETFONTSMOOTHINGTYPE, SW_SHOWNORMAL,
                SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
                SystemParametersInfoW,
            },
        },
    },
    core::{HSTRING, Interface, PCWSTR, w},
};

/// Whether this process has administrator rights. Deprecated by Microsoft, but available
/// everywhere, and exactly the check of the original application.
pub fn is_user_admin() -> bool {
    // SAFETY: no parameters and no preconditions.
    unsafe { IsUserAnAdmin() }.as_bool()
}

/// Starts a program with administrator rights, after Windows has asked the user. Returns
/// whether it was started.
pub fn run_as_admin(program: &Path, parameters: &str, directory: Option<&Path>) -> bool {
    let program = HSTRING::from(program);
    let parameters = HSTRING::from(parameters);
    let directory = directory.map(HSTRING::from);
    let directory = directory
        .as_ref()
        .map_or(PCWSTR::null(), |path| PCWSTR(path.as_ptr()));
    // SAFETY: the strings end with a zero and live until the call returns; the directory
    // may be null.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            &program,
            &parameters,
            directory,
            SW_SHOWNORMAL,
        )
    };
    // Documented: larger than 32 on success. Declining the question gives 5.
    result.0 as isize > 32
}

/// Shows a message with a warning sign and waits until it is closed.
pub fn show_warning(title: &str, text: &str) {
    // SAFETY: the strings end with a zero and live until the call returns.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(title),
            MB_ICONWARNING,
        )
    };
}

/// Prints to the console this process was started from, if any.
pub fn attach_parent_console() {
    // SAFETY: no preconditions. Failure means that there is no console.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// Tells Explorer that a file association changed, so it shows the new icon at once.
pub fn notify_associations_changed() {
    // SAFETY: this event has no items, so both pointers are to be null.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Roots of the built-in drives, such as `C:\`.
pub fn fixed_drives() -> Vec<String> {
    const DRIVE_FIXED: u32 = 3;
    // SAFETY: no parameters and no preconditions.
    let present = unsafe { GetLogicalDrives() };
    ('A'..='Z')
        .enumerate()
        .filter(|(bit, _)| present & (1 << bit) != 0)
        .map(|(_, letter)| format!("{letter}:\\"))
        // SAFETY: the string ends with a zero and lives until the call returns.
        .filter(|root| unsafe { GetDriveTypeW(&HSTRING::from(root.as_str())) } == DRIVE_FIXED)
        .collect()
}

/// The monitor that contains a point or is closest to it, without the taskbar, as
/// `(left, top, right, bottom)` in pixels.
pub fn work_area_near(x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    // SAFETY: no preconditions; any point is allowed.
    let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: `cbSize` tells the size of `info`; an invalid monitor only gives an error.
    let known = unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool();
    let area = info.rcWork;
    known.then_some((area.left, area.top, area.right, area.bottom))
}

/// Decodes text in the system's ANSI code page.
pub fn ansi_to_string(bytes: &[u8]) -> String {
    let flags = MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0);
    // SAFETY: slices carry their length. Without a target, the call returns the size.
    let length = unsafe { MultiByteToWideChar(CP_ACP, flags, bytes, None) };
    let mut buffer = vec![0; length.max(0) as usize];
    // SAFETY: slices carry their length.
    let length = unsafe { MultiByteToWideChar(CP_ACP, flags, bytes, Some(&mut buffer)) };
    if length <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    String::from_utf16_lossy(&buffer[..length as usize])
}

/// Encodes text in the system's ANSI code page.
pub fn string_to_ansi(text: &str) -> Vec<u8> {
    let wide: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: slices carry their length. Without a target, the call returns the size.
    let length = unsafe { WideCharToMultiByte(CP_ACP, 0, &wide, None, None, None) };
    let mut buffer = vec![0; length.max(0) as usize];
    // SAFETY: slices carry their length.
    let length = unsafe { WideCharToMultiByte(CP_ACP, 0, &wide, Some(&mut buffer), None, None) };
    if length <= 0 {
        return text.as_bytes().to_vec();
    }
    buffer.truncate(length as usize);
    buffer
}

/// Whether Windows smooths text with ClearType. False in remote sessions: they rescale and
/// recompress the picture, so colored edges only hurt there.
pub fn uses_cleartype() -> bool {
    let setting = |action: SYSTEM_PARAMETERS_INFO_ACTION| {
        let mut value = 0u32;
        let target = Some((&raw mut value).cast());
        // SAFETY: only used for the two settings below, which are 32-bit numbers.
        let known = unsafe {
            SystemParametersInfoW(action, 0, target, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
        };
        known.map_or(0, |()| value)
    };
    // SAFETY: no preconditions.
    let remote = unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0;
    !remote
        && setting(SPI_GETFONTSMOOTHING) != 0
        && setting(SPI_GETFONTSMOOTHINGTYPE) == FE_FONTSMOOTHINGCLEARTYPE
}

/// How DirectWrite draws text on this PC.
pub struct TextParameters {
    pub gamma: f32,
    pub contrast: f32,
    pub grayscale_contrast: Option<f32>,
    pub cleartype_level: f32,
    /// `DWRITE_PIXEL_GEOMETRY`
    pub pixel_geometry: i32,
}

pub fn text_parameters() -> Option<TextParameters> {
    // SAFETY: the type parameter is an interface that this function can create.
    let factory: IDWriteFactory =
        unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.ok()?;
    // SAFETY: a method without preconditions of a live object.
    let parameters = unsafe { factory.CreateRenderingParams() }.ok()?;
    let newer = parameters.cast::<IDWriteRenderingParams1>().ok();
    // SAFETY: methods of live objects that only return numbers.
    Some(unsafe {
        TextParameters {
            gamma: parameters.GetGamma(),
            contrast: parameters.GetEnhancedContrast(),
            grayscale_contrast: newer.map(|newer| newer.GetGrayscaleEnhancedContrast()),
            cleartype_level: parameters.GetClearTypeLevel(),
            pixel_geometry: parameters.GetPixelGeometry().0,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_answers() {
        let system_drive = std::env::var("SystemDrive").expect("set by Windows");
        assert!(fixed_drives().contains(&format!("{system_drive}\\")));
        assert!(text_parameters().is_some_and(|text| text.gamma > 0.0));
        let _ = (is_user_admin(), uses_cleartype(), work_area_near(0, 0));
    }

    #[test]
    fn ansi_text_keeps_its_ascii_characters() {
        for text in ["", "plain ascii 0123456789"] {
            assert_eq!(string_to_ansi(text), text.as_bytes());
            assert_eq!(ansi_to_string(text.as_bytes()), text);
        }
    }
}
