//! Native backdrop policy for the inspector window.

use egui_winit::winit::window::Window;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Backdrop {
    Opaque,
    Mica,
    Acrylic,
    Tabbed,
}

impl Backdrop {
    pub fn from_setting(mode: &str, disabled: bool) -> Self {
        if disabled || mode.eq_ignore_ascii_case("Disabled") {
            Self::Opaque
        } else if mode.eq_ignore_ascii_case("MainWindow") {
            Self::Mica
        } else if mode.eq_ignore_ascii_case("Acrylic") {
            Self::Acrylic
        } else {
            // Upstream uses the tabbed material for Default and unknown values.
            Self::Tabbed
        }
    }

    pub fn requested(mode: &str, disabled: bool) -> Self {
        let selected = Self::from_setting(mode, disabled);
        #[cfg(windows)]
        if selected != Self::Opaque && !crate::win32::system_backdrop_available() {
            return Self::Opaque;
        }
        #[cfg(target_os = "linux")]
        if std::env::var_os("WAYLAND_DISPLAY").is_none()
            && std::env::var_os("WAYLAND_SOCKET").is_none()
        {
            return Self::Opaque;
        }
        selected
    }

    pub fn apply(self, window: &Window, dark: bool) -> bool {
        #[cfg(windows)]
        {
            crate::win32::apply_backdrop(window, self, dark)
        }
        #[cfg(not(windows))]
        {
            use egui_winit::winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
            let _ = dark;
            let wayland = window
                .window_handle()
                .is_ok_and(|handle| matches!(handle.as_raw(), RawWindowHandle::Wayland(_)));
            if wayland {
                window.set_blur(self != Self::Opaque);
            }
            wayland
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_settings_use_mica_alt() {
        let settings = crate::settings::UserSettings::default();
        let mode = Backdrop::from_setting(&settings.win11_backdrop_mode, false);
        assert_eq!(mode, Backdrop::Tabbed);
    }

    #[test]
    fn upstream_backdrop_names_and_command_line_override() {
        for (name, expected) in [
            ("Default", Backdrop::Tabbed),
            ("Tabbed", Backdrop::Tabbed),
            ("future value", Backdrop::Tabbed),
            ("mainwindow", Backdrop::Mica),
            ("ACRYLIC", Backdrop::Acrylic),
            ("Disabled", Backdrop::Opaque),
        ] {
            assert_eq!(Backdrop::from_setting(name, false), expected);
            assert_eq!(Backdrop::from_setting(name, true), Backdrop::Opaque);
        }
    }
}
