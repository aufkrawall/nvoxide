//! `.nip` file association (port of `Common/Helper/FileAssociationHelper.cs`).
//!
//! Registers the executable as the default handler for `.nip` under HKCU
//! (`Software\Classes`) like upstream, and notifies the shell. All calls are
//! optional at runtime: failures never block startup. The registration is only
//! rewritten when the current ProgID is missing, empty, or already ours — an
//! association owned by another application's ProgID is never taken over.

/// This application's ProgID, shared by the registry writer and the pure
/// decision core below.
///
/// Distinct from the original application's `nvidiaProfileInspector.nip`, so an
/// installed original keeps its file association.
#[cfg(target_os = "windows")]
const PROG_ID: &str = "nvoxide.nip";

/// What `register` may write given the current registry state. Pure decision
/// core so the gating is testable without a registry.
#[cfg(target_os = "windows")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegistrationAction {
    /// No current ProgID (key or value missing/empty): claim the association.
    Claim,
    /// Already ours: refresh the command/icon paths (the executable may have
    /// moved).
    Refresh,
    /// Leave everything untouched.
    Leave,
}

/// Decides what may be written from the currently registered values. A `.nip`
/// association owned by a foreign ProgID must never be stolen silently.
#[cfg(target_os = "windows")]
fn registration_action(
    current_prog_id: Option<&str>,
    registered_command: Option<&str>,
    registered_icon: Option<&str>,
    expected_command: &str,
    expected_icon: &str,
) -> RegistrationAction {
    let Some(prog_id) = current_prog_id.filter(|value| !value.is_empty()) else {
        return RegistrationAction::Claim;
    };
    if !prog_id.eq_ignore_ascii_case(PROG_ID) {
        return RegistrationAction::Leave;
    }
    let command_current =
        registered_command.is_some_and(|value| value.eq_ignore_ascii_case(expected_command));
    let icon_current =
        registered_icon.is_some_and(|value| value.eq_ignore_ascii_case(expected_icon));
    if command_current && icon_current {
        RegistrationAction::Leave
    } else {
        RegistrationAction::Refresh
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::path::PathBuf;
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE},
    };

    use super::{PROG_ID, RegistrationAction, registration_action};

    const EXTENSION: &str = ".nip";
    /// Key name written by the raw-string bug this build fixes; cleaned up on start.
    const LEGACY_BROKEN_PROG_ID: &str = "{PROG_ID}";
    const FILE_TYPE_DESCRIPTION: &str = "NVIDIA Profile Inspector Profile";

    fn open_command() -> String {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("nvoxide.exe"));
        format!("\"{}\" \"%1\"", exe.display())
    }

    fn icon_path() -> String {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("nvoxide.exe"));
        format!("\"{}\",0", exe.display())
    }

    /// `nvoxide.nip\shell\open\command` — built with `format!`;
    /// an earlier build used a raw string literal here and wrote the ProgID
    /// placeholder verbatim into the registry.
    pub(super) fn open_command_key() -> String {
        format!(r"{PROG_ID}\shell\open\command")
    }

    /// `nvoxide.nip\DefaultIcon`.
    pub(super) fn default_icon_key() -> String {
        format!(r"{PROG_ID}\DefaultIcon")
    }

    fn read_default(key: &RegKey, path: &str) -> Option<String> {
        key.open_subkey_with_flags(path, KEY_QUERY_VALUE)
            .ok()?
            .get_value::<String, _>("")
            .ok()
    }

    pub fn register() -> bool {
        let Ok(classes) = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(r"Software\Classes", KEY_SET_VALUE | KEY_QUERY_VALUE)
        else {
            return false;
        };

        // Earlier builds wrote the ProgID subkeys through raw string literals, so
        // they landed under a key literally named "{PROG_ID}". Remove that debris
        // once; it is unambiguous (no real ProgID contains braces) and it is this
        // application's own leftover.
        let _ = classes.delete_subkey_all(LEGACY_BROKEN_PROG_ID);

        // The decision core gates every write: a `.nip` association owned by
        // another application's ProgID is never taken over, and a fully current
        // registration is left (and notified) alone.
        let current_prog_id = classes
            .open_subkey_with_flags(EXTENSION, KEY_QUERY_VALUE)
            .ok()
            .and_then(|extension_key| extension_key.get_value::<String, _>("").ok());
        let action = registration_action(
            current_prog_id.as_deref(),
            read_default(&classes, &open_command_key()).as_deref(),
            read_default(&classes, &default_icon_key()).as_deref(),
            &open_command(),
            &icon_path(),
        );

        let write_flat_value = |key: &RegKey, sub: &str, value: &str| -> bool {
            key.create_subkey(sub)
                .ok()
                .and_then(|(created, _)| created.set_value("", &value).ok())
                .is_some()
        };

        match action {
            RegistrationAction::Leave => false,
            RegistrationAction::Refresh => {
                // Ours, but the executable path moved: rewrite only the
                // command/icon values that embed it.
                let command_ok = write_flat_value(&classes, &open_command_key(), &open_command());
                let icon_ok = write_flat_value(&classes, &default_icon_key(), &icon_path());
                command_ok && icon_ok
            }
            RegistrationAction::Claim => {
                let extension_ok = write_flat_value(&classes, EXTENSION, PROG_ID);
                let perceived_ok = {
                    if let Ok((extension_key, _)) =
                        classes.create_subkey_with_flags(EXTENSION, KEY_SET_VALUE)
                    {
                        extension_key
                            .set_value("PerceivedType", &"document".to_owned())
                            .is_ok()
                    } else {
                        false
                    }
                };
                let command_ok = write_flat_value(&classes, &open_command_key(), &open_command());
                let icon_ok = write_flat_value(&classes, &default_icon_key(), &icon_path());
                let friendly_ok = write_flat_value(&classes, PROG_ID, FILE_TYPE_DESCRIPTION);

                let _ = perceived_ok;
                extension_ok && command_ok && icon_ok && friendly_ok
            }
        }
    }

    /// Undoes `register` for this executable, for the uninstaller. A registration of
    /// another program, or of another copy of nvoxide, stays.
    pub fn unregister() -> bool {
        let Ok(classes) = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(r"Software\Classes", KEY_SET_VALUE | KEY_QUERY_VALUE)
        else {
            return false;
        };
        unregister_from(&classes, &open_command())
    }

    pub(super) fn unregister_from(classes: &RegKey, own_command: &str) -> bool {
        let registered = read_default(classes, &open_command_key());
        if !registered.is_some_and(|command| command.eq_ignore_ascii_case(own_command)) {
            return false;
        }
        if read_default(classes, EXTENSION).is_some_and(|id| id.eq_ignore_ascii_case(PROG_ID))
            && let Ok(extension) = classes.open_subkey_with_flags(EXTENSION, KEY_SET_VALUE)
        {
            let _ = extension.delete_value("");
        }
        classes.delete_subkey_all(PROG_ID).is_ok()
    }

    /// Tells the shell that a file association changed so Explorer refreshes the
    /// icon and the "Open with" entry without waiting for a restart.
    pub fn notify_shell_changed() {
        const SHCNE_ASSOCCHANGED: i32 = 0x0800_0000;
        const SHCNF_IDLIST: u32 = 0x0000;
        unsafe {
            SHChangeNotify(
                SHCNE_ASSOCCHANGED,
                SHCNF_IDLIST,
                std::ptr::null(),
                std::ptr::null(),
            );
        }
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHChangeNotify(
            event_id: i32,
            flags: u32,
            item1: *const std::ffi::c_void,
            item2: *const std::ffi::c_void,
        );
    }
}

#[cfg(target_os = "windows")]
pub use imp::{notify_shell_changed, register, unregister};

#[cfg(not(target_os = "windows"))]
mod imp {
    /// File associations are a Windows shell concept.
    pub fn register() -> bool {
        false
    }
    pub fn unregister() -> bool {
        false
    }
    pub fn notify_shell_changed() {}
}

#[cfg(not(target_os = "windows"))]
pub use imp::{notify_shell_changed, register, unregister};

#[cfg(test)]
mod tests {
    /// `register()` itself is deliberately not exercised here: it mutates
    /// HKCU and, under `cargo test`, `current_exe()` is the test binary — the
    /// suite must not make that the machine's `.nip` handler. The defect this
    /// guards against was purely in how the subkey paths were built.
    #[cfg(target_os = "windows")]
    #[test]
    fn prog_id_subkeys_are_interpolated_not_literal() {
        let command = super::imp::open_command_key();
        let icon = super::imp::default_icon_key();
        for key in [&command, &icon] {
            assert!(
                !key.contains('{'),
                "{key} still contains a literal placeholder"
            );
            assert!(key.starts_with("nvoxide.nip\\"), "unexpected key: {key}");
        }
        assert!(command.ends_with(r"shell\open\command"));
        assert!(icon.ends_with("DefaultIcon"));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn only_the_own_registration_is_removed() {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};

        let path = format!(r"Software\nvoxide-test-{}", std::process::id());
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let (classes, _) = user.create_subkey(&path).expect("test key");
        let set = |key: &str, value: &str| {
            let (key, _) = classes.create_subkey(key).expect("subkey");
            key.set_value("", &value).expect("value");
        };
        let default_of =
            |key: &str| -> Option<String> { classes.open_subkey(key).ok()?.get_value("").ok() };
        let command = super::imp::open_command_key();
        set(&command, "mine");
        set(".nip", "somebody.else");
        let other_copy = super::imp::unregister_from(&classes, "another copy");
        let kept = default_of(&command);
        let foreign = super::imp::unregister_from(&classes, "MINE");
        let foreign_extension = default_of(".nip");
        set(&command, "mine");
        set(".nip", super::PROG_ID);
        let own = super::imp::unregister_from(&classes, "mine");
        let (left_command, left_extension) = (default_of(&command), default_of(".nip"));
        user.delete_subkey_all(&path).expect("clean up");

        assert!(!other_copy);
        assert_eq!(kept.as_deref(), Some("mine"));
        assert!(foreign);
        assert_eq!(foreign_extension.as_deref(), Some("somebody.else"));
        assert!(own);
        assert_eq!((left_command, left_extension), (None, None));
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn registration_is_a_no_op_off_windows() {
        assert!(!super::register());
    }

    /// Pure gating core, exercised without touching the registry: a foreign
    /// ProgID must never be taken over, and our own registration is only
    /// rewritten when the executable path went stale.
    #[cfg(target_os = "windows")]
    #[test]
    fn registration_gating_never_takes_a_foreign_association() {
        use super::RegistrationAction::{Claim, Leave, Refresh};
        let command = r#""C:\app\nvoxide.exe" "%1""#;
        let icon = r#""C:\app\nvoxide.exe",0"#;

        // Missing or empty ProgID: the association is free to claim.
        assert_eq!(
            super::registration_action(None, None, None, command, icon),
            Claim
        );
        assert_eq!(
            super::registration_action(Some(""), None, None, command, icon),
            Claim
        );
        // Already ours and fully current: leave it (and the shell cache) alone.
        assert_eq!(
            super::registration_action(
                Some(super::PROG_ID),
                Some(command),
                Some(icon),
                command,
                icon
            ),
            Leave
        );
        // Ours but the executable moved: refresh the stale paths.
        assert_eq!(
            super::registration_action(
                Some(super::PROG_ID),
                Some(r#""C:\old\nvoxide.exe" "%1""#),
                Some(icon),
                command,
                icon,
            ),
            Refresh
        );
        // Missing subkeys under our own ProgID count as stale, not foreign.
        assert_eq!(
            super::registration_action(Some(super::PROG_ID), None, None, command, icon),
            Refresh
        );
        // Another application owns the association: hands off entirely.
        assert_eq!(
            super::registration_action(Some("OtherApp.nip"), Some("x"), Some("y"), command, icon),
            Leave
        );
        // The original Profile Inspector is such an application.
        assert_eq!(
            super::registration_action(
                Some("nvidiaProfileInspector.nip"),
                Some("x"),
                Some("y"),
                command,
                icon,
            ),
            Leave
        );
        // Case-insensitive ProgID comparison: ours either way.
        assert_eq!(
            super::registration_action(
                Some("NVOXIDE.NIP"),
                Some(command),
                Some(icon),
                command,
                icon,
            ),
            Leave
        );
    }
}
