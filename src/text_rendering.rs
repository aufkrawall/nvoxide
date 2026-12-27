//! ClearType text parameters for the egui style.
//!
//! The egui fork never reads system settings; it only takes plain values. This
//! module reads them from Windows: whether the user has ClearType enabled, the
//! sub-pixel order, and DirectWrite's gamma and contrast. Everything falls back
//! to grayscale text, which is right on any display.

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

    #[cfg(not(target_os = "windows"))]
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
