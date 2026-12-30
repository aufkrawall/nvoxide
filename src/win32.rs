//! Safe wrappers around the few Windows functions that nvoxide calls directly. Together
//! with `nvapi/ffi.rs`, this file has all unsafe code of the program.

use std::{
    io,
    os::windows::{
        ffi::OsStringExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        Foundation::{HANDLE, POINT, WAIT_OBJECT_0},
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
        Storage::FileSystem::{
            GetDriveTypeW, GetLogicalDrives, MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW,
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize, IPersistFile,
            },
            Console::{ATTACH_PARENT_PROCESS, AttachConsole},
            LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories},
            Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        },
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
            Shell::{
                FOLDERID_CommonPrograms, FOLDERID_ProgramFiles, FOLDERID_PublicDesktop,
                IShellLinkW, IsUserAnAdmin, KF_FLAG_DEFAULT, SEE_MASK_NOASYNC,
                SEE_MASK_NOCLOSEPROCESS, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify,
                SHELLEXECUTEINFOW, SHGetKnownFolderPath, ShellExecuteExW, ShellLink,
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

/// Whether Windows can supply the system backdrop and the user allows transparency.
pub fn system_backdrop_available() -> bool {
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
    };
    let build: Option<u32> = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()
        .and_then(|key| key.get_value::<String, _>("CurrentBuildNumber").ok())
        .and_then(|s| s.parse().ok());
    let enabled = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .ok()
        .and_then(|key| key.get_value::<u32, _>("EnableTransparency").ok());
    build.is_some_and(|b| b >= 22621) && enabled != Some(0)
}

pub fn apply_backdrop(
    window: &egui_winit::winit::window::Window,
    mode: crate::backdrop::Backdrop,
    dark: bool,
) -> bool {
    use egui_winit::winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    use windows::Win32::{
        Foundation::HWND,
        Graphics::Dwm::{
            DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmExtendFrameIntoClientArea,
            DwmSetWindowAttribute,
        },
        UI::Controls::MARGINS,
    };
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return false;
    };
    let hwnd = HWND(handle.hwnd.get() as *mut _);
    let kind: i32 = match mode {
        crate::backdrop::Backdrop::Opaque => 1,
        crate::backdrop::Backdrop::Mica => 2,
        crate::backdrop::Backdrop::Acrylic => 3,
        crate::backdrop::Backdrop::Tabbed => 4,
    };
    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    let dark = i32::from(dark);
    // SAFETY: the borrowed window keeps HWND live. Both attributes take one 32-bit value.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast(),
            4,
        );
        DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, (&raw const kind).cast(), 4).is_ok()
            && DwmExtendFrameIntoClientArea(hwnd, &margins).is_ok()
    }
}

/// Whether this process has administrator rights. Deprecated by Microsoft, but available
/// everywhere, and exactly the check of the original application.
pub fn is_user_admin() -> bool {
    // SAFETY: no parameters and no preconditions.
    unsafe { IsUserAnAdmin() }.as_bool()
}

/// The error with the number that Windows documents, instead of the one of COM.
fn system_error(error: windows::core::Error) -> io::Error {
    const WINDOWS_ERROR: i32 = 0x8007_0000_u32 as i32;
    let code = error.code().0;
    if code & !0xFFFF == WINDOWS_ERROR {
        io::Error::from_raw_os_error(code & 0xFFFF)
    } else {
        io::Error::other(error)
    }
}

/// The shell accepted the launch. Even without a process handle, the command may have run.
pub struct AdminProcess(Option<OwnedHandle>);

impl AdminProcess {
    pub fn wait(self) -> io::Result<u32> {
        let process = self
            .0
            .ok_or_else(|| io::Error::other("Windows returned no process handle"))?;
        let handle = HANDLE(process.as_raw_handle());
        let mut code = 0;
        // SAFETY: the owned process handle stays open for both calls.
        unsafe {
            if WaitForSingleObject(handle, INFINITE) != WAIT_OBJECT_0 {
                return Err(io::Error::last_os_error());
            }
            GetExitCodeProcess(handle, &mut code).map_err(system_error)?;
        }
        Ok(code)
    }
}

/// Setup needs the exit code and treats either failure as an error.
pub fn run_as_admin_and_wait(
    program: &Path,
    parameters: &str,
    directory: Option<&Path>,
) -> io::Result<u32> {
    run_as_admin(program, parameters, directory)?.wait()
}

/// Only a failed launch permits falling back to running the command here.
pub fn run_as_admin(
    program: &Path,
    parameters: &str,
    directory: Option<&Path>,
) -> io::Result<AdminProcess> {
    let program = HSTRING::from(program);
    let parameters = HSTRING::from(parameters);
    let directory = directory.map(HSTRING::from);
    let mut request = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(program.as_ptr()),
        lpParameters: PCWSTR(parameters.as_ptr()),
        lpDirectory: directory
            .as_ref()
            .map_or(PCWSTR::null(), |path| PCWSTR(path.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..SHELLEXECUTEINFOW::default()
    };
    // SAFETY: `cbSize` tells the size of the structure; its strings end with a zero and live
    // until the call returns.
    unsafe { ShellExecuteExW(&mut request) }.map_err(system_error)?;
    let handle = (!request.hProcess.is_invalid()).then(|| {
        // SAFETY: SEE_MASK_NOCLOSEPROCESS transfers this valid process handle to us.
        unsafe { OwnedHandle::from_raw_handle(request.hProcess.0) }
    });
    Ok(AdminProcess(handle))
}

/// From now on, libraries are only loaded from Windows' own folder.
pub fn load_libraries_only_from_system() {
    // SAFETY: no preconditions.
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
}

/// Deletes a file at the next restart. Needs administrator rights.
pub fn delete_at_restart(path: &Path) -> io::Result<()> {
    // SAFETY: the string ends with a zero; no target means deletion.
    unsafe { MoveFileExW(&HSTRING::from(path), None, MOVEFILE_DELAY_UNTIL_REBOOT) }
        .map_err(system_error)
}

/// Folders for all users.
#[derive(Clone, Copy)]
pub enum CommonFolder {
    ProgramFiles,
    StartMenu,
    Desktop,
}

pub fn common_folder(folder: CommonFolder) -> io::Result<PathBuf> {
    let id = match folder {
        CommonFolder::ProgramFiles => &FOLDERID_ProgramFiles,
        CommonFolder::StartMenu => &FOLDERID_CommonPrograms,
        CommonFolder::Desktop => &FOLDERID_PublicDesktop,
    };
    // SAFETY: the call returns a string that ends with a zero. It is copied before it is freed
    // with the function that the documentation names.
    unsafe {
        let text = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(system_error)?;
        let path = PathBuf::from(std::ffi::OsString::from_wide(text.as_wide()));
        CoTaskMemFree(Some(text.as_ptr().cast()));
        Ok(path)
    }
}

/// Uses COM on this thread as long as it lives.
struct Com {
    started: bool,
}

impl Com {
    fn start() -> Self {
        // SAFETY: no preconditions. An error means that the thread already uses COM in
        // another way, which also works here.
        let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        Self { started }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.started {
            // SAFETY: ends one successful start on this thread; `Com` stays on its thread
            // because it is only a local variable of the functions below.
            unsafe { CoUninitialize() };
        }
    }
}

/// Writes a `.lnk` file that starts `target`.
pub fn write_shortcut(path: &Path, target: &Path, description: &str) -> io::Result<()> {
    let _com = Com::start();
    let write = || {
        // SAFETY: methods of live objects, which are released before COM ends; the strings
        // end with a zero and live until each call returns.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(target))?;
            if let Some(folder) = target.parent() {
                link.SetWorkingDirectory(&HSTRING::from(folder))?;
            }
            link.SetDescription(&HSTRING::from(description))?;
            let file: IPersistFile = link.cast()?;
            file.Save(&HSTRING::from(path), true)
        }
    };
    write().map_err(system_error)
}

#[cfg(test)]
pub fn shortcut_target(path: &Path) -> io::Result<PathBuf> {
    use windows::Win32::{System::Com::STGM_READ, UI::Shell::SLGP_RAWPATH};
    let _com = Com::start();
    let mut buffer = [0; 1024];
    // SAFETY: as above; the buffer carries its length, and the file details are optional.
    unsafe {
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(system_error)?;
        let file: IPersistFile = link.cast().map_err(system_error)?;
        file.Load(&HSTRING::from(path), STGM_READ)
            .map_err(system_error)?;
        link.GetPath(&mut buffer, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .map_err(system_error)?;
    }
    let length = buffer.iter().position(|unit| *unit == 0).unwrap_or(0);
    Ok(PathBuf::from(std::ffi::OsString::from_wide(
        &buffer[..length],
    )))
}

/// Shows a message with a warning sign and waits until it is closed.
pub fn show_warning(title: &str, text: &str) {
    // Otherwise Windows enlarges a small picture of the box on scaled displays.
    // SAFETY: a constant of Windows; it affects only the windows of this thread.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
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
    fn a_started_process_may_have_no_result() {
        assert!(AdminProcess(None).wait().is_err());

        // Exercise the real wait without asking for elevation or starting the UI.
        use std::{
            os::windows::process::CommandExt,
            process::{Command, Stdio},
        };
        use windows::Win32::System::Threading::CREATE_NO_WINDOW;
        let child = Command::new(std::env::current_exe().expect("test binary"))
            .arg("--list")
            .stdout(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .expect("list tests");
        assert_eq!(
            AdminProcess(Some(child.into())).wait().expect("exit code"),
            0
        );
    }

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
