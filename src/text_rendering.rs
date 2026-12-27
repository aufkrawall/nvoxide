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
        use windows::{
            Win32::{
                Graphics::DirectWrite::{
                    DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory,
                    IDWriteRenderingParams1,
                },
                UI::WindowsAndMessaging::{
                    FE_FONTSMOOTHINGCLEARTYPE, GetSystemMetrics, SM_REMOTESESSION,
                    SPI_GETFONTSMOOTHING, SPI_GETFONTSMOOTHINGTYPE,
                    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
                },
            },
            core::Interface,
        };

        let mut result = Self::default();
        let (mut smoothing, mut kind) = (0u32, 0u32);
        // SAFETY: both settings are 32-bit values that outlive the calls, and the
        // DirectWrite objects are reference counted and released on drop.
        unsafe {
            let flags = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
            let _ = SystemParametersInfoW(
                SPI_GETFONTSMOOTHING,
                0,
                Some((&raw mut smoothing).cast()),
                flags,
            );
            let _ = SystemParametersInfoW(
                SPI_GETFONTSMOOTHINGTYPE,
                0,
                Some((&raw mut kind).cast()),
                flags,
            );
            // Remote sessions rescale and recompress; color fringes only hurt there.
            let remote = GetSystemMetrics(SM_REMOTESESSION) != 0;
            let Ok(factory) = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED)
            else {
                return result;
            };
            let Ok(params) = factory.CreateRenderingParams() else {
                return result;
            };
            result.gamma = params.GetGamma();
            result.contrast = params.GetEnhancedContrast();
            result.cleartype_level = params.GetClearTypeLevel();
            if let Ok(params) = params.cast::<IDWriteRenderingParams1>() {
                result.grayscale_contrast = params.GetGrayscaleEnhancedContrast();
            }
            if smoothing != 0 && kind == FE_FONTSMOOTHINGCLEARTYPE && !remote {
                result.subpixel = subpixel_mode(params.GetPixelGeometry().0);
            }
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
