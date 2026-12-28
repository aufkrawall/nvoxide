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
    crate::win32::is_user_admin()
}

/// Relaunches the current executable with the same arguments via the UAC
/// elevation mechanism. Returns true when the elevated process was launched
/// (the caller should exit immediately), false when the user declined the
/// prompt or elevation failed (the caller should continue unelevated).
#[cfg(target_os = "windows")]
pub fn relaunch_elevated(arguments: &[String]) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    // The UAC broker launches the elevated process, so it does not inherit this
    // process's working directory. Pass it explicitly, otherwise relative
    // arguments (`nvoxide foo.nip`) resolve against the broker's
    // directory and the file is silently not found.
    let directory = std::env::current_dir().ok();
    crate::win32::run_as_admin(&exe, &quote_arguments(arguments), directory.as_deref())
}

/// Like `relaunch_elevated`, for commands without a window: waits for the result, so a script
/// finds exported files when this process ends. Returns whether the command succeeded, or
/// `None` if the elevated process was not started.
#[cfg(target_os = "windows")]
pub fn run_elevated(arguments: &[String]) -> Option<bool> {
    let exe = std::env::current_exe().ok()?;
    let directory = std::env::current_dir().ok();
    let arguments = quote_arguments(arguments);
    crate::win32::run_as_admin_and_wait(&exe, &arguments, directory.as_deref())
        .ok()
        .map(|code| code == 0)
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
