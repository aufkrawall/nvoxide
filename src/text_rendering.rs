//! ClearType text parameters for the egui style.
//!
//! The egui fork never reads system settings; it only takes plain values. This
//! module reads Windows ClearType and DirectWrite parameters or the Linux
//! Fontconfig stripe order. Unknown layouts fall back to grayscale.

use eframe::egui::epaint::{
    FontColorTransferFunction,
    text::{SubpixelMode, TextOptions},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextRendering {
    subpixel: SubpixelMode,
    gamma: f32,
    contrast: f32,
    grayscale_contrast: f32,
    cleartype_level: f32,
}

impl Default for TextRendering {
    /// DirectWrite's defaults, without sub-pixel rendering.
    fn default() -> Self {
        Self {
            subpixel: SubpixelMode::Off,
            gamma: 1.8,
            contrast: 0.5,
            grayscale_contrast: 1.0,
            cleartype_level: 1.0,
        }
    }
}

impl TextRendering {
    pub fn apply(&self, options: &mut TextOptions) {
        options.subpixel = self.subpixel;
        options.color_transfer_function = FontColorTransferFunction::AtBlend;
        options.text_gamma = self.gamma;
        options.text_contrast = self.contrast;
        options.text_grayscale_contrast = self.grayscale_contrast;
        options.cleartype_level = self.cleartype_level;
    }

    #[cfg(target_os = "linux")]
    pub fn from_system() -> Self {
        // Applying a theme must not start another process on every style change.
        static ORDER: std::sync::OnceLock<SubpixelMode> = std::sync::OnceLock::new();
        let subpixel = *ORDER.get_or_init(|| {
            std::process::Command::new("fc-match")
                .args(["-f", "%{rgba}|%{antialias}", "sans-serif"])
                .output()
                .ok()
                .filter(|result| result.status.success())
                .map(|result| fontconfig_order(&String::from_utf8_lossy(&result.stdout)))
                .unwrap_or(SubpixelMode::Off)
        });
        Self {
            subpixel,
            ..Self::default()
        }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    pub fn from_system() -> Self {
        Self::default()
    }

    #[cfg(target_os = "windows")]
    pub fn from_system() -> Self {
        let mut result = Self::default();
        let Some(system) = crate::win32::text_parameters() else {
            return result;
        };
        result.gamma = system.gamma;
        result.contrast = system.contrast;
        result.cleartype_level = system.cleartype_level;
        if let Some(contrast) = system.grayscale_contrast {
            result.grayscale_contrast = contrast;
        }
        if crate::win32::uses_cleartype() {
            result.subpixel = subpixel_mode(system.pixel_geometry);
        }
        result
    }
}

#[cfg(any(test, target_os = "linux"))]
fn fontconfig_order(pattern: &str) -> SubpixelMode {
    let Some((order, antialias)) = pattern.trim().split_once('|') else {
        return SubpixelMode::Off;
    };
    if !antialias.is_empty() && !antialias.eq_ignore_ascii_case("true") {
        return SubpixelMode::Off;
    }
    match order {
        "1" | "rgb" => SubpixelMode::Rgb,
        "2" | "bgr" => SubpixelMode::Bgr,
        _ => SubpixelMode::Off,
    }
}

/// `DWRITE_PIXEL_GEOMETRY`: 0 = flat, 1 = RGB stripes, 2 = BGR stripes.
#[cfg(target_os = "windows")]
fn subpixel_mode(pixel_geometry: i32) -> SubpixelMode {
    match pixel_geometry {
        1 => SubpixelMode::Rgb,
        2 => SubpixelMode::Bgr,
        _ => SubpixelMode::Off,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fontconfig_requires_horizontal_stripes_and_enabled_antialiasing() {
        assert_eq!(fontconfig_order("1|True"), SubpixelMode::Rgb);
        assert_eq!(fontconfig_order("2|"), SubpixelMode::Bgr);
        for pattern in ["1|False", "|True", "3|True", "4|True", "5|True", ""] {
            assert_eq!(fontconfig_order(pattern), SubpixelMode::Off);
        }
    }

    #[test]
    fn default_is_grayscale_and_blends_like_directwrite() {
        let mut options = TextOptions::default();
        TextRendering::default().apply(&mut options);
        assert_eq!(options.subpixel, SubpixelMode::Off);
        assert_eq!(
            options.color_transfer_function,
            FontColorTransferFunction::AtBlend
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn only_striped_panels_get_subpixel_text() {
        assert_eq!(subpixel_mode(0), SubpixelMode::Off);
        assert_eq!(subpixel_mode(1), SubpixelMode::Rgb);
        assert_eq!(subpixel_mode(2), SubpixelMode::Bgr);
        assert_eq!(subpixel_mode(99), SubpixelMode::Off);
    }
}
