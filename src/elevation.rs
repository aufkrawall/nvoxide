//! Process elevation helpers.
//!
//! Driver 6xx silently rejects writes for legacy/compatibility setting ids
//! (Antialiasing/AO/SLI compat bits, rBAR options, …) from non-elevated
//! processes, masked as `NVAPI_SETTING_NOT_FOUND` (-137). The original WPF
//! application therefore requests administrator execution in its manifest;
//! this port reaches parity by relaunching itself elevated once at startup.
//! Declining the UAC prompt leaves the app running in a degraded mode where
//! those rows are dimmed and writes explain themselves.

/// Whether the current process runs with an administrator token.
#[cfg(target_os = "windows")]
pub fn is_elevated() -> bool {
    // IsUserAnAdmin is deprecated by Microsoft but still universally available
    // and exactly matches the check upstream's AdminHelper performs.
    unsafe { IsUserAnAdmin() != 0 }
}

/// Relaunches the current executable with the same arguments via the UAC
/// elevation mechanism. Returns true when the elevated process was launched
/// (the caller should exit immediately), false when the user declined the
/// prompt or elevation failed (the caller should continue unelevated).
#[cfg(target_os = "windows")]
pub fn relaunch_elevated(arguments: &[String]) -> bool {
    use std::os::windows::ffi::OsStrExt;

    const SW_SHOWNORMAL: i32 = 1;

    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let parameter_line = quote_arguments(arguments);
    let parameters: Vec<u16> = parameter_line
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // The UAC broker launches the elevated process, so it does not inherit this
    // process's working directory. Pass it explicitly, otherwise relative
    // arguments (`nvoxide foo.nip`) resolve against the broker's
    // directory and the file is silently not found.
    let directory: Option<Vec<u16>> = std::env::current_dir().ok().map(|dir| {
        dir.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    });
    let directory_ptr = directory
        .as_ref()
        .map_or(std::ptr::null(), |dir| dir.as_ptr());

    // ShellExecuteW returns a value > 32 on success; a cancelled UAC prompt
    // surfaces as SE_ERR_ACCESSDENIED (5).
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            parameters.as_ptr(),
            directory_ptr,
            SW_SHOWNORMAL,
        )
    };
    result > 32
}

/// Standard Windows command-line quoting (CommandLineToArgvW rules).
#[cfg(target_os = "windows")]
fn quote_arguments(arguments: &[String]) -> String {
    let mut line = String::new();
    for (index, argument) in arguments.iter().enumerate() {
        if index > 0 {
            line.push(' ');
        }
        if !argument.is_empty() && !argument.chars().any(|ch| ch.is_whitespace() || ch == '"') {
            line.push_str(argument);
            continue;
        }
        line.push('"');
        let mut backslashes = 0usize;
        for character in argument.chars() {
            match character {
                '\\' => {
                    backslashes += 1;
                    line.push('\\');
                }
                '"' => {
                    line.push_str(&"\\".repeat(backslashes + 1));
                    line.push('"');
                    backslashes = 0;
                }
                _ => {
                    backslashes = 0;
                    line.push(character);
                }
            }
        }
        // Backslashes directly before the closing quote must be doubled.
        line.push_str(&"\\".repeat(backslashes));
        line.push('"');
    }
    line
}

#[cfg(not(target_os = "windows"))]
pub fn is_elevated() -> bool {
    // No elevation concept on non-Windows hosts (mock backend only); behave as
    // elevated so no settings get dimmed.
    true
}

#[cfg(not(target_os = "windows"))]
pub fn relaunch_elevated(_arguments: &[String]) -> bool {
    false
}

#[cfg(target_os = "windows")]
#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        hwnd: *mut std::ffi::c_void,
        verb: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show_flags: i32,
    ) -> isize;
    fn IsUserAnAdmin() -> i32;
}
