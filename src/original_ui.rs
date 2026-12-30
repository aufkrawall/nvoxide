// nvoxide presentation layer.
//
// This module owns the whole window composition: custom undecorated window
// chrome with the NVIDIA branding, the icon toolbar, the application chip
// strip, the search/filter row, the two-tone settings list, the description
// panel and the chip-styled footer. All driver/model behavior stays in
// InspectorApp (app.rs); this file deliberately only renders state and turns
// interactions into InspectorApp method calls / DriverCommands.
//
// NOTE: this file is `include!`d into `mod app` (see main.rs/build.rs), so the
// imports and names of app.rs are in scope here and must not be re-imported.

use std::sync::Arc;

use crate::icons;
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Id, Label, Margin, Pos2, Rect, Sense, Stroke,
    TextStyle, Ui, UiBuilder, Vec2,
};

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct NpiTheme {
    /// Near-black backdrop of the settings area.
    pub window_bg: Color32,
    /// Custom title bar band.
    pub titlebar_bg: Color32,
    /// Toolbar band.
    pub toolbar_bg: Color32,
    /// Footer band.
    pub footer_bg: Color32,
    /// Inputs, combos and chips.
    pub input_bg: Color32,
    pub input_bg_hover: Color32,
    pub input_bg_open: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    /// Hovered settings row.
    pub row_hover: Color32,
    /// Hovered entry of a popup, whose surface is too close to `row_hover`.
    pub popup_hover: Color32,
    /// Selected settings row / description panel / footer chips.
    pub panel_bg: Color32,
    /// Dropdown popup surface.
    pub popup_bg: Color32,
    /// Window chrome in light mode keeps a dark band so the NVIDIA branding
    /// stays consistent; `titlebar_text` is the readable color on that band.
    pub titlebar_text: Color32,
    /// Hover fill for the destructive close button (Windows convention).
    pub close_hover: Color32,
    pub text: Color32,
    pub text_strong: Color32,
    pub text_dim: Color32,
    pub green: Color32,
    pub green_dark: Color32,
    pub blue: Color32,
    pub gold: Color32,
    pub red: Color32,
}

impl NpiTheme {
    fn dark() -> Self {
        Self {
            window_bg: Color32::from_rgb(0x0F, 0x11, 0x15),
            titlebar_bg: Color32::from_rgb(0x19, 0x1D, 0x23),
            toolbar_bg: Color32::from_rgb(0x26, 0x2A, 0x33),
            footer_bg: Color32::from_rgb(0x1A, 0x1D, 0x24),
            input_bg: Color32::from_rgb(0x26, 0x2A, 0x33),
            input_bg_hover: Color32::from_rgb(0x2E, 0x33, 0x3D),
            input_bg_open: Color32::from_rgb(0x33, 0x39, 0x44),
            border: Color32::from_rgb(0x35, 0x3A, 0x45),
            border_strong: Color32::from_rgb(0x45, 0x4B, 0x58),
            row_hover: Color32::from_rgb(0x1B, 0x20, 0x28),
            popup_hover: Color32::from_rgb(0x0F, 0x12, 0x17),
            panel_bg: Color32::from_rgb(0x35, 0x3A, 0x45),
            popup_bg: Color32::from_rgb(0x1E, 0x23, 0x2B),
            titlebar_text: Color32::from_rgb(0xF0, 0xF2, 0xF5),
            close_hover: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            text: Color32::from_rgb(0xA8, 0xB1, 0xC2),
            text_strong: Color32::from_rgb(0xF0, 0xF2, 0xF5),
            text_dim: Color32::from_rgb(0x86, 0x8E, 0x9C),
            green: Color32::from_rgb(0x76, 0xB9, 0x00),
            green_dark: Color32::from_rgb(0x13, 0x1D, 0x05),
            blue: Color32::from_rgb(0x00, 0xA1, 0xFF),
            gold: Color32::from_rgb(0xF0, 0xA4, 0x11),
            red: Color32::from_rgb(0xE8, 0x60, 0x60),
        }
    }

    fn midnight() -> Self {
        Self {
            window_bg: Color32::from_rgb(0x0D, 0x10, 0x17),
            titlebar_bg: Color32::from_rgb(0x12, 0x16, 0x20),
            toolbar_bg: Color32::from_rgb(0x1B, 0x21, 0x2E),
            footer_bg: Color32::from_rgb(0x11, 0x15, 0x1E),
            input_bg: Color32::from_rgb(0x1D, 0x24, 0x31),
            input_bg_hover: Color32::from_rgb(0x24, 0x2C, 0x3B),
            input_bg_open: Color32::from_rgb(0x29, 0x32, 0x42),
            border: Color32::from_rgb(0x2C, 0x35, 0x45),
            border_strong: Color32::from_rgb(0x3B, 0x46, 0x59),
            row_hover: Color32::from_rgb(0x17, 0x1D, 0x29),
            popup_hover: Color32::from_rgb(0x0B, 0x0F, 0x18),
            panel_bg: Color32::from_rgb(0x2C, 0x35, 0x45),
            popup_bg: Color32::from_rgb(0x18, 0x1E, 0x2A),
            titlebar_text: Color32::from_rgb(0xEC, 0xF0, 0xF7),
            close_hover: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            text: Color32::from_rgb(0xA3, 0xAF, 0xC5),
            text_strong: Color32::from_rgb(0xEC, 0xF0, 0xF7),
            text_dim: Color32::from_rgb(0x7E, 0x8A, 0xA0),
            green: Color32::from_rgb(0x76, 0xB9, 0x00),
            green_dark: Color32::from_rgb(0x12, 0x1C, 0x05),
            blue: Color32::from_rgb(0x33, 0xA6, 0xFF),
            gold: Color32::from_rgb(0xF0, 0xA4, 0x11),
            red: Color32::from_rgb(0xE8, 0x60, 0x60),
        }
    }

    fn slate_light() -> Self {
        Self {
            window_bg: Color32::from_rgb(0xF2, 0xF4, 0xF8),
            titlebar_bg: Color32::from_rgb(0x2C, 0x33, 0x40),
            toolbar_bg: Color32::from_rgb(0xE4, 0xE8, 0xEF),
            footer_bg: Color32::from_rgb(0xE8, 0xEB, 0xF1),
            input_bg: Color32::WHITE,
            input_bg_hover: Color32::from_rgb(0xF6, 0xF7, 0xFA),
            input_bg_open: Color32::from_rgb(0xEC, 0xEF, 0xF4),
            border: Color32::from_rgb(0xC3, 0xC9, 0xD4),
            border_strong: Color32::from_rgb(0x9A, 0xA3, 0xB2),
            row_hover: Color32::from_rgb(0xE5, 0xE9, 0xF0),
            popup_hover: Color32::from_rgb(0xD6, 0xDD, 0xE7),
            panel_bg: Color32::from_rgb(0xDF, 0xE4, 0xEC),
            popup_bg: Color32::WHITE,
            titlebar_text: Color32::from_rgb(0xF2, 0xF4, 0xF8),
            close_hover: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            text: Color32::from_rgb(0x44, 0x4D, 0x5C),
            text_strong: Color32::from_rgb(0x1A, 0x1F, 0x28),
            text_dim: Color32::from_rgb(0x62, 0x6B, 0x7B),
            green: Color32::from_rgb(0x5E, 0x94, 0x00),
            green_dark: Color32::from_rgb(0x22, 0x2B, 0x0A),
            blue: Color32::from_rgb(0x0A, 0x84, 0xD6),
            gold: Color32::from_rgb(0xD9, 0x8E, 0x0A),
            red: Color32::from_rgb(0xC4, 0x3E, 0x3E),
        }
    }

    fn clean_white() -> Self {
        Self {
            window_bg: Color32::from_rgb(0xF7, 0xF8, 0xFA),
            titlebar_bg: Color32::from_rgb(0x21, 0x25, 0x2C),
            toolbar_bg: Color32::from_rgb(0xEC, 0xEE, 0xF2),
            footer_bg: Color32::from_rgb(0xF0, 0xF1, 0xF5),
            input_bg: Color32::WHITE,
            input_bg_hover: Color32::from_rgb(0xF8, 0xF9, 0xFB),
            input_bg_open: Color32::from_rgb(0xEF, 0xF1, 0xF5),
            border: Color32::from_rgb(0xD0, 0xD5, 0xDD),
            border_strong: Color32::from_rgb(0xA8, 0xB0, 0xBD),
            row_hover: Color32::from_rgb(0xEA, 0xED, 0xF2),
            popup_hover: Color32::from_rgb(0xDB, 0xE0, 0xE8),
            panel_bg: Color32::from_rgb(0xE4, 0xE7, 0xED),
            popup_bg: Color32::WHITE,
            titlebar_text: Color32::from_rgb(0xF7, 0xF8, 0xFA),
            close_hover: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            text: Color32::from_rgb(0x3C, 0x44, 0x52),
            text_strong: Color32::from_rgb(0x15, 0x19, 0x20),
            text_dim: Color32::from_rgb(0x66, 0x6E, 0x7C),
            green: Color32::from_rgb(0x5E, 0x94, 0x00),
            green_dark: Color32::from_rgb(0x1F, 0x28, 0x08),
            blue: Color32::from_rgb(0x0A, 0x84, 0xD6),
            gold: Color32::from_rgb(0xD9, 0x8E, 0x0A),
            red: Color32::from_rgb(0xC4, 0x3E, 0x3E),
        }
    }

    pub(crate) fn by_name(name: &str) -> Self {
        match name {
            "MidnightTheme.xaml" => Self::midnight(),
            "SlateLightTheme.xaml" => Self::slate_light(),
            "CleanWhiteTheme.xaml" => Self::clean_white(),
            _ => Self::dark(),
        }
    }

    fn is_dark(&self) -> bool {
        self.window_bg.r() < 128
    }
}

/// Display density, mirroring upstream's `ThemeManager.ApplyDensity`:
/// Compact halves the list/group paddings relative to Modern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Density {
    Modern,
    Compact,
}

impl Density {
    pub(crate) fn from_settings(raw: &str) -> Self {
        if crate::settings::DisplayDensity::parse(raw).is_compact() {
            Self::Compact
        } else {
            Self::Modern
        }
    }

    /// Convenience: density for the currently persisted settings.
    pub(crate) fn current() -> Self {
        // `apply_upstream_theme_by_name` reloads from disk for the same
        // reason: settings are the single source of truth and callers that
        // already hold them use `apply_upstream_theme` instead.
        Self::from_settings(&crate::settings::UserSettings::load().display_density)
    }

    pub(crate) fn is_compact(self) -> bool {
        matches!(self, Self::Compact)
    }

    /// Row height of the virtualized settings list.
    pub(crate) fn row_height(self) -> f32 {
        match self {
            Self::Modern => 30.0,
            Self::Compact => 26.0,
        }
    }

    /// Group header height in the virtualized settings list.
    pub(crate) fn header_height(self) -> f32 {
        match self {
            Self::Modern => 30.0,
            Self::Compact => 24.0,
        }
    }

    /// Body text size of setting rows.
    pub(crate) fn row_font(self) -> f32 {
        match self {
            Self::Modern => 14.5,
            Self::Compact => 13.0,
        }
    }

    /// Hex column text size of setting rows.
    pub(crate) fn hex_font(self) -> f32 {
        match self {
            Self::Modern => 13.5,
            Self::Compact => 12.5,
        }
    }

    /// Toolbar band height.
    pub(crate) fn toolbar_height(self) -> f32 {
        match self {
            Self::Modern => 46.0,
            Self::Compact => 38.0,
        }
    }

    /// Search row height.
    pub(crate) fn search_height(self) -> f32 {
        match self {
            Self::Modern => 50.0,
            Self::Compact => 42.0,
        }
    }

    /// Application chip height.
    pub(crate) fn chip_height(self) -> f32 {
        match self {
            Self::Modern => 30.0,
            Self::Compact => 24.0,
        }
    }
}

/// Applies a named theme plus the persisted display density to the whole egui
/// style: widget visuals, spacing and the text styles used throughout the
/// presentation layer.
pub(crate) fn apply_upstream_theme_by_name(ctx: egui::Context, theme: &str) {
    apply_upstream_theme(ctx, theme, Density::current());
}

/// For small windows without the user's settings: the theme that Windows uses. `applied`
/// remembers it between frames.
pub(crate) fn follow_system_theme(
    ctx: &egui::Context,
    applied: &mut Option<egui::Theme>,
) -> NpiTheme {
    let wanted = ctx.system_theme().unwrap_or(egui::Theme::Dark);
    let name = match wanted {
        egui::Theme::Dark => "DarkTheme.xaml",
        egui::Theme::Light => "CleanWhiteTheme.xaml",
    };
    if *applied != Some(wanted) {
        apply_upstream_theme(ctx.clone(), name, Density::Modern);
        *applied = Some(wanted);
    }
    NpiTheme::by_name(name)
}

/// Same as `apply_upstream_theme_by_name` but with an explicit density, used
/// when the caller already holds the settings (avoids re-reading the file).
pub(crate) fn apply_upstream_theme(ctx: egui::Context, theme: &str, density: Density) {
    let theme = NpiTheme::by_name(theme);
    install_fonts(&ctx);

    let mut style = (*ctx.global_style()).clone();
    let visuals = &mut style.visuals;
    // Start from egui's matching base, so everything not set below fits the theme.
    *visuals = if theme.is_dark() {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = theme.window_bg;
    visuals.window_fill = theme.popup_bg;
    visuals.extreme_bg_color = theme.input_bg;
    visuals.faint_bg_color = theme.toolbar_bg;
    visuals.selection.bg_fill = theme.green.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0, theme.green);
    visuals.hyperlink_color = theme.blue;
    visuals.override_text_color = Some(theme.text);
    visuals.window_stroke = Stroke::new(1.0, theme.border);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.widgets.noninteractive.bg_fill = theme.toolbar_bg;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme.text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, theme.border);
    visuals.widgets.inactive.bg_fill = theme.input_bg;
    visuals.widgets.inactive.weak_bg_fill = theme.input_bg;
    // The color of scroll bars; text has its own, see `override_text_color`.
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, theme.text_dim);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme.border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
    visuals.widgets.hovered.bg_fill = theme.input_bg_hover;
    visuals.widgets.hovered.weak_bg_fill = theme.input_bg_hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, theme.text_strong);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, theme.border_strong);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
    visuals.widgets.active.bg_fill = theme.input_bg_open;
    visuals.widgets.active.weak_bg_fill = theme.input_bg_open;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, theme.text_strong);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);
    visuals.widgets.open.bg_fill = theme.input_bg_open;
    // Also the title bar of dialogs.
    visuals.widgets.open.weak_bg_fill = theme.input_bg_open;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, theme.text_strong);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);
    visuals.text_cursor.stroke.color = theme.text_strong;

    style.spacing.item_spacing = if density.is_compact() {
        Vec2::new(4.0, 2.0)
    } else {
        Vec2::new(6.0, 4.0)
    };
    style.spacing.button_padding = if density.is_compact() {
        Vec2::new(8.0, 3.0)
    } else {
        Vec2::new(10.0, 5.0)
    };
    style.spacing.interact_size.y = if density.is_compact() { 22.0 } else { 26.0 };
    style.spacing.menu_margin = Margin {
        left: 6,
        right: 6,
        top: 6,
        bottom: 6,
    };
    style.spacing.menu_spacing = if density.is_compact() { 1.0 } else { 2.0 };
    style.spacing.scroll.bar_inner_margin = 4.0;
    // Keeps the scrollbar clear of the window-edge resize zone, so dragging it
    // never starts a window resize.
    style.spacing.scroll.bar_outer_margin = 9.0;
    // Always visible and beside the content: entries do not react to the pointer on the bar.
    style.spacing.scroll.floating = false;
    style.spacing.scroll.bar_width = 12.0;
    style.spacing.scroll.handle_min_length = 32.0;
    // No shading where the content goes on.
    style.spacing.scroll.fade.strength = 0.0;

    style.text_styles = std::collections::BTreeMap::from([
        (
            TextStyle::Body,
            FontId::new(14.0, egui::FontFamily::Proportional),
        ),
        (
            TextStyle::Button,
            FontId::new(13.5, egui::FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(11.5, egui::FontFamily::Proportional),
        ),
        (
            TextStyle::Heading,
            FontId::new(17.0, egui::FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(12.5, egui::FontFamily::Monospace),
        ),
        (
            TextStyle::Name("Bold".into()),
            FontId::new(14.0, egui::FontFamily::Name("Bold".into())),
        ),
        (
            TextStyle::Name("BoldSmall".into()),
            FontId::new(12.0, egui::FontFamily::Name("Bold".into())),
        ),
        (
            TextStyle::Name("Title".into()),
            FontId::new(15.0, egui::FontFamily::Name("Bold".into())),
        ),
        (
            TextStyle::Name("BoldMono".into()),
            FontId::new(12.5, egui::FontFamily::Name("MonoBold".into())),
        ),
    ]);

    crate::text_rendering::TextRendering::from_system().apply(&mut style.visuals.text_options);

    // egui also sends the native window a theme command on its first frame.
    // A SystemDefault command would overwrite the backdrop tint set during creation.
    #[cfg(windows)]
    ctx.set_theme(if theme.is_dark() {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    // Keep both style slots populated for dialogs and system theme transitions.
    let style = Arc::new(style);
    ctx.set_style_of(egui::Theme::Dark, Arc::clone(&style));
    ctx.set_style_of(egui::Theme::Light, style);
}

/// Registers Segoe UI / Consolas when available (native Windows look) with the
/// egui defaults kept as glyph fallback (emoji, box drawing, ...).
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let families = [
        ("segoe_ui", "C:\\Windows\\Fonts\\segoeui.ttf"),
        ("segoe_ui_bold", "C:\\Windows\\Fonts\\segoeuib.ttf"),
        ("segoe_ui_semilight", "C:\\Windows\\Fonts\\segoeuisl.ttf"),
        ("consolas", "C:\\Windows\\Fonts\\consola.ttf"),
        ("consolas_bold", "C:\\Windows\\Fonts\\consolab.ttf"),
    ];
    for (name, path) in families {
        if fonts.font_data.contains_key(name) {
            continue;
        }
        if let Ok(data) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(egui::FontData::from_owned(data)));
        }
    }
    let has = |fonts: &egui::FontDefinitions, name: &str| fonts.font_data.contains_key(name);
    if has(&fonts, "segoe_ui") {
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".into());
    }
    if has(&fonts, "consolas") {
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".into());
    }
    if has(&fonts, "segoe_ui_bold") {
        let family = fonts
            .families
            .entry(egui::FontFamily::Name("Bold".into()))
            .or_default();
        family.push("segoe_ui_bold".into());
        family.push("segoe_ui".into());
    }
    if has(&fonts, "consolas_bold") {
        let family = fonts
            .families
            .entry(egui::FontFamily::Name("MonoBold".into()))
            .or_default();
        family.push("consolas_bold".into());
        family.push("consolas".into());
    }
    // Keep named styles readable when the Windows faces are unavailable.
    for (name, fallback) in [
        ("Bold", egui::FontFamily::Proportional),
        ("MonoBold", egui::FontFamily::Monospace),
    ] {
        let family = egui::FontFamily::Name(name.into());
        if !fonts.families.contains_key(&family) {
            fonts
                .families
                .insert(family, fonts.families[&fallback].clone());
        }
    }
    ctx.set_fonts(fonts);
}

// ---------------------------------------------------------------------------
// Embedded bitmap assets (generated by tools/make_icon.py)
// ---------------------------------------------------------------------------

/// Shows the description of a setting, but only over the setting column: over the value it
/// would cover the rows below while they are being edited.
fn setting_tooltip(ui: &Ui, row: Rect, name_boundary: f32, id: u32, text: &str) -> egui::Response {
    let area = row.with_max_x(name_boundary.min(row.right()));
    ui.interact(area, Id::unique(("setting-tooltip", id)), Sense::hover())
        .on_hover_text(text)
}

fn invalid_value_note(typed: &str) -> String {
    format!(
        "'{}' is not a valid value for this setting — Enter reverts, Escape cancels.",
        typed.trim()
    )
}

/// A turning arc that draws fewer frames than egui's spinner, which follows the display.
/// The processor has better things to do while the driver loads.
fn waiting_indicator(ui: &mut Ui, color: Color32) {
    const FRAME_TIME: std::time::Duration = std::time::Duration::from_millis(33);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    let start = ui.input(|input| input.time) as f32 * std::f32::consts::TAU;
    let points = (0..=24)
        .map(|step| start + step as f32 / 24.0 * std::f32::consts::PI * 1.5)
        .map(|angle| rect.center() + 7.5 * Vec2::angled(angle))
        .collect();
    ui.painter().line(points, Stroke::new(2.5, color));
    ui.ctx().request_repaint_after(FRAME_TIME);
}

/// The button stays gray after "Apply Changes", so it says where applied changes are undone.
const DISCARD_TOOLTIP: &str = "Discard the changes that are not applied yet.\n\nTo undo applied changes, use the arrow of the selected setting, or “Defaults” for the whole profile.";

/// The same in every theme, because the title bar with its globe is always dark.
const GLOBAL_PROFILE_BLUE: Color32 = Color32::from_rgb(0x3F, 0xA3, 0xF5);

/// Paints one of `crate::icons`.
type Icon = fn(&egui::Painter, Rect, Color32);

// ---------------------------------------------------------------------------
// App wrapper
// ---------------------------------------------------------------------------

pub struct OriginalInspectorApp {
    inner: InspectorApp,
    backdrop: crate::backdrop::Backdrop,
    /// Set only when startup negotiated a composited window. An opaque launch
    /// needs a new window before it can enable a backdrop.
    backdrop_dark: Option<bool>,
    /// (metadata generation the text was built for, the footer chip text).
    known_settings_cache: (Option<u64>, String),
    /// Text the free-form value editor started from, keyed by setting id.
    /// Snapshotted when editing begins (fresh buffer, another row, or the
    /// field regaining focus) — never per frame, or click-away would compare
    /// against the text being typed and silently discard it.
    free_edit_original: Option<(u32, String)>,
    /// The selected setting that the list has scrolled to, if that was necessary.
    revealed_setting: Option<u32>,
}

impl OriginalInspectorApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_forwarding(
        cc: &eframe::CreationContext<'_>,
        driver: DriverClient,
        startup_imports: Vec<PathBuf>,
        show_only_csn: bool,
        skip_scan: bool,
        mock: bool,
        forwarded: Option<std::sync::mpsc::Receiver<ForwardedPayload>>,
        startup_import_mode: Option<ImportMode>,
    ) -> Self {
        crate::startup_trace::mark("window created");
        let mut inner = InspectorApp::new_with_forwarding(
            cc,
            driver,
            startup_imports,
            show_only_csn,
            skip_scan,
            mock,
            forwarded,
            startup_import_mode,
        );
        crate::startup_trace::mark("application created");
        apply_upstream_theme_by_name(cc.egui_ctx.clone(), &inner.settings.theme);
        // Restore the persisted window geometry via viewport commands on the
        // first frame (eframe's own window persistence is disabled).
        if inner.settings.window_width > 200 && inner.settings.window_height > 200 {
            let maximized = inner
                .settings
                .window_state
                .eq_ignore_ascii_case("Maximized");
            inner.pending_geometry = Some((
                egui::Vec2::new(
                    inner.settings.window_left as f32,
                    inner.settings.window_top as f32,
                ),
                egui::Vec2::new(
                    inner.settings.window_width as f32,
                    inner.settings.window_height as f32,
                ),
                maximized,
            ));
        }
        // Debug/automation hook: start with the profile picker open.
        if std::env::var_os("NPI_DEBUG_OPEN_PICKER").is_some() {
            inner.profile_picker_open = true;
            inner.profile_pick_index = 0;
        }
        // Debug/automation hook: auto-select the first visible setting.
        if std::env::var_os("NPI_DEBUG_SELECT_FIRST").is_some() {
            inner.auto_select_first_setting = true;
        }
        Self {
            inner,
            known_settings_cache: (None, String::new()),
            free_edit_original: None,
            revealed_setting: None,
            backdrop: crate::backdrop::Backdrop::Opaque,
            backdrop_dark: None,
        }
    }

    fn theme(&self) -> NpiTheme {
        NpiTheme::by_name(&self.inner.settings.theme)
    }

    pub fn set_backdrop(
        &mut self,
        cc: &eframe::CreationContext<'_>,
        mode: crate::backdrop::Backdrop,
    ) {
        if mode == crate::backdrop::Backdrop::Opaque {
            crate::startup_trace::mark("opaque window requested");
            return;
        }
        let dark = self.theme().is_dark();
        if !cc.integration_info.transparent_surface {
            crate::startup_trace::mark("opaque fallback, no premultiplied surface");
        } else if cc
            .winit_window()
            .is_some_and(|window| mode.apply(window, dark))
        {
            self.backdrop = mode;
            self.backdrop_dark = Some(dark);
            crate::startup_trace::mark("backdrop active on premultiplied surface");
        } else {
            crate::startup_trace::mark("opaque fallback, backdrop unavailable");
        }
    }

    fn chrome_fill(&self, painter: &egui::Painter, rect: Rect, color: Color32, alpha: u8) {
        if self.backdrop != crate::backdrop::Backdrop::Opaque {
            painter.add(egui::Shape::Clear(rect));
            painter.rect_filled(rect, 0.0, color.gamma_multiply_u8(alpha));
        } else {
            painter.rect_filled(rect, 0.0, color);
        }
    }

    fn density(&self) -> Density {
        Density::from_settings(&self.inner.settings.display_density)
    }

    /// Re-applies theme + density after either changed, and persists.
    fn apply_appearance(&mut self, ctx: &egui::Context) {
        let density = Density::from_settings(&self.inner.settings.display_density);
        apply_upstream_theme(ctx.clone(), &self.inner.settings.theme, density);
        self.inner.dirty_settings = true;
    }
}

impl eframe::App for OriginalInspectorApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.backdrop == crate::backdrop::Backdrop::Opaque {
            self.theme().window_bg.to_normalized_gamma_f32()
        } else {
            [0.0; 4]
        }
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let dark = self.theme().is_dark();
        let mode = crate::backdrop::Backdrop::from_setting(
            &self.inner.settings.win11_backdrop_mode,
            false,
        );
        if let Some(previous_dark) = self.backdrop_dark
            && (previous_dark != dark || self.backdrop != mode)
            && let Some(window) = frame.winit_window()
        {
            if mode.apply(window, dark) {
                self.backdrop = mode;
                self.backdrop_dark = Some(dark);
            } else {
                self.backdrop = crate::backdrop::Backdrop::Opaque;
                self.backdrop_dark = None;
                crate::startup_trace::mark("opaque fallback after appearance change");
            }
        }
        self.inner.poll_later_starts(ctx);
    }

    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        crate::startup_trace::mark("first frame begins");
        self.inner.poll_driver(&ctx);
        self.inner.expire_outgoing(&ctx);
        self.inner.poll_update_check(&ctx);
        self.inner.handle_shortcuts(&ctx);
        self.inner.handle_window_edge_resize(&ctx);
        self.inner.capture_viewport_state(&ctx);
        self.show_upstream(&ctx, root);
        self.inner.show_resize_cursor(&ctx);
        crate::startup_trace::mark("first frame laid out");
        if self.inner.profile.is_some() {
            crate::startup_trace::mark("first frame with a profile laid out");
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(
            storage,
            PERSIST_KEY,
            &SessionState {
                dark_mode_hint: true,
            },
        );
        self.inner.persist_window_geometry();
    }

    /// Scroll positions and focus are session state; the persisted
    /// configuration lives in settings.xml like the original application.
    fn persist_egui_memory(&self) -> bool {
        false
    }
}

impl OriginalInspectorApp {
    fn show_upstream(&mut self, ctx: &egui::Context, root: &mut egui::Ui) {
        let theme = self.theme();
        self.inner.handle_dropped_files(ctx);

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(theme.window_bg))
            .show(root, |ui| {
                // Claims its strip at the window bottom first, so nothing above
                // can push it out of the window.
                self.footer(ui);
                self.title_bar(ui, ctx);
                self.elevation_banner(ui);
                self.action_strip(ui);
                // During a switch the previous profile stays visible here.
                let outgoing = self.inner.swap_outgoing();
                self.applications_strip(ui);
                self.search_strip(ui);
                // Upstream hides the description block entirely when there is
                // nothing to show, so the list gets the space back.
                let description = self.selected_description();
                if outgoing {
                    // Look unchanged, but take no edits.
                    ui.visuals_mut().disabled_alpha = 1.0;
                    ui.disable();
                }
                let description = description.map(|text| {
                    let height = self.description_height(ui, &text);
                    (text, height)
                });
                self.settings_area(ui, description.as_ref().map(|(_, height)| *height));
                if let Some((text, height)) = description {
                    self.description_pane(ui, text, height);
                }
                if outgoing {
                    self.inner.swap_outgoing();
                }
            });

        self.dialogs(ctx);
        if self.inner.dirty_settings {
            self.inner.save_settings();
        }
    }

    // ------------------------------------------------------------------
    // Title bar
    // ------------------------------------------------------------------

    fn title_bar(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let theme = self.theme();
        let height = 56.0;
        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), height),
            Sense::click_and_drag(),
        );
        let painter = &ui.painter_at(rect);
        // The title uses light text in all four themes, including on light Mica.
        self.chrome_fill(
            painter,
            rect,
            theme.titlebar_bg,
            if theme.is_dark() { 120 } else { 190 },
        );

        // Window dragging + double-click maximize on the empty title bar area.
        if resp.drag_started() && !self.inner.resize_active {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if resp.double_clicked() {
            self.toggle_maximized(ui);
        }

        let mut cursor = rect.left() + 16.0;

        // Application icon + product title.
        let size = Vec2::splat(30.0);
        let logo_rect =
            Rect::from_min_size(Pos2::new(cursor, rect.center().y - size.y / 2.0), size);
        icons::logo(ui.painter(), logo_rect);
        cursor = logo_rect.right() + 12.0;
        painter.text(
            Pos2::new(cursor, rect.center().y),
            Align2::LEFT_CENTER,
            "nvoxide",
            FontId::new(15.5, egui::FontFamily::Name("Bold".into())),
            theme.titlebar_text,
        );
        cursor += 120.0;

        // Center cluster: globe (jump to the global profile), profile picker,
        // add-app. Upstream hosts these in the title bar's centered content, so
        // they stay centered in the window at every width, maximized included.
        let right_reserved = 300.0;
        let side_btn = 32.0;
        let gap = 6.0;
        let left_limit = cursor + 8.0;
        let right_limit = rect.right() - right_reserved;
        let available = (right_limit - left_limit - side_btn * 2.0 - gap * 2.0).max(180.0);
        let combo_w = available.min(420.0);
        let cluster_w = side_btn * 2.0 + gap * 2.0 + combo_w;
        let cluster_x = (rect.center().x - cluster_w / 2.0)
            .max(left_limit)
            .min((right_limit - cluster_w).max(left_limit));

        let globe_rect = Rect::from_min_size(
            Pos2::new(cluster_x, rect.center().y - 16.0),
            Vec2::splat(side_btn),
        );
        let combo_rect = Rect::from_min_size(
            Pos2::new(globe_rect.right() + gap, rect.center().y - 19.0),
            Vec2::new(combo_w, 38.0),
        );
        let add_app_rect = Rect::from_min_size(
            Pos2::new(combo_rect.right() + gap, rect.center().y - 16.0),
            Vec2::splat(side_btn),
        );

        // Upstream's NavigateToGlobalCommand: always switches to the global /
        // base driver profile, whichever profile is selected right now.
        let globe_resp = title_icon_button(
            ui,
            globe_rect,
            rect,
            &theme,
            "Navigate to Global Profile",
            true,
        );
        if globe_resp.clicked() {
            self.inner.profile_picker_open = false;
            self.inner.select_global_profile();
        }
        icons::globe(
            ui.painter(),
            shrink_rect(globe_rect, 7.0),
            GLOBAL_PROFILE_BLUE,
        );

        self.profile_picker(ui, combo_rect, rect);

        // The global profile applies to every program and has no applications.
        let can_add_app = !self.inner.global_selected;
        let add_app_tooltip = if can_add_app {
            "Add application to this profile"
        } else {
            "Add application — not for the global profile, which applies to all programs"
        };
        if title_icon_button(ui, add_app_rect, rect, &theme, add_app_tooltip, can_add_app).clicked()
        {
            self.inner.new_application = NewApplication::default();
            self.inner.new_find_file.clear();
            self.inner.add_application_open = true;
            self.inner.dialog_focus_requested = true;
        }
        icons::add_application(
            ui.painter(),
            shrink_rect(add_app_rect, 7.0),
            if can_add_app {
                theme.titlebar_text
            } else {
                titlebar_tint(&theme, 0.35)
            },
        );

        // Right cluster: theme toggle, info, window controls.
        // The window controls fill the bar's height and end at the window edge,
        // so a maximized window has no dead gap at the top or right.
        let maximized = is_maximized(ui.ctx());
        let btn_w = 46.0;
        let control_rect = |index: f32| {
            Rect::from_min_size(
                Pos2::new(rect.right() - btn_w * (index + 1.0), rect.top()),
                Vec2::new(btn_w, height),
            )
        };
        let close_rect = control_rect(0.0);
        let max_rect = control_rect(1.0);
        let min_rect = control_rect(2.0);
        let mut x = min_rect.left();
        x -= 10.0 + side_btn;
        let info_rect =
            Rect::from_min_size(Pos2::new(x, rect.center().y - 16.0), Vec2::splat(side_btn));
        x -= 4.0 + side_btn;
        let theme_rect =
            Rect::from_min_size(Pos2::new(x, rect.center().y - 16.0), Vec2::splat(side_btn));

        if window_control(ui, min_rect, titlebar_tint(&theme, 0.16)).clicked {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        icons::minus(
            &ui.painter_at(min_rect),
            Rect::from_center_size(min_rect.center(), Vec2::new(15.0, 11.0)),
            theme.titlebar_text,
        );

        if window_control(ui, max_rect, titlebar_tint(&theme, 0.16)).clicked {
            self.toggle_maximized(ui);
        }
        let max_painter = &ui.painter_at(max_rect);
        let max_glyph = Rect::from_center_size(max_rect.center(), Vec2::splat(13.0));
        if maximized {
            icons::restore(max_painter, max_glyph, theme.titlebar_text);
        } else {
            icons::maximize(max_painter, max_glyph, theme.titlebar_text);
        }

        // Red like in other windows, because it ends the program.
        let close = window_control(ui, close_rect, theme.close_hover);
        if close.clicked {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let close_color = if close.lit {
            Color32::WHITE
        } else {
            theme.titlebar_text
        };
        icons::close_x(
            &ui.painter_at(close_rect),
            Rect::from_center_size(close_rect.center(), Vec2::splat(15.0)),
            close_color,
        );

        // Theme toggle: cycles all four themes in order; the About dialog lists
        // them all anyway, so the button, the dialog and persistence agree.
        let theme_resp = title_icon_button(
            ui,
            theme_rect,
            rect,
            &theme,
            "Cycle theme (all four in About)",
            true,
        );
        icons::half_circle(
            &ui.painter_at(theme_rect),
            Rect::from_center_size(theme_rect.center(), Vec2::splat(15.0)),
            theme.titlebar_text,
        );
        if theme_resp.clicked() {
            self.cycle_theme(ctx);
        }
        if theme_resp.secondary_clicked() {
            self.inner.about_open = true;
        }

        let update_available = self
            .inner
            .update_status
            .as_ref()
            .is_some_and(crate::updates::UpdateStatus::is_available);
        let (about_tooltip, about_color) = if update_available {
            ("About — a newer version is available", theme.gold)
        } else {
            ("About", theme.titlebar_text)
        };
        let info_resp = title_icon_button(ui, info_rect, rect, &theme, about_tooltip, true);
        icons::info(
            &ui.painter_at(info_rect),
            Rect::from_center_size(info_rect.center(), Vec2::splat(17.0)),
            about_color,
        );
        if info_resp.clicked() {
            self.inner.about_open = true;
        }
    }

    fn toggle_maximized(&mut self, ui: &Ui) {
        let ctx = ui.ctx();
        let maximized = ctx.input(|i| i.viewport().maximized).unwrap_or(false);
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }

    const THEME_ORDER: [&'static str; 4] = [
        "DarkTheme.xaml",
        "MidnightTheme.xaml",
        "SlateLightTheme.xaml",
        "CleanWhiteTheme.xaml",
    ];

    /// Cycles all four themes in order so the button, the About list and the
    /// persisted value always agree with each other.
    fn cycle_theme(&mut self, ctx: &egui::Context) {
        let position = Self::THEME_ORDER
            .iter()
            .position(|name| *name == self.inner.settings.theme)
            .unwrap_or(0);
        let next = Self::THEME_ORDER[(position + 1) % Self::THEME_ORDER.len()];
        self.inner.settings.theme = next.to_owned();
        self.apply_appearance(ctx);
    }

    // ------------------------------------------------------------------
    // Profile picker (searchable, virtualized)
    // ------------------------------------------------------------------

    fn profile_picker(&mut self, ui: &mut Ui, rect: Rect, bar: Rect) {
        let theme = self.theme();
        let hit = screen_edge_hit_rect(ui, rect, bar);
        let selected_text = if self.inner.selected_profile.is_empty() || self.inner.global_selected
        {
            GLOBAL_PROFILE_NAME.to_owned()
        } else {
            self.inner.selected_profile.clone()
        };

        let bg = if self.inner.profile_picker_open {
            theme.input_bg_open
        } else if ui.rect_contains_pointer(hit) {
            theme.input_bg_hover
        } else {
            theme.input_bg
        };
        let painter = &ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, bg);
        painter.rect_stroke(
            rect,
            8.0,
            Stroke::new(
                1.0,
                if self.inner.profile_picker_open {
                    theme.border_strong
                } else {
                    theme.border
                },
            ),
            egui::StrokeKind::Inside,
        );

        // Truncated selected text.
        let text_font = FontId::new(14.0, egui::FontFamily::Proportional);
        let has_star = !self.inner.global_selected && !self.inner.selected_profile.is_empty();
        let max_text_w = rect.width() - if has_star { 72.0 } else { 46.0 };
        let text = truncate_to_width(ui.painter(), &selected_text, text_font.clone(), max_text_w);
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            text_font,
            theme.text_strong,
        );
        let chev_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 20.0, rect.center().y),
            Vec2::splat(16.0),
        );
        icons::chevron_down(painter, chev_rect, theme.text_dim);

        let resp = ui.interact(hit, Id::unique("profile-picker-button"), Sense::click());
        if resp.clicked() {
            self.inner.profile_picker_open = !self.inner.profile_picker_open;
            if self.inner.profile_picker_open {
                self.inner.profile_search.clear();
                self.inner.profile_pick_index = 0;
                self.inner.profile_picker_list_query = None;
            }
        }
        // Star of the open profile; registered after the button to win the click.
        if has_star {
            let star_rect = Rect::from_center_size(
                Pos2::new(rect.right() - 44.0, rect.center().y),
                Vec2::splat(22.0),
            );
            let favorite = self.inner.profile_prefs.is_favorite(&selected_text);
            if favorite_star(
                ui,
                Id::unique("open-profile-favorite"),
                star_rect,
                &theme,
                favorite,
                true,
            ) {
                self.inner.toggle_favorite_profile(&selected_text);
            }
        }

        if !self.inner.profile_picker_open {
            return;
        }

        self.inner.ensure_games_search(ui.ctx());

        // (Re)build the entries only when the query, the filter or the profiles
        // change, and on opening. A star toggled in the open list leaves its row in
        // place, so rows never move under the pointer.
        let query = self.inner.profile_search.trim().to_lowercase();
        if self.inner.profile_picker_list_query.as_deref() != Some(query.as_str()) {
            self.inner.profile_picker_list = PickerList::build(
                &self.inner.profiles,
                &self.inner.profile_prefs,
                &self.inner.games,
                self.inner.modified_profiles.as_deref().unwrap_or_default(),
                &query,
            );
            self.inner.profile_picker_list_query = Some(query);
            self.inner.profile_pick_index = 0;
        }
        let list = std::mem::take(&mut self.inner.profile_picker_list);
        let entries = &list.entries;
        let filter = self.inner.profile_prefs.filter();
        let mut new_filter: Option<ProfileFilter> = None;
        let mut toggled: Option<String> = None;

        let area_id = Id::unique("profile-picker-popup");
        let popup_rect = Pos2::new(rect.left(), rect.bottom() + 4.0);
        let mut picked: Option<String> = None;
        let mut keep_open = true;

        let area_response = egui::Area::new(area_id)
            .order(egui::Order::Foreground)
            .fixed_pos(popup_rect)
            .show(ui.ctx(), |ui| {
                let frame = Frame::popup(ui.style())
                    .fill(theme.popup_bg)
                    .stroke(Stroke::new(1.0, theme.border))
                    .corner_radius(8.0)
                    .inner_margin(Margin {
                        left: 6,
                        right: 6,
                        top: 6,
                        bottom: 6,
                    });
                frame.show(ui, |ui| {
                    // Wide enough for the filters in one line.
                    ui.set_min_width(rect.width().max(440.0));

                    // Search field with auto focus on first frame.
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.inner.profile_search)
                            .hint_text(
                                egui::RichText::new("Search profiles…").color(theme.text_dim),
                            )
                            .desired_width(ui.available_width())
                            .frame(Frame::NONE),
                    );
                    if !response.has_focus() {
                        response.request_focus();
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        for (label, choice) in [
                            ("All profiles", ProfileFilter::All),
                            ("Favorites", ProfileFilter::Favorites),
                            ("Installed", ProfileFilter::Installed),
                            ("Modified", ProfileFilter::Modified),
                        ] {
                            if menu_item_selected(ui, &theme, label, filter == choice, 104.0) {
                                new_filter = Some(choice);
                            }
                        }
                    });
                    ui.add_space(4.0);

                    // Keyboard navigation while the popup is open. Arrow keys
                    // only act when the search field does NOT own them for
                    // caret movement would be redundant: single-line egui
                    // fields consume Left/Right but leave Up/Down alone, so
                    // check by key directly.
                    let mut jump_offset: Option<f32> = None;
                    let row_h = 28.0;
                    ui.input(|input| {
                        let count = entries.len();
                        if count == 0 {
                            return;
                        }
                        let before = self.inner.profile_pick_index;
                        if input.key_pressed(egui::Key::ArrowDown) {
                            self.inner.profile_pick_index =
                                (self.inner.profile_pick_index + 1).min(count - 1);
                        }
                        if input.key_pressed(egui::Key::ArrowUp) {
                            self.inner.profile_pick_index =
                                self.inner.profile_pick_index.saturating_sub(1);
                        }
                        if input.key_pressed(egui::Key::Home) {
                            self.inner.profile_pick_index = 0;
                        }
                        if input.key_pressed(egui::Key::End) {
                            self.inner.profile_pick_index = count - 1;
                        }
                        if input.key_pressed(egui::Key::PageDown) {
                            self.inner.profile_pick_index =
                                (self.inner.profile_pick_index + 10).min(count - 1);
                        }
                        if input.key_pressed(egui::Key::PageUp) {
                            self.inner.profile_pick_index =
                                self.inner.profile_pick_index.saturating_sub(10);
                        }
                        if self.inner.profile_pick_index != before {
                            jump_offset = Some(self.inner.profile_pick_index as f32 * row_h);
                        }
                        if input.key_pressed(egui::Key::Enter)
                            && let Some(entry) = entries.get(self.inner.profile_pick_index)
                        {
                            picked = Some(entry.name.clone());
                        }
                        if favorite_shortcut(input)
                            && let Some(entry) = entries.get(self.inner.profile_pick_index)
                        {
                            toggled = Some(entry.name.clone());
                        }
                    });

                    let viewport_h = 380.0;
                    let mut scroll = egui::ScrollArea::vertical()
                        .auto_shrink([false, true])
                        .max_height(viewport_h);
                    if let Some(offset) = jump_offset {
                        scroll = scroll.vertical_scroll_offset(
                            (offset - viewport_h / 2.0 + row_h / 2.0).max(0.0),
                        );
                    }
                    scroll.show_rows(ui, row_h, entries.len(), |ui, range| {
                        for index in range {
                            let Some(entry) = entries.get(index) else {
                                continue;
                            };
                            let is_selected = match entry.kind {
                                ProfileKind::Global => self.inner.global_selected,
                                _ => {
                                    !self.inner.global_selected
                                        && self.inner.selected_profile == entry.name
                                }
                            };
                            let (row_resp, star_clicked) = picker_row(
                                ui,
                                &theme,
                                entry,
                                row_h - 2.0,
                                is_selected,
                                index == self.inner.profile_pick_index,
                                self.inner.profile_prefs.is_favorite(&entry.name),
                                self.inner.games.launchers_of(&entry.name),
                                self.inner
                                    .modified_profiles
                                    .as_ref()
                                    .is_some_and(|names| names.contains(&entry.name)),
                            );
                            if list.dividers.contains(&index) {
                                ui.painter().hline(
                                    row_resp.rect.x_range(),
                                    row_resp.rect.top() - 1.0,
                                    Stroke::new(1.0, theme.border_strong),
                                );
                            }
                            // Hover only steals the keyboard selection when the
                            // mouse actually moved — a resting cursor must not
                            // overwrite arrow-key navigation every frame.
                            if hovers(ui, row_resp.rect) {
                                let pointer = ui.input(|input| input.pointer.hover_pos());
                                if pointer != self.inner.profile_picker_pointer {
                                    self.inner.profile_picker_pointer = pointer;
                                    self.inner.profile_pick_index = index;
                                }
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if star_clicked {
                                toggled = Some(entry.name.clone());
                            } else if row_resp.clicked() {
                                picked = Some(entry.name.clone());
                            }
                        }
                    });
                    let nothing_listed = self.inner.profile_search.trim().is_empty()
                        && entries
                            .iter()
                            .all(|entry| entry.kind == ProfileKind::Global);
                    if filter == ProfileFilter::Installed {
                        installed_games_note(ui, &theme, &self.inner.games, nothing_listed);
                    }
                    if nothing_listed {
                        let note = match filter {
                            ProfileFilter::Favorites => {
                                "No favorites yet — click the star next to a profile to add it."
                            }
                            ProfileFilter::Modified if self.inner.scan_in_progress => {
                                "Looking for modified profiles…"
                            }
                            ProfileFilter::Modified if self.inner.modified_profiles.is_none() => {
                                "Not searched yet — press Ctrl+R to look for modified profiles."
                            }
                            ProfileFilter::Modified => "No modified profiles.",
                            // Installed games have their own note.
                            ProfileFilter::All | ProfileFilter::Installed => "",
                        };
                        if !note.is_empty() {
                            ui.label(egui::RichText::new(note).color(theme.text_dim));
                        }
                    } else if entries.is_empty() {
                        ui.label(
                            egui::RichText::new(if filter != ProfileFilter::All {
                                "No match here — switch to All profiles to search everything."
                            } else {
                                "No matching profiles — clear the search to see all."
                            })
                            .color(theme.text_dim),
                        );
                    } else {
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "{} profile{} — ↑↓ navigate, Enter opens, Ctrl+D toggles favorite",
                                entries.len(),
                                if entries.len() == 1 { "" } else { "s" },
                            ))
                            .color(theme.text_dim)
                            .size(11.0),
                        );
                    }
                });
            });

        self.inner.profile_picker_list = list;
        if let Some(name) = toggled {
            self.inner.toggle_favorite_profile(&name);
        }
        if let Some(filter) = new_filter {
            self.inner.profile_prefs.set_filter(filter);
            self.inner.surface_save_error();
            self.inner.profile_picker_list_query = None;
        }

        // Reset the hover-memory so the next open starts neutral; the
        // search field keeps its focus behavior per open.
        if self.inner.profile_picker_open && self.inner.profile_picker_pointer.is_none() {
            self.inner.profile_picker_pointer = ui.input(|input| input.pointer.hover_pos());
        } else if !self.inner.profile_picker_open {
            self.inner.profile_picker_pointer = None;
        }

        // Close on outside click / Escape. The rect comes straight from the Area
        // response — reading it back by id used a key the Area never registers,
        // so the popup stayed open no matter where you clicked.
        if dropdown_should_close(ui.ctx(), area_response.response.rect, hit) {
            keep_open = false;
        }

        if let Some(name) = picked {
            self.inner.profile_picker_open = false;
            self.inner.select_profile(name);
        } else if !keep_open {
            self.inner.profile_picker_open = false;
        }
    }

    /// Persistent warning while running without administrator rights: the only
    /// visible trace used to be a one-time startup note plus dimmed rows, both
    /// easy to miss. Elevated is the normal upstream-matching mode.
    fn elevation_banner(&mut self, ui: &mut Ui) {
        if self.inner.elevated {
            return;
        }
        let theme = self.theme();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, 0.0, theme.gold.gamma_multiply(0.16));
        ui.painter().text(
            Pos2::new(rect.left() + 14.0, rect.center().y),
            Align2::LEFT_CENTER,
            "Running without administrator rights — compatibility settings (01) are read-only. Restart elevated to edit them.",
            FontId::new(12.5, egui::FontFamily::Proportional),
            theme.gold,
        );
    }

    // ------------------------------------------------------------------
    // Toolbar
    // ------------------------------------------------------------------

    fn action_strip(&mut self, ui: &mut Ui) {
        let theme = self.theme();
        let density = self.density();
        let (band_rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), density.toolbar_height()),
            Sense::hover(),
        );
        self.chrome_fill(ui.painter(), band_rect, theme.toolbar_bg, 184);

        let row_top = band_rect.top() + 6.0;
        let y_center = row_top + 17.0;

        // The buttons keep their look during a switch, but only act on an open
        // profile.
        let profile_open = self.inner.profile.is_some();
        let can_delete = self
            .inner
            .shown_profile()
            .map(|profile| !profile.summary.predefined)
            .unwrap_or(false);
        let selected_bit_editor = self
            .inner
            .selected_setting_id
            .and_then(|id| self.inner.bit_editor_for_id(id));
        let can_apply = !self.inner.edits.is_empty()
            && !self.inner.pending_apply
            && self.inner.profile.is_some();
        let can_discard = !self.inner.edits.is_empty() && !self.inner.pending_apply;

        let mut x = band_rect.left() + 10.0;
        // Below ~1100 pt width the left cluster becomes icon-only so the
        // right-aligned actions never collide with it.
        let compact = band_rect.width() < 1100.0;
        let label_of = |label: &'static str| if compact { "" } else { label };

        // Defaults menu.
        let resp = toolbar_button(
            ui,
            icons::restore_defaults,
            label_of("Defaults"),
            "Defaults — reset profiles to NVIDIA's defaults",
            true,
            x,
            y_center,
            &theme,
        );
        x = resp.rect.right() + 4.0;
        let mut defaults_open = self.inner.defaults_menu_open;
        if resp.clicked() {
            defaults_open = !defaults_open;
        }
        if defaults_open {
            let mut action: Option<u8> = None;
            let labels = [
                "Reset this profile to NVIDIA defaults",
                "Reset ALL profiles to NVIDIA defaults",
            ];
            let width = menu_width(ui, &labels);
            if let Some(area_rect) = dropdown(
                ui,
                Id::unique("defaults-menu"),
                resp.rect,
                width,
                &theme,
                |ui| {
                    if menu_item(ui, &theme, labels[0]) {
                        action = Some(0);
                    }
                    if menu_item(ui, &theme, labels[1]) {
                        action = Some(1);
                    }
                },
            ) && dropdown_should_close(ui.ctx(), area_rect, resp.rect)
            {
                defaults_open = false;
            }
            match action {
                Some(0) => {
                    let name = self.inner.selected_profile.clone();
                    self.inner
                        .confirmations
                        .push_back(Confirmation::RestoreProfile(name));
                    defaults_open = false;
                }
                Some(1) => {
                    self.inner.confirmations.push_back(Confirmation::RestoreAll);
                    defaults_open = false;
                }
                _ => {}
            }
        }
        self.inner.defaults_menu_open = defaults_open;

        let resp = toolbar_button(
            ui,
            icons::plus_box,
            "New",
            "New profile",
            true,
            x,
            y_center,
            &theme,
        );
        x = resp.rect.right() + 4.0;
        if resp.clicked() {
            self.inner.new_profile_name.clear();
            self.inner.create_profile_open = true;
            self.inner.dialog_focus_requested = true;
        }

        let delete_tooltip = if can_delete {
            "Delete this custom profile"
        } else {
            "Delete — only custom (non-predefined) profiles can be deleted"
        };
        let resp = toolbar_button(
            ui,
            icons::trash,
            "Delete",
            delete_tooltip,
            can_delete,
            x,
            y_center,
            &theme,
        );
        x = resp.rect.right() + 4.0;
        if resp.clicked() && profile_open {
            self.inner
                .confirmations
                .push_back(Confirmation::DeleteProfile(
                    self.inner.selected_profile.clone(),
                ));
        }

        let resp = toolbar_button(
            ui,
            icons::copy,
            label_of("Copy"),
            "Copy — custom settings of this profile to the clipboard",
            self.inner.shown_profile().is_some(),
            x,
            y_center,
            &theme,
        );
        x = resp.rect.right() + 4.0;
        if resp.clicked() && profile_open {
            ui.ctx().copy_text(self.inner.clipboard_summary());
            self.inner
                .show_snackbar("Settings copied to clipboard!", "Success");
        }

        let bit_tooltip = if selected_bit_editor.is_some() {
            "Bit Value Editor"
        } else {
            "Bit Value Editor — select a bitmask setting (compatibility bits, flags, …)"
        };
        let resp = toolbar_button(
            ui,
            icons::bits,
            label_of("Bit Editor"),
            bit_tooltip,
            selected_bit_editor.is_some(),
            x,
            y_center,
            &theme,
        );
        x = resp.rect.right() + 4.0;
        if resp.clicked() {
            // Re-clicking the button for the setting that is already being
            // edited keeps the dialog with its in-progress toggles instead of
            // replacing it with a fresh editor.
            let same_setting_open = self
                .inner
                .bit_editor
                .as_ref()
                .zip(selected_bit_editor.as_ref())
                .is_some_and(|(open, requested)| open.id == requested.id);
            if !same_setting_open {
                self.inner.bit_editor = selected_bit_editor;
            }
        }

        x += 10.0;
        separator(ui, x, y_center, &theme);
        x += 10.0;

        let resp = toolbar_button(
            ui,
            icons::export,
            label_of("Export"),
            "Export — current profile, customized profiles, NVIDIA text",
            true,
            x,
            y_center,
            &theme,
        );
        x = resp.rect.right() + 4.0;
        self.export_menu(ui, &theme, &resp);

        let resp = toolbar_button(
            ui,
            icons::import,
            label_of("Import"),
            "Import — .nip profiles or NVIDIA text (Replace/Merge)",
            true,
            x,
            y_center,
            &theme,
        );
        self.import_menu(ui, &theme, &resp);

        // Right-aligned cluster.
        let refresh_label = if self.inner.scan_in_progress {
            format!("Refreshing… {}%", self.inner.scan_progress)
        } else {
            "Refresh".to_owned()
        };
        let apply_label = if self.inner.edits.is_empty() {
            "Apply Changes".to_owned()
        } else {
            format!("Apply Changes ({})", self.inner.edits.len())
        };

        let mut x = band_rect.right() - 10.0;
        let apply_font = toolbar_font(can_apply);
        let apply_w = button_width(ui, &apply_label, &apply_font, &theme);
        x -= apply_w;
        let apply_tooltip = "Apply the staged changes (Ctrl+S)";
        let resp = toolbar_button_with_font(
            ui,
            icons::check,
            &apply_label,
            apply_tooltip,
            can_apply,
            x,
            y_center,
            &theme,
            apply_font,
        );
        if resp.clicked() {
            self.inner.apply_edits();
        }

        let discard_w = button_width(ui, "Discard", &toolbar_font(false), &theme);
        x -= discard_w + 4.0;
        let resp = toolbar_button(
            ui,
            icons::undo,
            "Discard",
            DISCARD_TOOLTIP,
            can_discard,
            x,
            y_center,
            &theme,
        );
        if resp.clicked() {
            self.inner.discard_edits();
        }

        let refresh_w = button_width(ui, &refresh_label, &toolbar_font(false), &theme);
        x -= refresh_w + 10.0;
        separator(ui, x + 5.0, y_center, &theme);
        let resp = toolbar_button(
            ui,
            icons::refresh,
            &refresh_label,
            "Rescan profiles and installed games (Ctrl+R)",
            !self.inner.scan_in_progress,
            x,
            y_center,
            &theme,
        );
        if resp.clicked() {
            self.inner.rescan();
        }
    }

    fn export_menu(&mut self, ui: &mut Ui, theme: &NpiTheme, resp: &egui::Response) {
        let mut open = self.inner.export_menu_open;
        if resp.clicked() {
            open = !open;
        }
        if open {
            let mut action: Option<u8> = None;
            let mut toggle_predefined = false;
            let labels = [
                "Export current profile…",
                "Export all customized profiles…",
                "Export all profiles (NVIDIA text format)…",
            ];
            let predefined = "Include NVIDIA predefined values (current profile)";
            let width = menu_width(ui, &labels).max(flyout_check_width(ui, predefined));
            if let Some(area_rect) = dropdown(
                ui,
                Id::unique("export-menu"),
                resp.rect,
                width,
                theme,
                |ui| {
                    if menu_item(ui, theme, labels[0]) {
                        action = Some(0);
                    }
                    if menu_item(ui, theme, labels[1]) {
                        action = Some(1);
                    }
                    if menu_item(ui, theme, labels[2]) {
                        action = Some(2);
                    }
                    menu_separator(ui, theme);
                    if flyout_check(
                        ui,
                        theme,
                        predefined,
                        self.inner.settings.export_include_predefined,
                    ) {
                        toggle_predefined = true;
                    }
                },
            ) && dropdown_should_close(ui.ctx(), area_rect, resp.rect)
            {
                open = false;
            }
            match action {
                Some(0) => {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("NVIDIA Profile Inspector Profiles", &["nip"])
                        .set_file_name(profile_export_file_name(&self.inner.selected_profile))
                        .save_file()
                    {
                        self.inner.export_current_profile(path);
                    }
                    open = false;
                }
                Some(1) => {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("NVIDIA Profile Inspector Profiles", &["nip"])
                        .set_file_name("nvoxide.nip")
                        .save_file()
                    {
                        self.inner.export_customized(path);
                    }
                    open = false;
                }
                Some(2) => {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("NVIDIA Text Files", &["txt"])
                        .set_file_name("nvidia_drs.txt")
                        .save_file()
                    {
                        self.inner
                            .driver
                            .send(DriverCommand::ExportNvidiaText(path));
                    }
                    open = false;
                }
                _ => {}
            }
            if toggle_predefined {
                let next = !self.inner.settings.export_include_predefined;
                self.inner.set_export_include_predefined(next);
            }
        }
        self.inner.export_menu_open = open;
    }

    fn import_menu(&mut self, ui: &mut Ui, theme: &NpiTheme, resp: &egui::Response) {
        let mut open = self.inner.import_menu_open;
        if resp.clicked() {
            open = !open;
        }
        if open {
            let mut action: Option<u8> = None;
            let mut mode_change: Option<ImportMode> = None;
            let labels = [
                "Import .nip profile(s)…",
                "Import all profiles (NVIDIA text format)…",
            ];
            let width = menu_width(ui, &labels);
            if let Some(area_rect) = dropdown(
                ui,
                Id::unique("import-menu"),
                resp.rect,
                width,
                theme,
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(".nip mode:")
                                .color(theme.text_dim)
                                .size(12.0),
                        );
                        if menu_item_selected(
                            ui,
                            theme,
                            "Replace",
                            matches!(self.inner.import_hint(), ImportMode::Replace),
                            84.0,
                        ) {
                            mode_change = Some(ImportMode::Replace);
                        }
                        if menu_item_selected(
                            ui,
                            theme,
                            "Merge",
                            matches!(self.inner.import_hint(), ImportMode::Merge),
                            76.0,
                        ) {
                            mode_change = Some(ImportMode::Merge);
                        }
                    });
                    menu_separator(ui, theme);
                    if menu_item(ui, theme, labels[0]) {
                        action = Some(0);
                    }
                    if menu_item(ui, theme, labels[1]) {
                        action = Some(1);
                    }
                },
            ) && dropdown_should_close(ui.ctx(), area_rect, resp.rect)
            {
                open = false;
            }
            if let Some(mode) = mode_change {
                self.inner.set_import_preference(mode);
            }
            match action {
                Some(0) => {
                    if let Some(paths) = rfd::FileDialog::new()
                        .add_filter("NVIDIA Profile Inspector Profiles", &["nip"])
                        .pick_files()
                    {
                        self.inner.enqueue_import(paths);
                    }
                    open = false;
                }
                Some(1) => {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("NVIDIA Text Files", &["txt"])
                        .pick_file()
                    {
                        self.inner.reload_profile_after_done = true;
                        self.inner
                            .driver
                            .send(DriverCommand::ImportNvidiaText(path));
                    }
                    open = false;
                }
                _ => {}
            }
        }
        self.inner.import_menu_open = open;
    }

    // ------------------------------------------------------------------
    // Application chips
    // ------------------------------------------------------------------

    fn applications_strip(&mut self, ui: &mut Ui) {
        let theme = self.theme();
        if self.inner.profile.is_none() {
            return;
        }
        if self.inner.global_selected {
            ui.add_space(6.0);
            return;
        }
        // Only the application list is needed here. Cloning the whole ProfileData
        // would copy the entire settings map (thousands of entries, several heap
        // allocations each) on every single frame.
        let applications: Vec<crate::model::Application> = self
            .inner
            .profile
            .as_ref()
            .map(|profile| profile.applications.clone())
            .unwrap_or_default();
        if applications.is_empty() {
            ui.add_space(6.0);
            return;
        }

        let font = FontId::new(13.0, egui::FontFamily::Proportional);
        let density = self.density();
        let chip_h = density.chip_height();
        let row_pitch = chip_h + 6.0;
        let margin = 14.0;
        let add_w = 158.0;
        let total_width = ui.available_width();
        let right = total_width - margin;

        // Measure every chip first so the strip can wrap instead of silently
        // dropping applications that do not fit (upstream wraps and offers an
        // expand toggle).
        let labels: Vec<String> = applications
            .iter()
            .map(|application| {
                if application.file_in_folder.is_empty() {
                    application.name.clone()
                } else {
                    format!("{}  [{}]", application.name, application.file_in_folder)
                }
            })
            .collect();
        let widths: Vec<f32> = labels
            .iter()
            .map(|label| {
                let text_w = ui
                    .painter()
                    .layout_no_wrap(label.clone(), font.clone(), theme.text)
                    .size()
                    .x;
                (text_w + 48.0).min((right - margin - 20.0).max(120.0))
            })
            .collect();

        // Wrap into rows; the first row starts after the "Add Application" chip.
        let toggle_w = 74.0;
        let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
        let mut x = margin + add_w + 22.0;
        for (index, width) in widths.iter().enumerate() {
            if x + width > right && !rows.last().map(Vec::is_empty).unwrap_or(true) {
                rows.push(Vec::new());
                x = margin;
            }
            rows.last_mut().expect("row exists").push(index);
            x += width + 8.0;
        }
        let has_overflow = rows.len() > 1;
        let expanded = self.inner.applications_expanded && has_overflow;
        let visible_rows = if expanded { rows.len() } else { 1 };

        // A collapsed strip must leave room for the expand toggle on row one.
        let mut first_row = rows[0].clone();
        if has_overflow && !expanded {
            let mut used = margin + add_w + 22.0;
            let limit = right - toggle_w - 8.0;
            first_row.retain(|index| {
                let fits = used + widths[*index] <= limit;
                if fits {
                    used += widths[*index] + 8.0;
                }
                fits
            });
        }

        let height = visible_rows as f32 * row_pitch + 8.0;
        let (strip_rect, _) =
            ui.allocate_exact_size(Vec2::new(total_width, height), Sense::hover());
        let mut cy = strip_rect.top() + 4.0 + chip_h / 2.0;

        // "+ Add Application" outline chip.
        let add_rect = Rect::from_min_size(
            Pos2::new(strip_rect.left() + margin, cy - chip_h / 2.0),
            Vec2::new(add_w, chip_h),
        );
        let add_resp = ui.interact(add_rect, Id::unique("add-application-chip"), Sense::click());
        let hover = hovers(ui, add_rect);
        ui.painter().rect_filled(
            add_rect,
            15.0,
            if hover {
                theme.green_dark
            } else {
                Color32::TRANSPARENT
            },
        );
        ui.painter().rect_stroke(
            add_rect,
            15.0,
            Stroke::new(1.4, theme.green),
            egui::StrokeKind::Inside,
        );
        let plus_rect =
            Rect::from_center_size(Pos2::new(add_rect.left() + 17.0, cy), Vec2::splat(15.0));
        icons::plus_box(ui.painter(), plus_rect, theme.green);
        ui.painter().text(
            Pos2::new(add_rect.left() + 31.0, cy),
            Align2::LEFT_CENTER,
            "Add Application",
            font.clone(),
            theme.green,
        );
        if add_resp.clicked() {
            self.inner.new_application = NewApplication::default();
            self.inner.new_find_file.clear();
            self.inner.add_application_open = true;
            self.inner.dialog_focus_requested = true;
        }
        ui.painter()
            .circle_filled(Pos2::new(add_rect.right() + 12.0, cy), 1.4, theme.text_dim);

        let mut remove = None;
        let mut hidden = 0usize;
        for (row_index, row) in rows.iter().enumerate() {
            if !expanded && row_index > 0 {
                hidden += row.len();
                continue;
            }
            let row_items: &[usize] = if row_index == 0 && !expanded {
                &first_row
            } else {
                row
            };
            if row_index == 0 && !expanded {
                hidden += rows[0].len() - first_row.len();
            }
            let mut x = if row_index == 0 {
                add_rect.right() + 22.0
            } else {
                strip_rect.left() + margin
            };
            for index in row_items {
                let application = &applications[*index];
                let label = &labels[*index];
                let chip_w = widths[*index];
                let chip_rect =
                    Rect::from_min_size(Pos2::new(x, cy - chip_h / 2.0), Vec2::new(chip_w, chip_h));
                // Only the × affordance removes; the chip body just selects.
                // Whole-chip deletion made removals far too easy to trigger.
                let remove_rect = Rect::from_center_size(
                    Pos2::new(chip_rect.right() - 14.0, cy),
                    Vec2::splat(18.0),
                );
                let mut details = if application.friendly_name.is_empty() {
                    application.name.clone()
                } else {
                    format!("{} ({})", application.friendly_name, application.name)
                };
                if !application.file_in_folder.is_empty() {
                    details.push_str(&format!("\nFindFile: {}", application.file_in_folder));
                }
                if !application.launcher.is_empty() {
                    details.push_str(&format!("\nLauncher: {}", application.launcher));
                }
                let chip_resp = ui
                    .interact(
                        chip_rect,
                        // Same-named applications occur across profiles; the
                        // index keeps the widget ids unique.
                        Id::unique(("app-chip", *index)),
                        Sense::hover(),
                    )
                    .on_hover_text(format!("{details}\n\nClick × to remove from profile"));
                let hover = hovers(ui, chip_rect);
                ui.painter().rect_filled(
                    chip_rect,
                    15.0,
                    if hover {
                        theme.input_bg_hover
                    } else {
                        theme.input_bg
                    },
                );
                let icon_rect = Rect::from_center_size(
                    Pos2::new(chip_rect.left() + 17.0, cy),
                    Vec2::splat(16.0),
                );
                icons::invader(ui.painter(), icon_rect, theme.green);
                ui.painter().text(
                    Pos2::new(chip_rect.left() + 30.0, cy),
                    Align2::LEFT_CENTER,
                    truncate_to_width(ui.painter(), label, font.clone(), chip_w - 56.0),
                    font.clone(),
                    theme.text_strong,
                );
                let remove_hover = hovers(ui, remove_rect);
                if hover || remove_hover {
                    if remove_hover {
                        ui.painter().circle_filled(
                            remove_rect.center(),
                            9.0,
                            theme.red.gamma_multiply(0.25),
                        );
                    }
                    icons::close_x(
                        ui.painter(),
                        shrink_rect(remove_rect, 4.0),
                        if remove_hover {
                            theme.red
                        } else {
                            theme.text_dim
                        },
                    );
                }
                let remove_resp = ui
                    .interact(
                        remove_rect,
                        Id::unique(("app-remove", *index)),
                        Sense::click(),
                    )
                    .on_hover_text(format!("Remove {details} from this profile"));
                if remove_resp.clicked() {
                    remove = Some(crate::programs::Program::of(application));
                }
                let _ = chip_resp;
                x += chip_w + 8.0;
            }
            cy += row_pitch;
        }

        // Expand / collapse toggle, upstream's ApplicationsExpandToggle.
        if has_overflow {
            let label = if expanded {
                "Show less".to_owned()
            } else {
                format!("+{hidden} more")
            };
            let toggle_rect = Rect::from_min_size(
                Pos2::new(
                    strip_rect.right() - margin - toggle_w,
                    strip_rect.top() + 4.0,
                ),
                Vec2::new(toggle_w, chip_h),
            );
            let hover = hovers(ui, toggle_rect);
            ui.painter().rect_filled(
                toggle_rect,
                15.0,
                if hover {
                    theme.input_bg_hover
                } else {
                    theme.input_bg
                },
            );
            ui.painter().text(
                toggle_rect.center(),
                Align2::CENTER_CENTER,
                &label,
                FontId::new(12.5, egui::FontFamily::Proportional),
                theme.text,
            );
            let resp = ui
                .interact(
                    toggle_rect,
                    Id::unique("applications-expand"),
                    Sense::click(),
                )
                .on_hover_text("Show all applications / collapse to a single row");
            if resp.clicked() {
                self.inner.applications_expanded = !self.inner.applications_expanded;
            }
        }

        if let Some(program) = remove {
            self.inner
                .confirmations
                .push_back(Confirmation::RemoveApplication {
                    profile: self.inner.selected_profile.clone(),
                    program,
                });
        }
        ui.add_space(4.0);
    }

    // ------------------------------------------------------------------
    // Search + group filter row
    // ------------------------------------------------------------------

    fn search_strip(&mut self, ui: &mut Ui) {
        let theme = self.theme();
        let density = self.density();
        let (row_rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), density.search_height()),
            Sense::hover(),
        );
        let margin = 14.0;
        let filter_w = 250.0f32.min(row_rect.width() * 0.3).max(180.0);
        let top = row_rect.top() + 6.0;
        let bottom = row_rect.bottom() - 6.0;
        let button = bottom - top;
        // Search | source-filter flyout | modified-only toggle | group filter,
        // mirroring upstream's filter row.
        let filter_rect = Rect::from_min_max(
            Pos2::new(row_rect.right() - margin - filter_w, top),
            Pos2::new(row_rect.right() - margin, bottom),
        );
        let modified_rect = Rect::from_min_max(
            Pos2::new(filter_rect.left() - 8.0 - button, top),
            Pos2::new(filter_rect.left() - 8.0, bottom),
        );
        let sources_rect = Rect::from_min_max(
            Pos2::new(modified_rect.left() - 6.0 - button, top),
            Pos2::new(modified_rect.left() - 6.0, bottom),
        );
        let search_rect = Rect::from_min_max(
            Pos2::new(row_rect.left() + margin, top),
            Pos2::new(
                (sources_rect.left() - 10.0).max(row_rect.left() + margin + 120.0),
                bottom,
            ),
        );

        // Result count: how many setting rows survive the current search /
        // filters, so an empty-looking list explains itself. Its width is
        // reserved BEFORE the field is placed: the field is narrowed and the
        // count painted to the right of it, so it never overlaps the typed
        // text or the clear button.
        let show_count = !self.inner.search.trim().is_empty() || self.inner.settings.modified_only;
        let mut count_w = 0.0;
        let count_text = if show_count {
            let visible_count = self.inner.layout_visible_ids().len();
            let text = if visible_count == 1 {
                "1 match".to_owned()
            } else {
                format!("{visible_count} matches")
            };
            count_w = ui
                .painter()
                .layout_no_wrap(
                    text.clone(),
                    FontId::new(12.0, egui::FontFamily::Proportional),
                    theme.text_dim,
                )
                .size()
                .x
                + 16.0;
            text
        } else {
            String::new()
        };
        let search_rect = Rect::from_min_max(
            Pos2::new(search_rect.left(), top),
            Pos2::new(
                (search_rect.right() - count_w).max(search_rect.left() + 120.0),
                bottom,
            ),
        );

        // Background and icon go down first: shapes are painted in call order, so
        // filling afterwards would hide the field's own text.
        let search_id = Id::unique("settings-search-field");
        let focused = ui.ctx().memory(|memory| memory.has_focus(search_id));
        let painter = &ui.painter_at(search_rect);
        painter.rect_filled(search_rect, 8.0, theme.input_bg);
        painter.rect_stroke(
            search_rect,
            8.0,
            Stroke::new(1.0, if focused { theme.green } else { theme.border }),
            egui::StrokeKind::Inside,
        );
        let icon_rect = Rect::from_center_size(
            Pos2::new(search_rect.left() + 20.0, search_rect.center().y),
            Vec2::splat(18.0),
        );
        icons::magnifier(
            painter,
            icon_rect,
            if focused {
                theme.text_strong
            } else {
                theme.text_dim
            },
        );
        let search_resp = {
            let edit = egui::TextEdit::singleline(&mut self.inner.search)
                .id(search_id)
                .hint_text(egui::RichText::new("Search settings…  (Ctrl+F)").color(theme.text_dim))
                .frame(Frame::NONE.inner_margin(Margin {
                    left: 36,
                    right: 10,
                    top: 0,
                    bottom: 0,
                }))
                .min_size(Vec2::new(0.0, search_rect.height()))
                .align(Align2::LEFT_CENTER);
            ui.place(search_rect, edit)
        };
        if !self.inner.search.is_empty() && clear_button(ui, search_rect, &theme) {
            self.inner.search.clear();
        }
        if show_count {
            ui.painter().text(
                Pos2::new(search_rect.right() + 8.0, search_rect.center().y),
                Align2::LEFT_CENTER,
                count_text,
                FontId::new(12.0, egui::FontFamily::Proportional),
                theme.text_dim,
            );
        }

        // Ctrl+F focuses the search field like upstream's FocusFilterCommand.
        if self.inner.focus_search_requested {
            self.inner.focus_search_requested = false;
            search_resp.request_focus();
        }

        self.source_filter_button(ui, sources_rect);
        self.modified_only_toggle(ui, modified_rect);
        self.group_filter_dropdown(ui, filter_rect);
    }

    /// Upstream's source-filter flyout: which sources contribute setting rows and
    /// predefined values, plus the value-merging options and a reset entry. These
    /// used to be buried in the About dialog.
    fn source_filter_button(&mut self, ui: &mut Ui, rect: Rect) {
        let theme = self.theme();
        let open_before = self.inner.filter_menu_open;
        let hovered = hovers(ui, rect);
        ui.painter().rect_filled(
            rect,
            8.0,
            if open_before {
                theme.input_bg_open
            } else if hovered {
                theme.input_bg_hover
            } else {
                theme.input_bg
            },
        );
        ui.painter().rect_stroke(
            rect,
            8.0,
            Stroke::new(1.0, theme.border),
            egui::StrokeKind::Inside,
        );
        icons::filter(
            &ui.painter_at(rect),
            Rect::from_center_size(rect.center(), Vec2::splat(17.0)),
            if open_before || hovered {
                theme.text_strong
            } else {
                theme.text_dim
            },
        );
        let resp = ui
            .interact(rect, Id::unique("source-filter-button"), Sense::click())
            .on_hover_text("List options and dropdown value sources");
        let mut open = open_before;
        if resp.clicked() {
            open = !open;
        }
        if !open {
            self.inner.filter_menu_open = false;
            return;
        }

        let mut toggled: Option<FilterFlag> = None;
        let area = dropdown(
            ui,
            Id::unique("source-filter-popup"),
            rect,
            300.0,
            &theme,
            |ui| {
                let settings = &self.inner.settings;
                flyout_header(ui, &theme, "SETTINGS LIST");
                for (label, flag, value) in [
                    (
                        "Common: add settings active in the profile",
                        FilterFlag::ShowActiveFromDisabled,
                        settings.show_active_from_disabled_sources,
                    ),
                    (
                        "Add setting ID to name",
                        FilterFlag::ShowSettingId,
                        settings.show_setting_id_in_name,
                    ),
                ] {
                    if flyout_check(ui, &theme, label, value) {
                        toggled = Some(flag);
                    }
                }

                menu_separator(ui, &theme);
                flyout_header(ui, &theme, "WHERE DROPDOWN VALUES COME FROM");
                for (label, flag, value) in [
                    (
                        "Curated list (CustomSettingNames)",
                        FilterFlag::ValueCommon,
                        settings.value_source_common,
                    ),
                    (
                        "Reported by the driver",
                        FilterFlag::ValueDriver,
                        settings.value_source_driver,
                    ),
                    (
                        "NVIDIA SDK constants",
                        FilterFlag::ValueConstants,
                        settings.value_source_constants,
                    ),
                    (
                        "Reference list (Reference.xml)",
                        FilterFlag::ValueReference,
                        settings.value_source_reference,
                    ),
                    (
                        "Found in driver profiles (scan)",
                        FilterFlag::ValueScan,
                        settings.value_source_scan,
                    ),
                ] {
                    if flyout_check(ui, &theme, label, value) {
                        toggled = Some(flag);
                    }
                }
                for (label, flag, value) in [
                    (
                        "Merge distinct values",
                        FilterFlag::MergeDistinct,
                        settings.merge_distinct_values,
                    ),
                    (
                        "Add predefined app list to common values",
                        FilterFlag::AppListValues,
                        settings.add_predefined_app_list_to_common,
                    ),
                    (
                        "Add raw value to common values",
                        FilterFlag::RawValues,
                        settings.add_raw_value_to_common,
                    ),
                ] {
                    if flyout_check(ui, &theme, label, value) {
                        toggled = Some(flag);
                    }
                }

                menu_separator(ui, &theme);
                if flyout_check(
                    ui,
                    &theme,
                    "Developer mode (show hidden settings)",
                    self.inner.dev_mode,
                ) {
                    toggled = Some(FilterFlag::DevMode);
                }
                if popup_row(ui, &theme, "Restore defaults", false, 26.0).clicked() {
                    toggled = Some(FilterFlag::RestoreDefaults);
                }
            },
        );
        if let Some(area_rect) = area
            && dropdown_should_close(ui.ctx(), area_rect, rect)
        {
            open = false;
        }

        if let Some(flag) = toggled {
            let mut resolution_changed = true;
            {
                let settings = &mut self.inner.settings;
                match flag {
                    FilterFlag::ValueCommon => {
                        settings.value_source_common = !settings.value_source_common
                    }
                    FilterFlag::ValueDriver => {
                        settings.value_source_driver = !settings.value_source_driver
                    }
                    FilterFlag::ValueConstants => {
                        settings.value_source_constants = !settings.value_source_constants
                    }
                    FilterFlag::ValueReference => {
                        settings.value_source_reference = !settings.value_source_reference
                    }
                    FilterFlag::ValueScan => {
                        settings.value_source_scan = !settings.value_source_scan
                    }
                    FilterFlag::ShowActiveFromDisabled => {
                        settings.show_active_from_disabled_sources =
                            !settings.show_active_from_disabled_sources;
                        resolution_changed = false;
                    }
                    FilterFlag::ShowSettingId => {
                        settings.show_setting_id_in_name = !settings.show_setting_id_in_name;
                        resolution_changed = false;
                    }
                    FilterFlag::MergeDistinct => {
                        settings.merge_distinct_values = !settings.merge_distinct_values
                    }
                    FilterFlag::AppListValues => {
                        settings.add_predefined_app_list_to_common =
                            !settings.add_predefined_app_list_to_common
                    }
                    FilterFlag::RawValues => {
                        settings.add_raw_value_to_common = !settings.add_raw_value_to_common
                    }
                    FilterFlag::DevMode => resolution_changed = false,
                    FilterFlag::RestoreDefaults => {
                        let defaults = crate::settings::UserSettings::default();
                        settings.value_source_common = defaults.value_source_common;
                        settings.value_source_driver = defaults.value_source_driver;
                        settings.value_source_constants = defaults.value_source_constants;
                        settings.value_source_reference = defaults.value_source_reference;
                        settings.value_source_scan = defaults.value_source_scan;
                        settings.show_active_from_disabled_sources =
                            defaults.show_active_from_disabled_sources;
                        settings.merge_distinct_values = defaults.merge_distinct_values;
                        settings.add_predefined_app_list_to_common =
                            defaults.add_predefined_app_list_to_common;
                        settings.add_raw_value_to_common = defaults.add_raw_value_to_common;
                        settings.show_setting_id_in_name = defaults.show_setting_id_in_name;
                        settings.modified_only = defaults.modified_only;
                    }
                }
            }
            if matches!(flag, FilterFlag::DevMode) {
                self.inner.dev_mode = !self.inner.dev_mode;
            }
            if resolution_changed {
                self.inner.refresh_resolution_options();
            }
            self.inner.dirty_settings = true;
        }
        self.inner.filter_menu_open = open;
    }

    /// Compact toggle mirroring upstream's "Modified Only" switch.
    fn modified_only_toggle(&mut self, ui: &mut Ui, rect: Rect) {
        let theme = self.theme();
        let active = self.inner.settings.modified_only;
        let hovered = hovers(ui, rect);
        ui.painter().rect_filled(
            rect,
            8.0,
            if active {
                theme.green_dark
            } else if hovered {
                theme.input_bg_hover
            } else {
                theme.input_bg
            },
        );
        ui.painter().rect_stroke(
            rect,
            8.0,
            Stroke::new(1.0, if active { theme.green } else { theme.border }),
            egui::StrokeKind::Inside,
        );
        icons::eye(
            &ui.painter_at(rect),
            Rect::from_center_size(rect.center(), Vec2::splat(17.0)),
            if active { theme.green } else { theme.text_dim },
        );
        let resp = ui
            .interact(rect, Id::unique("modified-only-toggle"), Sense::click())
            .on_hover_text("Show active or modified settings only");
        if resp.clicked() {
            self.inner.settings.modified_only = !active;
            self.inner.dirty_settings = true;
        }
    }

    fn group_filter_dropdown(&mut self, ui: &mut Ui, rect: Rect) {
        let theme = self.theme();
        let current = self.inner.group_filter.clone();
        let bg = if self.inner.group_filter_open {
            theme.input_bg_open
        } else if hovers(ui, rect) {
            theme.input_bg_hover
        } else {
            theme.input_bg
        };
        let painter = &ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, bg);
        painter.rect_stroke(
            rect,
            8.0,
            Stroke::new(1.0, theme.border),
            egui::StrokeKind::Inside,
        );
        let font = FontId::new(13.5, egui::FontFamily::Proportional);
        let text = truncate_to_width(ui.painter(), &current, font.clone(), rect.width() - 46.0);
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            font,
            theme.text_strong,
        );
        let chev_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 18.0, rect.center().y),
            Vec2::splat(16.0),
        );
        icons::chevron_down(painter, chev_rect, theme.text_dim);

        let resp = ui.interact(rect, Id::unique("group-filter-button"), Sense::click());
        if resp.clicked() {
            self.inner.group_filter_open = !self.inner.group_filter_open;
        }

        if !self.inner.group_filter_open {
            return;
        }
        let options = self.inner.view_options();
        let mut picked: Option<String> = None;
        if let Some(area_rect) = dropdown(
            ui,
            Id::unique("group-filter-popup"),
            rect,
            rect.width().max(240.0),
            &theme,
            |ui| {
                egui::ScrollArea::vertical()
                    .max_height(420.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for option in options {
                            let selected = option == current;
                            if popup_row(ui, &theme, &option, selected, 26.0).clicked() {
                                picked = Some(option);
                            }
                        }
                    });
            },
        ) && dropdown_should_close(ui.ctx(), area_rect, rect)
        {
            self.inner.group_filter_open = false;
        }
        if let Some(option) = picked {
            self.inner.choose_view(option);
            self.inner.group_filter_open = false;
        }
    }

    /// Single source for the settings-list column geometry so the sticky
    /// header, the rows and auto-fit can never drift apart. The widths stay
    /// persisted as-is; only the derived boundaries are clamped here.
    fn current_column_layout(&self, rect_left: f32, total_width: f32) -> ColumnLayout {
        column_boundaries(
            rect_left,
            total_width,
            self.inner.settings.name_column_width,
            self.inner.settings.hex_column_width,
        )
    }

    /// Moves one divider. The stored width is taken from the clamped layout, so
    /// dragging against a limit never builds up an invisible offset.
    fn set_column_width(&mut self, is_name: bool, desired: f32, total_width: f32) -> bool {
        let settings = &mut self.inner.settings;
        let (name, hex) = if is_name {
            (desired, settings.hex_column_width)
        } else {
            (settings.name_column_width, desired)
        };
        let layout = column_boundaries(0.0, total_width, name, hex);
        let (stored, next) = if is_name {
            (&mut settings.name_column_width, layout.name_boundary)
        } else {
            (
                &mut settings.hex_column_width,
                layout.width - layout.hex_boundary,
            )
        };
        let changed = *stored != next;
        *stored = next;
        changed
    }

    /// Double-click auto-fit: sizes the name or hex column so the widest text
    /// in the current list just fits. The value column takes the rest.
    fn auto_fit_column(&mut self, ui: &Ui, fit_name: bool, width: f32) {
        let ids = self.inner.layout_visible_ids();
        let density = self.density();
        let size = if fit_name {
            density.row_font()
        } else {
            density.hex_font()
        };
        let (regular, bold) = if fit_name {
            (
                egui::FontFamily::Proportional,
                egui::FontFamily::Name("Bold".into()),
            )
        } else {
            (
                egui::FontFamily::Monospace,
                egui::FontFamily::Name("MonoBold".into()),
            )
        };
        let mut max_w = 0.0f32;
        for id in &ids {
            let meta = self.inner.profile_meta_service.snapshot(*id);
            let text = if fit_name {
                display_name_for(meta.as_ref(), self.inner.settings.show_setting_id_in_name)
            } else {
                let ty = self
                    .inner
                    .profile
                    .as_ref()
                    .and_then(|profile| profile.settings.get(id))
                    .map_or(meta.setting_type, |state| state.setting_type);
                raw_value_text_of(self.inner.row_value(*id, ty, &meta).value.as_ref())
            };
            let family = if self.inner.row_is_modified(*id) {
                &bold
            } else {
                &regular
            };
            let font = FontId::new(size, family.clone());
            max_w = max_w.max(
                ui.painter()
                    .layout_no_wrap(text, font, Color32::WHITE)
                    .size()
                    .x,
            );
        }
        let desired = if fit_name {
            // The boundary sits after the icon/star gutter plus the text.
            NAME_GUTTER + max_w + 30.0
        } else {
            COLUMN_PADDING + max_w + LIST_RIGHT_MARGIN
        };
        if self.set_column_width(fit_name, desired, width) {
            self.inner.dirty_settings = true;
        }
    }

    // ------------------------------------------------------------------
    // Settings list
    // ------------------------------------------------------------------

    /// The description of the selected setting, if it has one.
    fn selected_description(&mut self) -> Option<String> {
        let id = self.inner.selected_setting_id?;
        let meta = self.inner.profile_meta_service.snapshot(id);
        let text = dlss::replace_dlss_versions(&meta.description);
        (!text.trim().is_empty()).then_some(text)
    }

    fn settings_area(&mut self, ui: &mut Ui, description_height: Option<f32>) {
        let theme = self.theme();
        // Maximized, there is no resize strip to stay clear of, and the bar can be
        // grabbed at the very edge of the screen.
        if is_maximized(ui.ctx()) {
            ui.spacing_mut().scroll.bar_outer_margin = 0.0;
        }
        if self.inner.profile.is_none() {
            // A failed driver init (no NVIDIA GPU, `nvapi64.dll` missing, or a
            // refused load) used to spin here forever with only dim footer
            // text. Say what failed and what to do about it.
            let failed = self.inner.error.is_some() || self.inner.driver_unavailable();
            ui.vertical_centered(|ui| {
                ui.add_space(28.0);
                if failed {
                    ui.label(
                        egui::RichText::new("Could not talk to the NVIDIA driver.")
                            .color(theme.text_strong)
                            .size(15.0),
                    );
                    ui.add_space(4.0);
                    if let Some(error) = self.inner.error.clone() {
                        ui.label(egui::RichText::new(error).color(theme.red));
                        ui.add_space(4.0);
                    }
                    ui.label(
                        egui::RichText::new(
                            "Run on NVIDIA hardware with the driver installed, or launch with -mock to explore the UI without a GPU.",
                        )
                        .color(theme.text_dim),
                    );
                    ui.add_space(10.0);
                    if ui.button("Retry connection").clicked() {
                        self.inner.error = None;
                        self.inner.status_note = "Retrying driver connection…".into();
                        self.inner.driver.send(DriverCommand::RefreshProfiles);
                    }
                } else {
                    waiting_indicator(ui, theme.text_dim);
                    ui.add_space(6.0);
                    let note = if self.inner.scan_in_progress {
                        format!("Scanning profiles… {}%", self.inner.scan_progress)
                    } else {
                        self.inner.status_note.clone()
                    };
                    ui.label(egui::RichText::new(note).color(theme.text));
                }
            });
            return;
        }

        if let Some(fraction) = self.inner.settings.name_column_frac.take() {
            let width = list_width(ui);
            self.set_column_width(true, width * fraction, width);
            self.inner.dirty_settings = true;
        }

        // Debug/automation hook: auto-fit columns once on the first list frame.
        if self.inner.debug_autofit_pending {
            self.inner.debug_autofit_pending = false;
            self.auto_fit_column(ui, true, list_width(ui));
            self.auto_fit_column(ui, false, list_width(ui));
        }

        // Compute visible ids once per frame (memoized inside the model).
        let ids = self.inner.layout_visible_ids();

        // Flatten into headers + rows so the list can be virtualized: only the
        // entries intersecting the viewport are laid out and painted, which keeps
        // "All Settings" (several thousand rows) as smooth as the common view.
        let mut entries: Vec<ListEntry> = Vec::with_capacity(ids.len() + 16);
        let mut current_group: Option<String> = None;
        let mut collapsed_group = false;
        for id in ids {
            let meta = self.inner.profile_meta_service.snapshot(id);
            // Borrowed, so the common case (same group as the previous row) costs
            // no allocation. Only a group *change* materializes a String — this
            // loop walks every visible id on every frame.
            let group = favorite_group_label_ref(&self.inner, id, meta.as_ref());
            if current_group.as_deref() != Some(group) {
                collapsed_group = self
                    .inner
                    .settings
                    .hidden_setting_groups
                    .items
                    .iter()
                    .any(|name| name == group);
                entries.push(ListEntry::Header {
                    group: group.to_owned(),
                    collapsed: collapsed_group,
                });
                current_group = Some(group.to_owned());
            }
            if !collapsed_group {
                entries.push(ListEntry::Row(id));
            }
        }

        let density = self.density();
        let mut offsets: Vec<f32> = Vec::with_capacity(entries.len() + 1);
        let mut total_height = 0.0f32;
        for entry in &entries {
            offsets.push(total_height);
            total_height += entry.height(density);
        }
        offsets.push(total_height);

        // Reserve what shares the remaining space with the list: the sticky
        // column header and the description pane, each followed by one item
        // spacing. The footer already took its strip.
        let header_h = density.header_height();
        let gap = ui.spacing().item_spacing.y;
        let description_h =
            description_height.map_or(0.0, |height| DESCRIPTION_GAP + height + gap * 2.0);
        let list_height = (ui.available_height() - header_h - gap - description_h).max(120.0);
        let mut toggled_group: Option<(String, bool)> = None;

        self.column_header(ui, header_h);

        // The box below can cover a row that was just selected, because its height depends on
        // the setting.
        let selected = self.inner.selected_setting_id;
        let revealed = (selected != self.revealed_setting)
            .then(|| {
                entries
                    .iter()
                    .position(|entry| matches!(entry, ListEntry::Row(id) if Some(*id) == selected))
            })
            .flatten();
        self.revealed_setting = selected;

        // Keyboard navigation asked for the selected row to be revealed.
        let scroll_offset = if self.inner.scroll_to_selected {
            self.inner.scroll_to_selected = false;
            self.inner.selected_setting_id.and_then(|selected| {
                entries
                    .iter()
                    .position(|entry| matches!(entry, ListEntry::Row(id) if *id == selected))
                    .map(|index| {
                        // Centre it, but never scroll past either end.
                        (offsets[index] - (list_height - density.row_height()) / 2.0)
                            .clamp(0.0, (total_height - list_height).max(0.0))
                    })
            })
        } else {
            None
        };

        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("upstream-settings-scroll")
            // Also without anything to scroll, so the columns keep their places.
            .scroll_bar_visibility(
                egui::containers::scroll_area::ScrollBarVisibility::AlwaysVisible,
            )
            .auto_shrink([false, false])
            .max_height(list_height);
        if let Some(offset) = scroll_offset {
            scroll = scroll.vertical_scroll_offset(offset);
        }
        scroll
            .show_viewport(ui, |ui, viewport| {
                ui.set_min_width(ui.available_width());
                // Rows carry their own padding, so no extra layout spacing.
                ui.spacing_mut().item_spacing.y = 0.0;
                let width = ui.available_width();
                if let Some(index) = revealed {
                    let top = ui.min_rect().top() + offsets[index];
                    let row = Rect::from_min_size(
                        Pos2::new(ui.min_rect().left(), top),
                        Vec2::new(1.0, density.row_height()),
                    );
                    // Does nothing if the row is visible.
                    ui.scroll_to_rect_animation(row, None, egui::style::ScrollAnimation::none());
                }
                if entries.is_empty() {
                    ui.add_space(12.0);
                    let hint = if !self.inner.search.trim().is_empty()
                        && self.inner.group_filter != VIEW_ALL
                        && !self.inner.show_only_csn
                    {
                        "Nothing found in this view — try All Settings, or press Esc to clear the search."
                    } else if !self.inner.search.trim().is_empty() {
                        "No settings match the current search — press Esc to clear it."
                    } else if self.inner.settings.modified_only {
                        "No modified settings in this profile — toggle the eye button to show all."
                    } else if self.inner.group_filter == VIEW_FAVORITES {
                        "No favorites yet — click the star on any row to add one."
                    } else {
                        "No settings match the current filter."
                    };
                    ui.label(egui::RichText::new(hint).color(theme.text_dim));
                    return;
                }
                // entries is non-empty here, so both bounds stay in range even
                // while the scroll offset briefly overshoots the content.
                let first = offsets
                    .partition_point(|offset| *offset <= viewport.min.y)
                    .saturating_sub(1)
                    .min(entries.len() - 1);
                let last = offsets
                    .partition_point(|offset| *offset < viewport.max.y)
                    .clamp(first + 1, entries.len());
                if offsets[first] > 0.0 {
                    ui.allocate_space(Vec2::new(width, offsets[first]));
                }
                for entry in &entries[first..last] {
                    match entry {
                        ListEntry::Header { group, collapsed } => {
                            if self.group_header(ui, group, *collapsed) {
                                toggled_group = Some((group.clone(), !*collapsed));
                            }
                        }
                        ListEntry::Row(id) => self.setting_row(ui, *id, width),
                    }
                }
                let painted = offsets[last];
                if total_height > painted {
                    ui.allocate_space(Vec2::new(width, total_height - painted));
                }
            });
        if let Some((group, collapsed)) = toggled_group {
            toggle_hidden_group(&mut self.inner, &group, collapsed);
        }
    }

    /// Draws a group header. Upstream renders it as a transparent toggle button
    /// with a chevron on the right and no hover styling at all, so the label
    /// never changes appearance under the pointer.
    fn group_header(&mut self, ui: &mut Ui, group: &str, collapsed: bool) -> bool {
        let theme = self.theme();
        let width = ui.available_width();
        let density = self.density();
        let (outer, resp) =
            ui.allocate_exact_size(Vec2::new(width, density.header_height()), Sense::click());
        let rect = outer.shrink2(Vec2::new(0.0, 2.0));
        if hovers(ui, outer) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let is_favorites = group.contains("Favorites");
        let label = group.trim_start_matches("⭐ ").to_owned();
        if is_favorites {
            let star_rect = Rect::from_center_size(
                Pos2::new(rect.left() + 14.0, rect.center().y),
                Vec2::splat(15.0),
            );
            icons::star(ui.painter(), star_rect, theme.green);
        }
        let text_x = if is_favorites { 28.0 } else { 14.0 };
        let font = FontId::new(12.5, egui::FontFamily::Name("Bold".into()));
        let painter = &ui.painter_at(rect);
        painter.text(
            Pos2::new(rect.left() + text_x, rect.center().y),
            Align2::LEFT_CENTER,
            truncate_to_width(
                painter,
                &label,
                font.clone(),
                width - text_x - LIST_RIGHT_MARGIN - 21.0,
            ),
            font,
            theme.green,
        );
        // Collapse indicator on the right, like upstream's rotating chevron.
        let arrow_rect = Rect::from_center_size(
            Pos2::new(rect.right() - LIST_RIGHT_MARGIN - 6.5, rect.center().y),
            Vec2::splat(13.0),
        );
        if collapsed {
            icons::chevron_down(painter, arrow_rect, theme.text_dim);
        } else {
            icons::chevron_up(painter, arrow_rect, theme.text_dim);
        }
        // Thin separator under the header like the original.
        painter.line_segment(
            [
                Pos2::new(rect.left() + 8.0, rect.bottom() - 1.0),
                Pos2::new(rect.right() - 8.0, rect.bottom() - 1.0),
            ],
            Stroke::new(1.0, theme.toolbar_bg),
        );
        resp.clicked()
    }

    /// Sticky column header for the settings list: labels the three columns at
    /// exactly the boundaries the rows use, and owns both resize handles. It
    /// paints outside the virtualized scroll area so it never scrolls away;
    /// header and rows share one width basis so the boundaries line up.
    fn column_header(&mut self, ui: &mut Ui, height: f32) {
        let theme = self.theme();
        let width = ui.available_width();
        let rows_width = list_width(ui);
        let (outer, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let rect = outer.shrink2(Vec2::new(0.0, 2.0));
        let cy = rect.center().y;

        // Same origin the rows measure from: their rects span the scrolled
        // content width, so anchor the header geometry at the header's left.
        let layout = self.current_column_layout(rect.left(), rows_width);
        let paint_width = layout.width;
        let name_boundary = layout.name_boundary;
        let hex_boundary = layout.hex_boundary;
        let value_x = layout.value_x;

        let name_x = rect.left() + NAME_GUTTER;
        let font = FontId::new(12.0, egui::FontFamily::Name("Bold".into()));
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, theme.toolbar_bg.gamma_multiply(0.45));

        let mut name_hover = false;
        let mut hex_hover = false;
        let mut name_drag = false;
        let mut hex_drag = false;
        for (handle_id, boundary, is_name) in [
            (Id::unique("column-handle-name"), name_boundary, true),
            (Id::unique("column-handle-hex"), hex_boundary, false),
        ] {
            let handle_rect = Rect::from_min_max(
                Pos2::new(boundary - 5.0, rect.top()),
                Pos2::new(boundary + 5.0, rect.bottom()),
            );
            let hovered = ui.rect_contains_pointer(handle_rect);
            let handle = column_handle(ui, handle_rect, handle_id);
            if handle.double_clicked() {
                self.auto_fit_column(ui, is_name, paint_width);
            }
            let dx = handle.drag_delta().x;
            if handle.dragged() && dx != 0.0 {
                let desired = if is_name {
                    name_boundary - rect.left() + dx
                } else {
                    rect.left() + paint_width - hex_boundary - dx
                };
                if self.set_column_width(is_name, desired, paint_width) {
                    // Persist once when this gesture ends, not per tick.
                    self.inner.column_drag_active = true;
                }
            }
            if handle.drag_stopped() && self.inner.column_drag_active {
                self.inner.column_drag_active = false;
                self.inner.dirty_settings = true;
            }
            if is_name {
                name_hover = hovered;
                name_drag = handle.dragged();
            } else {
                hex_hover = hovered;
                hex_drag = handle.dragged();
            }
        }

        painter.text(
            Pos2::new(name_x, cy),
            Align2::LEFT_CENTER,
            truncate_to_width(
                &painter,
                "Setting",
                font.clone(),
                (name_boundary - name_x - 12.0).max(0.0),
            ),
            font.clone(),
            theme.text_dim,
        );
        painter.text(
            Pos2::new(value_x, cy),
            Align2::LEFT_CENTER,
            truncate_to_width(
                &painter,
                "Value",
                font.clone(),
                (hex_boundary - value_x - 12.0).max(0.0),
            ),
            font.clone(),
            theme.text_dim,
        );
        painter.text(
            Pos2::new(hex_boundary + COLUMN_PADDING, cy),
            Align2::LEFT_CENTER,
            truncate_to_width(
                &painter,
                "Hex Value",
                font.clone(),
                (rect.right() - hex_boundary - COLUMN_PADDING * 2.0).max(0.0),
            ),
            font,
            theme.text_dim,
        );

        for (boundary, hovered, dragged) in [
            (name_boundary, name_hover, name_drag),
            (hex_boundary, hex_hover, hex_drag),
        ] {
            let active = hovered || dragged;
            painter.line_segment(
                [
                    Pos2::new(boundary, rect.top() + 4.0),
                    Pos2::new(boundary, rect.bottom() - 6.0),
                ],
                Stroke::new(
                    if active { 2.0 } else { 1.0 },
                    if active {
                        theme.border_strong
                    } else {
                        theme.border.gamma_multiply(0.8)
                    },
                ),
            );
        }
        // Bottom rule separating the sticky header from the scrolled rows.
        painter.line_segment(
            [
                Pos2::new(rect.left() + 8.0, rect.bottom() - 1.0),
                Pos2::new(rect.right() - 8.0, rect.bottom() - 1.0),
            ],
            Stroke::new(1.0, theme.toolbar_bg),
        );
    }

    fn setting_row(&mut self, ui: &mut Ui, id: u32, total_width: f32) {
        let theme = self.theme();
        let meta = self.inner.profile_meta_service.snapshot(id);
        let state = self
            .inner
            .profile
            .as_ref()
            .and_then(|profile| profile.settings.get(&id))
            .cloned();
        let ty = state
            .as_ref()
            .map(|state| state.setting_type)
            .unwrap_or(meta.setting_type);
        let favorite = self.inner.settings.favorite_setting_ids.items.contains(&id);
        let modified = staged_reset(&self.inner.edits, id)
            || customized(state.as_ref())
            || self.inner.edits.settings.contains_key(&id);
        let display_name =
            display_name_for(meta.as_ref(), self.inner.settings.show_setting_id_in_name);
        let mut hover = hover_description(meta.as_ref(), state.as_ref());
        // Settings the running driver no longer exposes cannot be written back;
        // keep them listed (so groups like "01 - Compatibility" stay intact) but
        // dim them and say so on hover.
        let unsupported = !self.inner.setting_is_supported(id);
        if unsupported {
            if self.inner.elevated {
                hover.push_str(
                    "\n\nNot supported by this driver: writes are rejected because the setting was likely removed in this driver version.",
                );
            } else {
                hover.push_str(
                    "\n\nNot writable: the application is not running as administrator; the driver refuses compatibility-setting writes from non-elevated processes. Restart it elevated.",
                );
            }
        }
        let selected = self.inner.selected_setting_id == Some(id);
        let unknown_setting = meta
            .name
            .as_deref()
            .map(|n| n.starts_with("0x") || n.is_empty())
            .unwrap_or(true);
        // Upstream drives the leading icon and the row's text color off the
        // setting's state, not off name heuristics.
        // A staged change already looks like a value of the user.
        let row_state = if modified {
            RowState::UserDefined
        } else {
            row_state_of(state.as_ref())
        };
        let user_value = row_state == RowState::UserDefined;

        let density = self.density();
        let row_font = density.row_font();
        let hex_font_size = density.hex_font();
        let (outer, resp) =
            ui.allocate_exact_size(Vec2::new(total_width, density.row_height()), Sense::click());
        let rect = outer.shrink2(Vec2::new(0.0, 2.0));
        let hovered = hovers(ui, rect);
        if selected {
            // The whole height, so it stands out without moving the rows below.
            ui.painter().rect_filled(outer, 6.0, theme.panel_bg);
        } else if hovered {
            ui.painter().rect_filled(rect, 6.0, theme.row_hover);
        }
        if resp.clicked() {
            self.inner.selected_setting_id = Some(id);
        }

        if resp.double_clicked() {
            ui.ctx().copy_text(crate::drs_util::dword_string(id));
            self.inner.show_snackbar(
                format!(
                    "Setting ID {} copied to clipboard.",
                    crate::drs_util::dword_string(id)
                ),
                "Success",
            );
        }
        let layout = self.current_column_layout(rect.left(), total_width.max(320.0));
        setting_tooltip(ui, rect, layout.name_boundary, id, &hover);

        let mut x = rect.left() + 12.0;
        let cy = rect.center().y;

        // Leading state icon (upstream StateToIconConverter): chip for a
        // predefined value, person for a user value, globe for an inherited one,
        // dim gear when the setting is not assigned in this profile.
        let icon_rect = Rect::from_center_size(Pos2::new(x + 9.0, cy), Vec2::splat(18.0));
        let (icon, state_color): (Icon, _) = match row_state {
            RowState::UserDefined => (icons::person, theme.text_strong),
            RowState::Nvidia => (icons::chip, theme.green),
            RowState::Global => (icons::globe, theme.blue),
            RowState::NotAssigned => (icons::gear, theme.text_dim),
        };
        icon(ui.painter(), shrink_rect(icon_rect, 0.5), state_color);
        ui.interact(icon_rect, Id::unique(("row-state", id)), Sense::hover())
            .on_hover_text(row_state.tooltip());
        x += 26.0;

        // Favorite star.
        let star_rect = Rect::from_center_size(Pos2::new(x + 10.0, cy), Vec2::splat(20.0));
        let star_resp = ui.interact(star_rect, Id::unique(("fav-star", id)), Sense::click());
        let star_hovered = hovers(ui, star_rect);
        if star_hovered && !favorite {
            ui.painter()
                .circle_filled(star_rect.center(), 10.0, theme.row_hover);
        }
        // Upstream always draws a solid star and only recolors it
        // (FavoriteToBrushConverter: gold when favorited, dim otherwise).
        icons::star(
            ui.painter(),
            shrink_rect(star_rect, 3.0),
            if favorite {
                theme.gold
            } else if star_hovered {
                theme.text
            } else {
                theme.text_dim
            },
        );
        if star_resp.clicked() {
            self.inner.settings.set_favorite(id, !favorite);
            self.inner.dirty_settings = true;
        }
        star_resp.on_hover_text("Favorite");
        x += 30.0;

        // Column layout mirrors the original: name | value | (undo) | hex.
        let name_x = x;
        let name_font = if user_value {
            FontId::new(row_font, egui::FontFamily::Name("Bold".into()))
        } else {
            FontId::new(row_font, egui::FontFamily::Proportional)
        };
        // The name has the color of the icon, like upstream, also when selected: the
        // background shows the selection. Value and number (StateToColorConverter) only
        // set the user's values apart.
        let name_color = if unsupported {
            theme.text_dim
        } else if row_state == RowState::NotAssigned {
            // Brighter than the icon, because most settings are not assigned.
            theme.text
        } else {
            state_color
        };
        // Value column. Unset settings fall back to the driver default so the
        // list always shows meaningful values like the original.
        let RowValue {
            candidates,
            value: display_value,
            key: display_key,
        } = self.inner.row_value(id, ty, &meta);
        let raw_value = raw_value_text_of(display_value.as_ref());

        // Three columns like the original: name | value | hex, each separated by
        // user-resizable boundaries. Name and hex keep their width; the value
        // column grows and shrinks with the window.
        // The hex column is left-aligned at its boundary, exactly like upstream.
        // Geometry comes from the shared helper so the header can never drift.
        let name_boundary = layout.name_boundary;
        let hex_boundary = layout.hex_boundary;
        let value_x = layout.value_x;
        let value_right = layout.value_right;
        let value_rect = Rect::from_min_max(
            Pos2::new(value_x, rect.top()),
            Pos2::new(value_right.max(value_x + 60.0), rect.bottom()),
        );

        // Thin separator lines marking the three columns. Resize affordance
        // lives in the sticky header; rows only paint the markers so a
        // scrolled list never registers dozens of competing drag ids.
        let line_color = if selected {
            theme.border_strong.gamma_multiply(0.6)
        } else {
            theme.border.gamma_multiply(0.8)
        };
        for boundary_x in [name_boundary, hex_boundary] {
            ui.painter().line_segment(
                [
                    Pos2::new(boundary_x, rect.top() + 7.0),
                    Pos2::new(boundary_x, rect.bottom() - 7.0),
                ],
                Stroke::new(1.0, line_color),
            );
        }

        let name_painter = &ui.painter_at(Rect::from_min_max(
            Pos2::new(name_x, rect.top()),
            Pos2::new(name_boundary, rect.bottom()),
        ));
        let name_text = truncate_to_width(
            name_painter,
            &display_name,
            name_font.clone(),
            name_boundary - name_x,
        );
        name_painter.text(
            Pos2::new(name_x, cy),
            Align2::LEFT_CENTER,
            name_text,
            name_font.clone(),
            name_color,
        );

        let hex_font = if user_value {
            FontId::new(hex_font_size, egui::FontFamily::Name("MonoBold".into()))
        } else {
            FontId::new(hex_font_size, egui::FontFamily::Monospace)
        };
        // Consolas and Segoe UI have different metrics: centering both leaves the
        // hex digits visibly higher, so put them on the name's baseline instead.
        let hex_x = hex_boundary + COLUMN_PADDING;
        let hex_y = cy + baseline_offset(ui.painter(), &name_font)
            - baseline_offset(ui.painter(), &hex_font);

        if selected {
            // The field reaches out to the left, so that its text stays where it was.
            let mut field_rect = value_rect;
            field_rect.min.x -= f32::from(VALUE_PADDING);
            self.value_editor_widget(
                ui,
                id,
                ty,
                field_rect,
                &candidates,
                &display_value,
                &display_key,
                unsupported,
                user_value,
            );
            // Undo/reset affordance in its reserved slot between the value
            // editor and the hex column. It only lights up when there is a
            // staged edit or a driver-side value to reset; inherited rows keep
            // it dim so selection alone never suggests pending work.
            let undo_rect = Rect::from_center_size(
                Pos2::new(hex_boundary - UNDO_SLOT / 2.0 - 8.0, cy),
                Vec2::splat(22.0),
            );
            let staged = self.inner.edits.settings.contains_key(&id);
            let resetting = staged_reset(&self.inner.edits, id);
            let resettable = modified && !resetting;
            let undo_resp = ui.interact(undo_rect, Id::unique(("row-undo", id)), Sense::click());
            icons::undo(
                ui.painter(),
                shrink_rect(undo_rect, 4.0),
                if resettable {
                    theme.green
                } else {
                    theme.text_dim
                },
            );
            if resettable && undo_resp.clicked() {
                self.inner.reset_value(id);
            }
            // Wording matches what `reset_value` actually does: a staged edit
            // without a driver-side value is unstaged, a driver-customized
            // setting stages a delete on Apply.
            undo_resp.on_hover_text(if resetting {
                "Applying the changes resets this setting"
            } else if staged && !customized(state.as_ref()) {
                "Unstage this edit"
            } else if customized(state.as_ref()) {
                "Reset this setting to the driver default"
            } else {
                "Nothing to reset"
            });
        } else {
            let value_text = value_display_text(
                &candidates,
                display_value.as_ref(),
                &display_key,
                unknown_setting,
            );
            let value_painter = &ui.painter_at(value_rect);
            let value_font = if user_value {
                FontId::new(row_font, egui::FontFamily::Name("Bold".into()))
            } else {
                FontId::new(row_font, egui::FontFamily::Proportional)
            };
            value_painter.text(
                Pos2::new(value_rect.left(), cy),
                Align2::LEFT_CENTER,
                truncate_to_width(
                    value_painter,
                    &value_text,
                    value_font.clone(),
                    value_rect.width(),
                ),
                value_font,
                if unsupported {
                    theme.text_dim
                } else if user_value {
                    theme.text_strong
                } else {
                    theme.text
                },
            );
        }

        // Hex value column: same dimming as the name when the driver cannot
        // take this row back.
        let hex_color = if unsupported {
            theme.text_dim
        } else if user_value {
            theme.text_strong
        } else {
            theme.text
        };
        ui.painter().text(
            Pos2::new(hex_x, hex_y),
            Align2::LEFT_CENTER,
            truncate_to_width(
                ui.painter(),
                &raw_value,
                hex_font.clone(),
                rect.right() - hex_x - LIST_RIGHT_MARGIN,
            ),
            hex_font,
            hex_color,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn value_editor_widget(
        &mut self,
        ui: &mut Ui,
        id: u32,
        ty: SettingType,
        rect: Rect,
        candidates: &[DropdownOption],
        current: &Option<SettingValue>,
        current_key: &Option<String>,
        unsupported: bool,
        user_value: bool,
    ) {
        let theme = self.theme();
        let density = self.density();
        let row_font = density.row_font();
        let hex_font_size = density.hex_font();
        let text_color = if user_value {
            theme.text_strong
        } else {
            theme.text
        };
        // While a driver mutation is in flight the staged edits are about to be
        // wiped by the reload that follows it, so the editor renders
        // non-interactive: staging now would silently discard the edit.
        let pending_apply = self.inner.pending_apply;
        // A row the driver cannot take back renders its editor visibly
        // disabled instead of opening and refusing on commit.
        if unsupported || pending_apply {
            ui.painter().rect_filled(rect, 6.0, theme.input_bg);
            ui.painter().rect_stroke(
                rect,
                6.0,
                Stroke::new(1.0, theme.border),
                egui::StrokeKind::Inside,
            );
            let fallback = current
                .as_ref()
                .map(SettingValue::compact)
                .unwrap_or_else(|| "<not set>".to_owned());
            let canonical = candidates
                .iter()
                .find(|option| Some(option.key()) == current_key.as_deref())
                .map(|option| option.display_text.clone())
                .unwrap_or(fallback);
            ui.painter().text(
                Pos2::new(rect.left() + f32::from(VALUE_PADDING), rect.center().y),
                Align2::LEFT_CENTER,
                truncate_to_width(
                    &ui.painter_at(rect),
                    &canonical,
                    FontId::new(row_font, egui::FontFamily::Proportional),
                    rect.width() - 2.0 * f32::from(VALUE_PADDING),
                ),
                FontId::new(row_font, egui::FontFamily::Proportional),
                theme.text_dim,
            );
            self.inner.edit_text.remove(&id);
            self.inner.value_menu = None;
            return;
        }
        if !candidates.is_empty() {
            // Upstream renders this cell as an *editable* combo box
            // (`SearchableComboBox IsEditable="True"`), so a raw value such as
            // `0x00000001` can always be typed even when predefined names exist.
            // The text part is a real text field; a click anywhere also opens the list. The
            // first click on a row only selects it, because the field is not there before.
            let fallback_text = current
                .as_ref()
                .map(SettingValue::compact)
                .unwrap_or_else(|| "<not set>".to_owned());
            let canonical = candidates
                .iter()
                .find(|option| Some(option.key()) == current_key.as_deref())
                .map(|option| option.display_text.clone())
                .unwrap_or(fallback_text);

            let chev_w = 26.0;
            let split = (rect.right() - chev_w).max(rect.left() + 40.0);
            let text_rect = Rect::from_min_max(rect.min, Pos2::new(split, rect.max.y));
            let chev_rect = Rect::from_min_max(Pos2::new(split, rect.top()), rect.max);

            let edit_id = Id::unique(("value-edit", id));
            let focused = ui.ctx().memory(|memory| memory.has_focus(edit_id));
            let hovered = hovers(ui, rect);
            let bg = if focused {
                theme.input_bg_open
            } else if hovered {
                theme.input_bg_hover
            } else {
                theme.input_bg
            };
            ui.painter().rect_filled(rect, 6.0, bg);

            // The buffer mirrors the resolved label unless the user is typing.
            let buffer = self
                .inner
                .edit_text
                .entry(id)
                .or_insert_with(|| canonical.clone());
            if !focused && *buffer != canonical {
                buffer.clone_from(&canonical);
            }
            let font = if matches!(ty, SettingType::Binary) {
                FontId::new(hex_font_size, egui::FontFamily::Monospace)
            } else if user_value {
                FontId::new(row_font, egui::FontFamily::Name("Bold".into()))
            } else {
                FontId::new(row_font, egui::FontFamily::Proportional)
            };
            let resp = {
                let edit = egui::TextEdit::singleline(&mut *buffer)
                    .id(edit_id)
                    .font(font)
                    .text_color(text_color)
                    .frame(Frame::NONE.inner_margin(Margin {
                        left: VALUE_PADDING,
                        right: VALUE_PADDING,
                        top: 0,
                        bottom: 0,
                    }))
                    // Fill the row's height; the line itself is centered in it.
                    .min_size(Vec2::new(0.0, text_rect.height()))
                    .align(Align2::LEFT_CENTER)
                    .desired_width(text_rect.width() - 16.0);
                // `Ui::place` positions the field manually; `scope_builder`
                // would advance the list cursor by the field's height and make
                // the selected row overlap the row below it.
                ui.place(text_rect, low_text_edit(edit))
            };
            let typed = buffer.clone();

            let valid = parse_value_input(ty, candidates, &typed).is_some();
            ui.painter().rect_stroke(
                rect,
                6.0,
                Stroke::new(
                    1.0,
                    if !valid {
                        theme.red
                    } else if focused {
                        theme.green
                    } else {
                        theme.border_strong
                    },
                ),
                egui::StrokeKind::Inside,
            );

            let mut menu = self.inner.value_menu.take().filter(|menu| menu.id == id);
            let chev_resp = ui
                .interact(chev_rect, Id::unique(("value-combo", id)), Sense::click())
                .on_hover_text("Show predefined values");
            icons::chevron_down(
                &ui.painter_at(chev_rect),
                Rect::from_center_size(chev_rect.center(), Vec2::splat(16.0)),
                if hovers(ui, chev_rect) || menu.is_some() {
                    theme.text_strong
                } else {
                    theme.text_dim
                },
            );
            let (arrow_down, enter) = ui.input(|input| {
                (
                    input.key_pressed(egui::Key::ArrowDown),
                    input.key_pressed(egui::Key::Enter),
                )
            });
            if menu.is_none() {
                let wanted = chev_resp.clicked() || resp.clicked() || (focused && arrow_down);
                menu = wanted.then(|| ValueMenu::new(id));
            } else if chev_resp.clicked() && menu.as_ref().is_some_and(|menu| menu.pick.is_none()) {
                menu = None;
            }

            // Typing is optional here, so the field only looks like one for text while it is open.
            if menu.is_none() && !focused && resp.hovered() {
                ui.set_cursor_icon(egui::CursorIcon::Default);
            }

            if !valid {
                resp.clone().on_hover_text(invalid_value_note(&typed));
            }

            let mut chosen: Option<SettingValue> = None;
            if let Some(open_menu) = &mut menu {
                let labels: Vec<&str> = candidates
                    .iter()
                    .map(|option| option.list_text.as_ref().unwrap_or(&option.display_text))
                    .map(String::as_str)
                    .collect();
                let current = candidates
                    .iter()
                    .position(|option| Some(option.key()) == current_key.as_deref());
                let mut result = show_value_menu(ui, rect, &theme, open_menu, &labels, current);
                if focused && enter && typed.trim() == canonical.trim() {
                    result.chosen = result.chosen.or(open_menu.pick);
                }
                chosen = result
                    .chosen
                    .and_then(|index| candidates[index].to_setting_value(ty));
                if result.close || chosen.is_some() {
                    menu = None;
                }
            }
            self.inner.value_menu = menu;

            if let Some(value) = chosen {
                self.inner.stage_value(id, value);
                self.inner.edit_text.remove(&id);
                ui.memory_mut(|memory| memory.surrender_focus(edit_id));
            } else {
                // Explicit keys while the field owns the keyboard; clicking
                // away only commits text that parses, so a half-typed value
                // can never stage itself by accident.
                let (pressed_enter, pressed_escape) = ui.input(|input| {
                    (
                        input.key_pressed(egui::Key::Enter),
                        input.key_pressed(egui::Key::Escape),
                    )
                });
                if pressed_escape && (focused || resp.lost_focus()) {
                    self.inner.edit_text.insert(id, canonical.clone());
                    ui.memory_mut(|memory| memory.surrender_focus(edit_id));
                } else if pressed_enter && focused {
                    self.inner.value_menu = None;
                    if typed.trim() != canonical.trim() {
                        match parse_value_input(ty, candidates, &typed) {
                            Some(value) => {
                                self.inner.stage_value(id, value);
                                self.inner.edit_text.remove(&id);
                            }
                            None => {
                                self.inner.show_snackbar(
                                    format!(
                                        "'{}' is not a valid value for this setting.",
                                        typed.trim()
                                    ),
                                    "Error",
                                );
                                self.inner.edit_text.insert(id, canonical.clone());
                            }
                        }
                    }
                    ui.memory_mut(|memory| memory.surrender_focus(edit_id));
                } else if resp.lost_focus()
                    && typed.trim() != canonical.trim()
                    && parse_value_input(ty, candidates, &typed).is_some()
                {
                    match parse_value_input(ty, candidates, &typed) {
                        Some(value) => self.inner.stage_value(id, value),
                        None => {
                            self.inner.edit_text.insert(id, canonical.clone());
                        }
                    }
                } else if resp.lost_focus()
                    && parse_value_input(ty, candidates, &typed).is_none()
                    && typed.trim() != canonical.trim()
                {
                    self.inner.edit_text.insert(id, canonical.clone());
                }
            }
        } else {
            // Free-form text edit inside the row: same explicit commit keys as
            // the dropdown variant, with loss-of-focus committing only text
            // that parses.
            let fresh_buffer = !self.inner.edit_text.contains_key(&id);
            let text = self.inner.edit_text.entry(id).or_insert_with(|| {
                current
                    .as_ref()
                    .map(SettingValue::compact)
                    .unwrap_or_else(|| "<not set>".to_owned())
            });
            // The value the user started editing from — snapshotted when the
            // editor opens, not per frame.
            let mut original =
                free_edit_baseline(&mut self.free_edit_original, id, text, fresh_buffer);
            let painter = &ui.painter_at(rect);
            painter.rect_filled(rect, 6.0, theme.input_bg);
            let resp = {
                let edit = egui::TextEdit::singleline(&mut *text)
                    .text_color(text_color)
                    .font(if matches!(ty, SettingType::Binary) {
                        FontId::new(hex_font_size, egui::FontFamily::Monospace)
                    } else if user_value {
                        FontId::new(row_font, egui::FontFamily::Name("Bold".into()))
                    } else {
                        FontId::new(row_font, egui::FontFamily::Proportional)
                    })
                    .frame(Frame::NONE.inner_margin(Margin {
                        left: VALUE_PADDING,
                        right: VALUE_PADDING,
                        top: 0,
                        bottom: 0,
                    }))
                    // Fill the row's height; the line itself is centered in it.
                    .min_size(Vec2::new(0.0, rect.height()))
                    .align(Align2::LEFT_CENTER)
                    .desired_width(rect.width() - 16.0);
                ui.place(rect, low_text_edit(edit))
            };
            // Clicking back into the field restarts the edit: the baseline
            // becomes whatever the buffer holds now, so leaving it untouched
            // never re-commits.
            if resp.gained_focus() {
                original = free_edit_baseline(
                    &mut self.free_edit_original,
                    id,
                    self.inner
                        .edit_text
                        .get(&id)
                        .map(String::as_str)
                        .unwrap_or_default(),
                    true,
                );
            }
            let focused = resp.has_focus();
            let typed_now = self.inner.edit_text.get(&id).cloned().unwrap_or_default();
            // Commit keys only act on text that differs from the value the
            // editor opened with — Enter on untouched text stages nothing.
            let changed = typed_now != original;
            let committed = (focused
                && changed
                && ui.input(|input| {
                    input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Tab)
                }))
                || (resp.lost_focus()
                    && changed
                    && SettingValue::parse_for_type(ty, &typed_now).is_ok());
            let valid = SettingValue::parse_for_type(ty, &typed_now).is_ok();
            painter.rect_stroke(
                rect,
                6.0,
                Stroke::new(
                    1.0,
                    if !valid {
                        theme.red
                    } else if resp.has_focus() {
                        theme.green
                    } else {
                        theme.border_strong
                    },
                ),
                egui::StrokeKind::Inside,
            );
            if resp.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                // Escape reverts even when the text would parse.
                self.inner.edit_text.insert(id, original.clone());
                self.free_edit_original = Some((id, original));
            } else if committed {
                let owned = self.inner.edit_text.get(&id).cloned().unwrap_or_default();
                self.inner.commit_text_value(id, ty, &owned);
                // The baseline follows whatever the buffer holds now (the
                // staged value on success, the typed text on a rejected
                // parse), so a later blur cannot re-commit unchanged text.
                if let Some(buffer) = self.inner.edit_text.get(&id) {
                    self.free_edit_original = Some((id, buffer.clone()));
                }
            } else if resp.lost_focus() && typed_now != original {
                // Clicking away with unparseable text reverts to the value the
                // editor opened with instead of leaving garbage staged in the
                // buffer (valid text already committed above).
                self.inner.edit_text.insert(id, original.clone());
                self.free_edit_original = Some((id, original));
            }
            if !valid {
                resp.on_hover_text(invalid_value_note(&typed_now));
            }
        }
    }

    // ------------------------------------------------------------------
    // Description panel
    // ------------------------------------------------------------------

    /// As high as the text needs in this window, up to a limit. Longer texts can be scrolled.
    fn description_height(&self, ui: &Ui, text: &str) -> f32 {
        if self.inner.profile_prefs.description_collapsed() {
            return DESCRIPTION_HEADER;
        }
        let width = ui.available_width() - 2.0 * (DESCRIPTION_MARGIN + DESCRIPTION_PADDING);
        let font = TextStyle::Body.resolve(ui.style());
        let text = ui
            .painter()
            .layout(text.to_owned(), font, Color32::PLACEHOLDER, width);
        let height = DESCRIPTION_HEADER + 1.0 + text.size().y.ceil() + DESCRIPTION_BOTTOM;
        height.min(DESCRIPTION_MAX_HEIGHT)
    }

    fn description_pane(&mut self, ui: &mut Ui, text: String, height: f32) {
        let theme = self.theme();
        let collapsed = self.inner.profile_prefs.description_collapsed();
        ui.add_space(DESCRIPTION_GAP);
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width() - 2.0 * DESCRIPTION_MARGIN, height),
            Sense::hover(),
        );
        let rect = rect.translate(Vec2::new(DESCRIPTION_MARGIN, 0.0));
        let painter = &ui.painter_at(rect.expand(2.0));
        painter.rect_filled(rect, 8.0, theme.panel_bg);

        let header = Rect::from_min_size(rect.min, Vec2::new(rect.width(), DESCRIPTION_HEADER));
        if description_header(ui, header, &theme, collapsed) {
            self.inner
                .profile_prefs
                .set_description_collapsed(!collapsed);
        }
        if collapsed {
            return;
        }
        let body_rect = Rect::from_min_max(
            Pos2::new(rect.left() + DESCRIPTION_PADDING, header.bottom() + 1.0),
            Pos2::new(
                rect.right() - DESCRIPTION_PADDING,
                rect.bottom() - DESCRIPTION_BOTTOM,
            ),
        );
        // Manual layout: a child Ui keeps the description out of the parent's
        // cursor, so the footer stays where the panel put it.
        let mut body = ui.new_child(UiBuilder::new().max_rect(body_rect));
        // egui keeps scroll areas at least 64 points high by default, which is
        // taller than this pane and painted long descriptions over the footer.
        egui::ScrollArea::vertical()
            .min_scrolled_height(0.0)
            .max_height(body_rect.height())
            .auto_shrink([false, true])
            .show(&mut body, |ui| {
                ui.add(Label::new(egui::RichText::new(text).color(theme.text_strong)).wrap());
            });
    }

    // ------------------------------------------------------------------
    // Footer
    // ------------------------------------------------------------------

    fn footer(&mut self, ui: &mut Ui) {
        let theme = self.theme();
        // Bottom-anchored panel: guarantees the footer sits flush with the
        // window bottom regardless of how much space the strips above used.
        egui::Panel::bottom("npi-footer-panel")
            .resizable(false)
            .exact_size(42.0)
            .frame(Frame::NONE)
            .show(ui, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::hover());
                ui.painter().rect_filled(rect, 0.0, theme.footer_bg);
                self.footer_content(ui, rect);
            });
    }

    /// `known_settings_text` unions both XML catalogs (~900 ids) into a set; that
    /// is far too much to redo on every repaint, so the result is memoized behind
    /// the metadata generation counter, which changes exactly when it could differ.
    fn known_settings_chip(&mut self) -> String {
        let generation = self.inner.profile_meta_service.generation();
        if self.known_settings_cache.0 != Some(generation) {
            let text = known_settings_text(&self.inner.profile_meta_service);
            self.known_settings_cache = (Some(generation), text);
        }
        self.known_settings_cache.1.clone()
    }

    fn footer_content(&mut self, ui: &mut Ui, rect: Rect) {
        let theme = self.theme();

        let mut chips_left: Vec<String> = Vec::new();
        let driver = match self.inner.driver_version {
            Some(version) => format!(
                "Driver: {:.2} ({})",
                version as f32 / 100.0,
                self.inner.driver_branch
            ),
            None => "Driver unavailable".to_owned(),
        };
        chips_left.push(driver);
        chips_left.push(format!(
            "{} profiles",
            self.inner
                .total_profile_count
                .max(self.inner.profiles.len())
        ));
        chips_left.push(self.known_settings_chip());
        if let Some(timestamp) = ota_timestamp() {
            chips_left.push(format!("OTA {timestamp}"));
        }

        let mut x = rect.left() + 12.0;
        for chip in &chips_left {
            x = footer_chip(ui, x, rect.center().y, chip, &theme) + 8.0;
        }

        // Modified-profiles chip opens a selection menu.
        if let Some(names) = &self.inner.modified_profiles
            && !names.is_empty()
        {
            let label = format!("{} modified profiles", names.len());
            let w = chip_width(ui, &label) + 24.0;
            let chip_rect =
                Rect::from_min_size(Pos2::new(x, rect.center().y - 13.0), Vec2::new(w, 26.0));
            let resp = ui
                .interact(
                    screen_edge_hit_rect(ui, chip_rect, rect),
                    Id::unique("modified-profiles-chip"),
                    Sense::click(),
                )
                .on_hover_text(
                    "User profiles and profiles with changed settings or added applications",
                );
            ui.painter().rect_filled(chip_rect, 13.0, theme.panel_bg);
            ui.painter().text(
                chip_rect.center(),
                Align2::CENTER_CENTER,
                &label,
                FontId::new(12.0, egui::FontFamily::Proportional),
                theme.text,
            );
            let mut open_profile: Option<String> = None;
            let mut open = self.inner.modified_menu_open;
            if resp.clicked() {
                open = !open;
            }
            if open
                && let Some(area_rect) = dropdown_on(
                    ui,
                    Id::unique("modified-profiles-popup"),
                    chip_rect,
                    420.0,
                    &theme,
                    PopupSide::Above,
                    |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(320.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                let current = self.inner.selected_profile.clone();
                                for name in names {
                                    let selected = is_same_profile(name, &current);
                                    if popup_row(ui, &theme, name, selected, 24.0).clicked() {
                                        open_profile = Some(name.clone());
                                    }
                                }
                            });
                    },
                )
                && dropdown_should_close(ui.ctx(), area_rect, resp.rect)
            {
                open = false;
            }
            self.inner.modified_menu_open = open && open_profile.is_none();
            if let Some(name) = open_profile {
                self.inner.select_profile(name);
                self.inner.modified_menu_open = false;
            }
            x = chip_rect.right() + 10.0;
        }

        // Snackbar / status message. Transient feedback renders as a pill so
        // it reads as an event; the persistent status and any lasting error
        // keep their own lines instead of overlapping it.
        let message_x = x + 4.0;
        let mut message_right = message_x;
        if let Some((message, kind, _)) = &self.inner.snackbar {
            let pill = kind == "Error";
            let color = if pill { theme.red } else { theme.green };
            let font = FontId::new(12.5, egui::FontFamily::Proportional);
            let text_w = ui
                .painter()
                .layout_no_wrap(message.clone(), font.clone(), color)
                .size()
                .x;
            let pill_w = (text_w + 28.0).min((rect.right() - message_x - 260.0).max(120.0) + 28.0);
            let pill_rect = Rect::from_min_size(
                Pos2::new(message_x, rect.center().y - 13.0),
                Vec2::new(pill_w, 26.0),
            );
            ui.painter().rect_filled(
                pill_rect,
                13.0,
                if pill {
                    theme.red.gamma_multiply(0.16)
                } else {
                    theme.green.gamma_multiply(0.16)
                },
            );
            ui.painter().rect_stroke(
                pill_rect,
                13.0,
                Stroke::new(1.0, color.gamma_multiply(0.6)),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                Pos2::new(pill_rect.left() + 14.0, rect.center().y),
                Align2::LEFT_CENTER,
                truncate_to_width(ui.painter(), message, font.clone(), pill_w - 28.0),
                font,
                color,
            );
            message_right = pill_rect.right() + 10.0;
        }
        {
            let status = &self.inner.status_note;
            if !status.is_empty() {
                ui.painter().text(
                    Pos2::new(message_right, rect.center().y),
                    Align2::LEFT_CENTER,
                    truncate_to_width(
                        ui.painter(),
                        status,
                        FontId::new(12.0, egui::FontFamily::Proportional),
                        (rect.right() - message_right - 260.0).max(120.0),
                    ),
                    FontId::new(12.0, egui::FontFamily::Proportional),
                    theme.text_dim,
                );
            }
        }
        if let Some(error) = &self.inner.error {
            ui.painter().text(
                Pos2::new(message_right, rect.top() + 9.0),
                Align2::LEFT_CENTER,
                truncate_to_width(
                    ui.painter(),
                    error,
                    FontId::new(11.5, egui::FontFamily::Proportional),
                    (rect.right() - message_right - 260.0).max(120.0),
                ),
                FontId::new(11.5, egui::FontFamily::Proportional),
                theme.red,
            );
        }

        // Right side: version chip + update pill.
        let version_text = format!("v{}", env!("CARGO_PKG_VERSION"));
        let version_w = chip_width(ui, &version_text) + 24.0;
        // Leaves room for the resize grip in the corner.
        let version_rect = Rect::from_min_size(
            Pos2::new(
                rect.right() - RESIZE_CORNER - 6.0 - version_w,
                rect.center().y - 13.0,
            ),
            Vec2::new(version_w, 26.0),
        );
        ui.painter().rect_filled(version_rect, 13.0, theme.panel_bg);
        ui.painter().text(
            version_rect.center(),
            Align2::CENTER_CENTER,
            version_text,
            FontId::new(12.0, egui::FontFamily::Name("Bold".into())),
            theme.text,
        );

        // Resize grip. The hot zone itself lives in handle_window_edge_resize;
        // this only makes the corner discoverable.
        if !is_maximized(ui.ctx()) {
            let grip = Rect::from_min_max(
                Pos2::new(rect.right() - RESIZE_CORNER, rect.bottom() - RESIZE_CORNER),
                rect.max,
            );
            let hovered = ui.rect_contains_pointer(grip);
            let color = if hovered { theme.text } else { theme.text_dim };
            for step in 0..3 {
                let inset = 4.0 + step as f32 * 4.5;
                ui.painter().line_segment(
                    [
                        Pos2::new(grip.right() - inset, grip.bottom() - 3.0),
                        Pos2::new(grip.right() - 3.0, grip.bottom() - inset),
                    ],
                    Stroke::new(1.4, color),
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Widget helpers
// ---------------------------------------------------------------------------

/// Options toggled from the source-filter flyout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilterFlag {
    ValueCommon,
    ValueDriver,
    ValueConstants,
    ValueReference,
    ValueScan,
    ShowActiveFromDisabled,
    ShowSettingId,
    MergeDistinct,
    AppListValues,
    RawValues,
    DevMode,
    RestoreDefaults,
}

fn flyout_header(ui: &mut Ui, theme: &NpiTheme, text: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    ui.painter().text(
        Pos2::new(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::new(10.5, egui::FontFamily::Name("Bold".into())),
        theme.text_dim,
    );
}

/// Small-caps section label shared by the About dialog sections.
fn about_section_label(ui: &mut Ui, theme: &NpiTheme, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .text_style(TextStyle::Name("BoldSmall".into()))
            .color(theme.green),
    );
}

/// The About dialog's update section: channel picker, automatic-check toggle,
/// status of the last check and a link to the release page when a newer
/// version exists. Mirrors upstream's `AboutViewModel` minus the in-place
/// installer, which this port intentionally does not ship.
fn about_updates_section(app: &mut InspectorApp, ui: &mut Ui, theme: &NpiTheme) {
    ui.label(
        egui::RichText::new("UPDATES")
            .text_style(TextStyle::Name("BoldSmall".into()))
            .color(theme.green),
    );
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Channel:")
                .color(theme.text_dim)
                .size(12.0),
        );
        for channel in [
            crate::settings::UpdateChannel::Release,
            crate::settings::UpdateChannel::Prerelease,
        ] {
            if menu_item_selected(
                ui,
                theme,
                channel.display_name(),
                app.settings.update_channel_value() == channel,
                100.0,
            ) {
                app.settings.set_update_channel(channel);
                app.dirty_settings = true;
                // A different channel invalidates the last result.
                app.update_status = None;
                app.start_update_check(ui.ctx());
            }
        }
    });
    if flyout_check(
        ui,
        theme,
        "Check for updates automatically at startup",
        !app.settings.disable_update_check,
    ) {
        app.settings.disable_update_check = !app.settings.disable_update_check;
        app.dirty_settings = true;
    }
    let checking = app.update_check.is_some();
    ui.horizontal(|ui| {
        let button = ui.add_enabled(
            !checking,
            egui::Button::new(if checking { "Checking…" } else { "Check now" }),
        );
        if button.clicked() {
            app.start_update_check(ui.ctx());
        }
        match &app.update_status {
            Some(status) if status.is_available() => {
                ui.label(egui::RichText::new("Update available").color(theme.gold));
            }
            Some(status) => {
                let label = match status {
                    crate::updates::UpdateStatus::UpToDate(_) => "Up to date",
                    _ => "Not checked",
                };
                let color = match status {
                    crate::updates::UpdateStatus::UpToDate(_) => theme.green,
                    _ => theme.text_dim,
                };
                ui.label(egui::RichText::new(label).color(color));
            }
            None => {
                ui.label(
                    egui::RichText::new(if checking {
                        "Checking…"
                    } else {
                        "Not checked"
                    })
                    .color(theme.text_dim),
                );
            }
        }
    });
    if let Some(status) = &app.update_status {
        ui.label(
            egui::RichText::new(status.message())
                .color(theme.text)
                .size(12.0),
        );
        if status.is_available()
            && let Some(release) = status.latest()
        {
            ui.hyperlink_to("Open the releases page", release.page_url.clone());
        }
    } else {
        ui.weak("Compares this build with this port's GitHub releases. Nothing is downloaded or installed.");
    }
}

/// Width that `flyout_check` needs for its label.
fn flyout_check_width(ui: &Ui, label: &str) -> f32 {
    30.0 + text_width(ui, label, 12.5) + 8.0
}

/// Left-aligned checkbox row of the filter flyout; returns true when clicked.
fn flyout_check(ui: &mut Ui, theme: &NpiTheme, label: &str, checked: bool) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
    let hovered = hovers(ui, rect);
    if hovered {
        ui.painter().rect_filled(rect, 4.0, theme.popup_hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let box_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 15.0, rect.center().y),
        Vec2::splat(14.0),
    );
    let painter = &ui.painter_at(rect);
    painter.rect_filled(
        box_rect,
        3.0,
        if checked {
            theme.green
        } else {
            Color32::TRANSPARENT
        },
    );
    painter.rect_stroke(
        box_rect,
        3.0,
        Stroke::new(
            1.0,
            if checked {
                theme.green
            } else {
                theme.border_strong
            },
        ),
        egui::StrokeKind::Inside,
    );
    if checked {
        icons::check(painter, shrink_rect(box_rect, 2.5), theme.green_dark);
    }
    let font = FontId::new(12.5, egui::FontFamily::Proportional);
    let text_x = rect.left() + 30.0;
    painter.text(
        Pos2::new(text_x, rect.center().y),
        Align2::LEFT_CENTER,
        truncate_to_width(painter, label, font.clone(), rect.right() - text_x - 8.0),
        font,
        if hovered {
            theme.text_strong
        } else {
            theme.text
        },
    );
    resp.clicked()
}

/// Distance from the vertical center of a text line to its baseline.
fn baseline_offset(painter: &egui::Painter, font: &FontId) -> f32 {
    let galley = painter.layout_no_wrap("0".to_owned(), font.clone(), Color32::WHITE);
    let baseline = galley
        .rows
        .first()
        .and_then(|row| row.glyphs.first().map(|glyph| row.pos.y + glyph.pos.y));
    baseline.map_or(0.0, |baseline| baseline - galley.size().y / 2.0)
}

/// Space between a column divider and the text that follows it.
const COLUMN_PADDING: f32 = 12.0;

/// Space between the left end of the field for a value and its text.
const VALUE_PADDING: i8 = 8;

/// A text field in a row of the list. The height that the style asks for is more than
/// the row has, which pushes the text below the middle.
fn low_text_edit(edit: egui::TextEdit<'_>) -> impl egui::Widget {
    |ui: &mut Ui| {
        ui.spacing_mut().interact_size.y = 0.0;
        ui.add(edit)
    }
}

/// Greatest height of the description box, which fits three lines.
const DESCRIPTION_MAX_HEIGHT: f32 = 100.0;
/// What stays visible when the box is collapsed.
const DESCRIPTION_HEADER: f32 = 29.0;
/// Extra space above the box.
const DESCRIPTION_GAP: f32 = 2.0;
/// Space left and right of the box, and inside it around the text.
const DESCRIPTION_MARGIN: f32 = 12.0;
const DESCRIPTION_PADDING: f32 = 16.0;
const DESCRIPTION_BOTTOM: f32 = 10.0;

/// Size of the draggable window corners. Bigger than the edge strip so the
/// bottom-right grip is comfortable to hit.
pub(crate) const RESIZE_CORNER: f32 = 20.0;

/// Horizontal space before the setting name text: row padding plus the state
/// icon and the favorite star. The sticky header aligns its "Setting" label to
/// this same offset so both stay on one vertical line.
const NAME_GUTTER: f32 = 68.0;

/// Minimum on-screen widths of the three columns.
const MIN_NAME_TEXT: f32 = 150.0;
const MIN_VALUE_TEXT: f32 = 200.0;
const MIN_HEX_WIDTH: f32 = 110.0;

/// Space between the hex values or section arrows and the right end of the rows.
const LIST_RIGHT_MARGIN: f32 = 8.0;

/// Width of the rows in the settings list, which has the scroll bar beside them.
fn list_width(ui: &Ui) -> f32 {
    ui.available_width() - ui.spacing().scroll.allocated_width()
}

/// Width reserved on every row between the value editor and the hex column for
/// the undo affordance, so selection never shifts the value column.
const UNDO_SLOT: f32 = 52.0;

/// Derived settings-list column geometry: the pixel boundaries for the
/// name|value and value|hex dividers. Computed once per layout pass and shared
/// by the sticky header, the rows and auto-fit.
#[derive(Debug, Clone, Copy)]
struct ColumnLayout {
    width: f32,
    name_boundary: f32,
    hex_boundary: f32,
    value_x: f32,
    value_right: f32,
}

/// Single clamp math for every consumer of the column widths. `rect_left` is the
/// list's left edge, `name_width` reaches from there to the name|value divider,
/// `hex_width` from the value|hex divider to the right edge.
fn column_boundaries(
    rect_left: f32,
    total_width: f32,
    name_width: f32,
    hex_width: f32,
) -> ColumnLayout {
    let width = total_width.max(320.0);
    let min_name = NAME_GUTTER + MIN_NAME_TEXT;
    // `max` before `min` also turns a corrupt NaN into the minimum.
    let max_hex = (width - min_name - MIN_VALUE_TEXT).max(MIN_HEX_WIDTH);
    let hex_width = hex_width.max(MIN_HEX_WIDTH).min(max_hex);
    let max_name = (width - hex_width - MIN_VALUE_TEXT).max(min_name);
    let name_width = name_width.max(min_name).min(max_name);
    let name_boundary = rect_left + name_width;
    let hex_boundary = (rect_left + width - hex_width).max(name_boundary);
    ColumnLayout {
        width,
        name_boundary,
        hex_boundary,
        value_x: name_boundary + COLUMN_PADDING,
        value_right: hex_boundary - UNDO_SLOT,
    }
}

/// Grab area of a column divider. It must sense clicks as well: with drags only,
/// egui never reports the double-click that auto-fits the column.
fn column_handle(ui: &Ui, rect: Rect, id: Id) -> egui::Response {
    ui.interact(rect, id, Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        .on_hover_text("Drag to resize — double-click to auto-fit")
}

/// One entry of the flattened, virtualized settings list. Heights come from
/// the active `Density` rather than constants so Compact actually compacts.
enum ListEntry {
    Header { group: String, collapsed: bool },
    Row(u32),
}

impl ListEntry {
    fn height(&self, density: Density) -> f32 {
        match self {
            Self::Header { .. } => density.header_height(),
            Self::Row(_) => density.row_height(),
        }
    }
}

/// Whether the pointer is over `rect` and could click it. While the pointer drags something
/// that was pressed elsewhere, such as a scroll bar, nothing else lights up below it.
fn hovers(ui: &Ui, rect: Rect) -> bool {
    let pressed_elsewhere = ui.input(|input| {
        let origin = input.pointer.press_origin();
        origin.is_some_and(|origin| input.pointer.any_down() && !rect.contains(origin))
    });
    ui.rect_contains_pointer(rect) && !pressed_elsewhere && ui.ctx().dragged_id().is_none()
}

/// The x at the end of a search field that has text; returns whether it was clicked.
fn clear_button(ui: &mut Ui, field: Rect, theme: &NpiTheme) -> bool {
    let rect = Rect::from_center_size(
        Pos2::new(field.right() - 18.0, field.center().y),
        Vec2::splat(20.0),
    );
    let resp = ui
        .interact(rect, Id::unique("clear-search"), Sense::click())
        .on_hover_text("Clear search (Esc)");
    let painter = &ui.painter_at(field);
    let color = if hovers(ui, rect) {
        // The field below asks for the text cursor.
        ui.set_cursor_icon(egui::CursorIcon::Default);
        painter.circle_filled(rect.center(), 9.0, theme.input_bg_hover);
        theme.text_strong
    } else {
        theme.text_dim
    };
    icons::close_x(painter, shrink_rect(rect, 6.0), color);
    resp.clicked()
}

fn shrink_rect(rect: Rect, amount: f32) -> Rect {
    rect.shrink(amount)
}

/// A self-managed dropdown `Area` below `anchor`; returns the area rect while
/// the content was shown (for outside-click detection).
/// Which side of the anchor a popup opens on. Footer-anchored popups open
/// upward — below the fold they would render off-window and get clipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PopupSide {
    Below,
    Above,
}

fn dropdown<R>(
    ui: &mut Ui,
    id: Id,
    anchor: Rect,
    width: f32,
    theme: &NpiTheme,
    content: impl FnOnce(&mut Ui) -> R,
) -> Option<Rect> {
    dropdown_on(ui, id, anchor, width, theme, PopupSide::Below, content)
}

/// A self-managed dropdown `Area` below (or above) `anchor`; returns the area
/// rect while the content was shown (for outside-click detection).
fn dropdown_on<R>(
    ui: &mut Ui,
    id: Id,
    anchor: Rect,
    width: f32,
    theme: &NpiTheme,
    side: PopupSide,
    content: impl FnOnce(&mut Ui) -> R,
) -> Option<Rect> {
    let frame = Frame::popup(ui.style())
        .fill(theme.popup_bg)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(8.0)
        .inner_margin(Margin {
            left: 6,
            right: 6,
            top: 6,
            bottom: 6,
        })
        .shadow(egui::Shadow {
            offset: [0, 4],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(90),
        });
    let mut area = egui::Area::new(id).order(egui::Order::Foreground);
    area = match side {
        PopupSide::Below => area.fixed_pos(Pos2::new(anchor.left(), anchor.bottom() + 4.0)),
        PopupSide::Above => area
            .fixed_pos(Pos2::new(anchor.left(), anchor.top() - 4.0))
            .pivot(Align2::LEFT_BOTTOM),
    };
    let response = area.show(ui.ctx(), |ui| {
        frame.show(ui, |ui| {
            // The window edge is not near.
            ui.spacing_mut().scroll.bar_outer_margin = 0.0;
            // Without a maximum, rows fill the 600 points that egui offers every area.
            ui.set_width(width);
            content(ui);
        })
    });
    Some(response.response.rect)
}

/// The open list of a setting's values.
#[derive(Debug)]
pub(crate) struct ValueMenu {
    id: u32,
    is_new: bool,
    /// Entry chosen with the wheel or the arrow keys. A click anywhere takes it, unless the
    /// pointer has been moved to another entry afterwards.
    pick: Option<usize>,
    /// When the pick was last moved, in seconds.
    picked_at: f64,
    /// Height of the pointer when the list was opened or the pick was last moved.
    pointer_from: Option<f32>,
    /// Entry the pointer was last over.
    hovered: Option<usize>,
    /// Part of a wheel step, from touchpads and wheels that report less than one.
    wheel: f32,
    /// Part of the entries that the last frame has shown.
    shown: egui::Rangef,
    /// Distance from one entry to the next.
    pitch: f32,
}

impl ValueMenu {
    fn new(id: u32) -> Self {
        Self {
            id,
            is_new: true,
            pick: None,
            picked_at: f64::NEG_INFINITY,
            pointer_from: None,
            hovered: None,
            wheel: 0.0,
            shown: egui::Rangef::new(0.0, MENU_HEIGHT),
            pitch: MENU_ROW_HEIGHT,
        }
    }

    /// Entries to move down because of new wheel movement; negative for up.
    fn wheel_steps(&mut self, ctx: &egui::Context) -> isize {
        const ENTRY_HEIGHT: f32 = MENU_ROW_HEIGHT;
        let moved: f32 = ctx.input(|input| {
            input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                        ..
                    } if !modifiers.command => Some(match unit {
                        egui::MouseWheelUnit::Point => delta.y / ENTRY_HEIGHT,
                        egui::MouseWheelUnit::Line => delta.y,
                        egui::MouseWheelUnit::Page => delta.y * MENU_HEIGHT / ENTRY_HEIGHT,
                    }),
                    _ => None,
                })
                .sum()
        });
        self.wheel -= moved;
        let steps = self.wheel.trunc();
        self.wheel -= steps;
        steps as isize
    }
}

const MENU_ROW_HEIGHT: f32 = 26.0;
const MENU_HEIGHT: f32 = 380.0;

struct MenuResult {
    chosen: Option<usize>,
    close: bool,
}

fn show_value_menu(
    ui: &mut Ui,
    anchor: Rect,
    theme: &NpiTheme,
    menu: &mut ValueMenu,
    labels: &[&str],
    current: Option<usize>,
) -> MenuResult {
    /// Seconds after a wheel step in which the wheel still counts as turning.
    const TURNING: f64 = 0.3;
    /// How far up or down the pointer must be moved to be meant. A hand that turns the wheel or
    /// clicks also moves the mouse a little, which must not change the selection.
    const MEANT: f32 = 2.0 * MENU_ROW_HEIGHT;
    let ctx = ui.ctx().clone();
    let now = ctx.input(|input| input.time);
    let turning = menu.pick.is_some() && now - menu.picked_at < TURNING;
    let popup_id = Id::unique(("value-combo-popup", menu.id));
    let pointer = ctx.pointer_latest_pos();
    // Where the list was in the last frame. There is none yet when it has just been opened.
    let area = ctx.memory(|memory| memory.area_rect(popup_id));
    let area = area.filter(|_| !menu.is_new);
    let on_list = pointer.is_some_and(|pointer| area.is_some_and(|area| area.contains(pointer)));

    // The wheel belongs to the open list, wherever the pointer is.
    let mut steps = menu.wheel_steps(&ctx);
    ctx.input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
    if !menu.is_new {
        ctx.input(|input| {
            steps += isize::from(input.key_pressed(egui::Key::ArrowDown));
            steps -= isize::from(input.key_pressed(egui::Key::ArrowUp));
        });
    }
    if menu.pointer_from.is_none() {
        menu.pointer_from = pointer.map(|pointer| pointer.y);
    }
    let meant = !turning
        && pointer.is_some_and(|pointer| {
            let from = menu.pointer_from.unwrap_or(pointer.y);
            (pointer.y - from).abs() > MEANT
        });
    if on_list && meant {
        menu.pick = None;
    }
    if !on_list {
        menu.hovered = None;
    }
    if steps != 0 {
        let last = labels.len() as isize - 1;
        let start = menu.pick.or(menu.hovered.filter(|_| meant)).or(current);
        let start = start.map_or(-1, |index| index as isize);
        menu.pick = Some((start + steps).clamp(0, last) as usize);
        menu.picked_at = now;
        menu.pointer_from = pointer.map(|pointer| pointer.y);
    }
    if turning || steps != 0 {
        // The pointer may have come to rest on another entry by then.
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(TURNING));
    }

    let row_pitch = MENU_ROW_HEIGHT + ui.spacing().item_spacing.y;
    let needed = (labels.len() as f32 * row_pitch).min(MENU_HEIGHT) + 20.0;
    let window = ctx.content_rect();
    let (above, below) = (
        anchor.top() - window.top(),
        window.bottom() - anchor.bottom(),
    );
    let side = if below < needed && above > below {
        PopupSide::Above
    } else {
        PopupSide::Below
    };
    let width = anchor.width().max(240.0);
    let mut chosen = None;
    let mut on_entries = false;
    // The list must be in its new place already in this frame, otherwise the pick is outside of
    // it for a moment. `scroll_to_rect` only counts from the next frame on.
    let offset = menu.pick.filter(|_| steps != 0).map(|pick| {
        let top = pick as f32 * menu.pitch;
        let bottom = top + MENU_ROW_HEIGHT;
        let shown = menu.shown;
        if bottom > shown.max {
            bottom - shown.span()
        } else {
            shown.min.min(top)
        }
    });
    let area = dropdown_on(ui, popup_id, anchor, width, theme, side, |ui| {
        let mut entries = egui::ScrollArea::vertical()
            .max_height(MENU_HEIGHT)
            .auto_shrink([false, true])
            // The wheel moves the pick, and the list follows it.
            .scroll_source(egui::containers::scroll_area::ScrollSource {
                mouse_wheel: false,
                ..Default::default()
            });
        if let Some(offset) = offset {
            entries = entries.vertical_scroll_offset(offset);
        }
        let entries = entries.show(ui, |ui| {
            let mut first = 0.0;
            for (index, label) in labels.iter().enumerate() {
                let is_current = current == Some(index);
                let lit = menu.pick.map(|pick| pick == index);
                let width = ui.available_width();
                let row = popup_row_lit(ui, theme, label, is_current, width, MENU_ROW_HEIGHT, lit);
                if index == 0 {
                    first = row.rect.top();
                } else {
                    menu.pitch = (row.rect.top() - first) / index as f32;
                }
                if row.clicked() {
                    chosen = Some(index);
                }
                if hovers(ui, row.rect) {
                    menu.hovered = Some(index);
                }
                let still = egui::style::ScrollAnimation::none();
                if menu.is_new && is_current {
                    ui.scroll_to_rect_animation(row.rect, Some(egui::Align::Center), still);
                }
            }
        });
        let top = entries.state.clamped_offset().y;
        menu.shown = egui::Rangef::new(top, top + entries.inner_rect.height());
        on_entries = on_list && pointer.is_some_and(|pos| entries.inner_rect.contains(pos));
    });
    if menu.pick.is_some() {
        shield(&ctx);
        // Only the scroll bar and the edge of the list keep their clicks.
        if (on_entries || !on_list) && ctx.input(|input| input.pointer.primary_clicked()) {
            chosen = menu.pick;
        }
    }
    let close = !menu.is_new && area.is_some_and(|area| dropdown_should_close(&ctx, area, anchor));
    menu.is_new = false;
    MenuResult { chosen, close }
}

/// Keeps clicks away from everything below the popups.
fn shield(ctx: &egui::Context) {
    let window = ctx.content_rect();
    egui::Area::new(Id::unique("popup-shield"))
        .order(egui::Order::Middle)
        .fixed_pos(window.min)
        .show(ctx, |ui| {
            ui.allocate_response(window.size(), Sense::click_and_drag())
        });
}

/// Escape and a right click anywhere close a list without taking an entry, any other click only
/// outside of the list and of what has opened it.
fn dropdown_should_close(ctx: &egui::Context, area_rect: Rect, anchor_rect: Rect) -> bool {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.pointer.secondary_clicked()) {
        return true;
    }
    if ctx.input(|i| i.pointer.any_click())
        && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
        && !area_rect.contains(pos)
        && !anchor_rect.contains(pos)
    {
        return true;
    }
    false
}

/// Title of the description box. The whole line collapses or opens it; returns whether it was
/// clicked.
fn description_header(ui: &mut Ui, rect: Rect, theme: &NpiTheme, collapsed: bool) -> bool {
    let resp = ui.interact(rect, Id::unique("description-header"), Sense::click());
    let hovered = hovers(ui, rect);
    ui.painter().text(
        Pos2::new(rect.left() + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        "DESCRIPTION",
        FontId::new(11.0, egui::FontFamily::Name("Bold".into())),
        theme.green,
    );
    let arrow_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 20.0, rect.center().y),
        Vec2::splat(13.0),
    );
    let color = if hovered {
        theme.text_strong
    } else {
        theme.text_dim
    };
    // The arrow points to where the edge of the box will go.
    if collapsed {
        icons::chevron_up(ui.painter(), arrow_rect, color);
    } else {
        icons::chevron_down(ui.painter(), arrow_rect, color);
    }
    let clicked = resp.clicked();
    resp.on_hover_text(if collapsed {
        "Show the description"
    } else {
        "Collapse the description"
    })
    .on_hover_cursor(egui::CursorIcon::PointingHand);
    clicked
}

/// Clickable favorite star of a profile; returns whether it was clicked. With
/// `visible` off, only favorites show a star, which keeps long lists calm.
fn favorite_star(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    theme: &NpiTheme,
    favorite: bool,
    visible: bool,
) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let hovered = hovers(ui, rect);
    if favorite || visible || hovered {
        let color = if favorite {
            theme.gold
        } else if hovered {
            theme.text
        } else {
            theme.text_dim
        };
        icons::star(ui.painter(), shrink_rect(rect, 4.0), color);
    }
    let clicked = resp.clicked();
    resp.on_hover_text(if favorite {
        "Remove from favorites (Ctrl+D)"
    } else {
        "Add to favorites (Ctrl+D)"
    })
    .on_hover_cursor(egui::CursorIcon::PointingHand);
    clicked
}

/// State of the search for installed games, below the "Installed" list.
fn installed_games_note(ui: &mut Ui, theme: &NpiTheme, games: &GameLibrary, nothing_listed: bool) {
    let note = |text: String| egui::RichText::new(text).color(theme.text_dim).size(12.0);
    if games.is_searching() {
        ui.label(note("Looking for installed games…".into()));
    } else if let Some(error) = games.error() {
        ui.label(note(format!(
            "Installed games could not be matched: {error}"
        )));
    } else if nothing_listed {
        ui.label(note(
            "No installed game with a driver profile found.".into(),
        ));
    }
    let missing = games.without_profile();
    if !missing.is_empty() {
        let (count, plural) = (missing.len(), if missing.len() == 1 { "" } else { "s" });
        ui.label(note(format!(
            "{count} installed game{plural} without a driver profile (hover for names)"
        )))
        .on_hover_text(missing.join("\n"));
    }
}

/// One profile in the picker. Returns the row's response and whether the star was
/// clicked; the global profile has no star.
#[allow(clippy::too_many_arguments)]
fn picker_row(
    ui: &mut Ui,
    theme: &NpiTheme,
    entry: &PickerEntry,
    height: f32,
    selected: bool,
    picked: bool,
    favorite: bool,
    launchers: Option<&str>,
    modified: bool,
) -> (egui::Response, bool) {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let highlighted = picked || hovers(ui, rect);
    if highlighted || selected {
        let fill = if highlighted {
            theme.popup_hover
        } else {
            theme.panel_bg
        };
        ui.painter().rect_filled(rect, 4.0, fill);
    }
    // Upstream tags every entry with its profile kind.
    let (icon, color): (Icon, _) = match entry.kind {
        ProfileKind::Global => (icons::globe, GLOBAL_PROFILE_BLUE),
        ProfileKind::User => (icons::person, theme.text_strong),
        ProfileKind::Predefined => (icons::chip, theme.green),
    };
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 14.0, rect.center().y),
        Vec2::splat(15.0),
    );
    icon(ui.painter(), icon_rect, color);
    let (family, color) = if selected {
        (egui::FontFamily::Name("Bold".into()), theme.green)
    } else {
        (egui::FontFamily::Proportional, theme.text_strong)
    };
    let font = FontId::new(13.5, family);
    // Installed games name their launcher in front of the star. The global profile is
    // always in its place, so it needs no explanation.
    let mut name_width = rect.width() - 64.0;
    let modified = (modified && entry.kind != ProfileKind::Global).then_some("Modified");
    let tags: Vec<&str> = modified.into_iter().chain(launchers).collect();
    if !tags.is_empty() {
        let label = ui.painter().text(
            Pos2::new(rect.right() - 34.0, rect.center().y),
            Align2::RIGHT_CENTER,
            tags.join(" · "),
            FontId::new(11.5, egui::FontFamily::Proportional),
            theme.text_dim,
        );
        name_width -= label.width() + 10.0;
    }
    let text = truncate_to_width(ui.painter(), &entry.name, font.clone(), name_width);
    ui.painter().text(
        Pos2::new(rect.left() + 28.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        color,
    );
    let star_clicked = entry.kind != ProfileKind::Global && {
        let star_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 18.0, rect.center().y),
            Vec2::splat(22.0),
        );
        favorite_star(
            ui,
            Id::unique(("picker-favorite", &entry.name)),
            star_rect,
            theme,
            favorite,
            highlighted,
        )
    };
    (resp, star_clicked)
}

/// One row of a popup list (menus, combo dropdowns, pickers).
///
/// Rows are left-aligned and highlight under the pointer, so the keyboard and
/// mouse pre-selection look identical to the original application. `Label`
/// widgets were previously used here, which centered the text and left hovering
/// without any feedback.
fn popup_row(
    ui: &mut Ui,
    theme: &NpiTheme,
    text: &str,
    selected: bool,
    height: f32,
) -> egui::Response {
    let width = ui.available_width();
    popup_row_sized(ui, theme, text, selected, width, height)
}

fn popup_row_sized(
    ui: &mut Ui,
    theme: &NpiTheme,
    text: &str,
    selected: bool,
    width: f32,
    height: f32,
) -> egui::Response {
    popup_row_lit(ui, theme, text, selected, width, height, None)
}

/// With `lit`, the caller decides about the highlight instead of the pointer.
fn popup_row_lit(
    ui: &mut Ui,
    theme: &NpiTheme,
    text: &str,
    selected: bool,
    width: f32,
    height: f32,
    lit: Option<bool>,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hovered = lit.unwrap_or_else(|| hovers(ui, rect));
    if hovered {
        let fill = theme.green.gamma_multiply(0.22);
        ui.painter().rect_filled(rect, 4.0, fill);
    } else if selected && lit.is_none() {
        ui.painter().rect_filled(rect, 4.0, theme.panel_bg);
    }
    let font = if selected {
        FontId::new(13.5, egui::FontFamily::Name("Bold".into()))
    } else {
        FontId::new(13.5, egui::FontFamily::Proportional)
    };
    let color = if selected {
        theme.green
    } else if hovered {
        theme.text_strong
    } else {
        theme.text
    };
    let painter = &ui.painter_at(rect);
    painter.text(
        Pos2::new(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        truncate_to_width(painter, text, font.clone(), rect.width() - 16.0),
        font,
        color,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Width of a menu that fits its entries.
fn menu_width(ui: &Ui, labels: &[&str]) -> f32 {
    let widths = labels.iter().map(|label| text_width(ui, label, 13.5));
    widths.fold(0.0, f32::max) + 16.0
}

/// Whole points with some room, so that rounding never shortens the text.
fn text_width(ui: &Ui, text: &str, size: f32) -> f32 {
    let font = FontId::new(size, egui::FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    galley.size().x.ceil() + 1.0
}

fn menu_item(ui: &mut Ui, theme: &NpiTheme, label: &str) -> bool {
    popup_row(ui, theme, label, false, 26.0).clicked()
}

/// Radio-style menu entry; `width` keeps it compact inside horizontal rows.
fn menu_item_selected(
    ui: &mut Ui,
    theme: &NpiTheme,
    label: &str,
    selected: bool,
    width: f32,
) -> bool {
    let text = if selected {
        format!("● {label}")
    } else {
        format!("○ {label}")
    };
    popup_row_sized(ui, theme, &text, selected, width, 26.0).clicked()
}

fn menu_separator(ui: &mut Ui, theme: &NpiTheme) {
    ui.add_space(4.0);
    ui.painter().line_segment(
        [
            Pos2::new(ui.cursor().left(), ui.cursor().top()),
            Pos2::new(ui.cursor().left() + ui.available_width(), ui.cursor().top()),
        ],
        Stroke::new(1.0, theme.border),
    );
    ui.add_space(4.0);
}

/// A toolbar-style button drawn at an absolute position; returns the response.
///
/// `tooltip` keeps icon-only (compact) buttons explainable: the visible label
/// disappears below ~1100 pt but the hover text must not.
#[allow(clippy::too_many_arguments)]
fn toolbar_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    tooltip: &str,
    enabled: bool,
    x: f32,
    y_center: f32,
    theme: &NpiTheme,
) -> egui::Response {
    let font = toolbar_font(false);
    toolbar_button_with_font(ui, icon, label, tooltip, enabled, x, y_center, theme, font)
}

/// Bold for a button that waits to be used.
fn toolbar_font(bold: bool) -> FontId {
    let family = if bold {
        egui::FontFamily::Name("Bold".into())
    } else {
        egui::FontFamily::Proportional
    };
    FontId::new(13.0, family)
}

#[allow(clippy::too_many_arguments)]
fn toolbar_button_with_font(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    tooltip: &str,
    enabled: bool,
    x: f32,
    y_center: f32,
    theme: &NpiTheme,
    font: FontId,
) -> egui::Response {
    let icon_size = 17.0;
    let color_measure = if enabled { theme.text } else { theme.text_dim };
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), color_measure)
        .size()
        .x;
    let width = icon_size + 8.0 + text_w + 20.0;
    let rect = Rect::from_min_size(Pos2::new(x, y_center - 16.0), Vec2::new(width, 32.0));
    // A disabled button must not report clicks: several call sites act on
    // `clicked()` without re-checking their own enable condition. The id is
    // derived from the (stable) tooltip rather than the position or visible
    // label so compact mode and layout shifts never recycle an id.
    let resp = ui
        .interact(
            rect,
            Id::unique(("tb", tooltip)),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        )
        .on_hover_cursor(if enabled {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::NotAllowed
        });
    let hovered = enabled && hovers(ui, rect);
    let pressed = hovered && ui.input(|i| i.pointer.primary_down());
    if hovered {
        ui.painter().rect_filled(
            rect,
            6.0,
            if pressed {
                theme.input_bg_open
            } else {
                theme.input_bg_hover
            },
        );
    }
    let color = if !enabled {
        // `text_dim` alone is hardly darker than the text of the other buttons.
        theme.text_dim.gamma_multiply(0.55)
    } else if hovered || font.family != egui::FontFamily::Proportional {
        theme.text_strong
    } else {
        theme.text
    };
    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, y_center - icon_size / 2.0),
        Vec2::splat(icon_size),
    );
    icon(ui.painter(), icon_rect, color);
    if !label.is_empty() {
        ui.painter().text(
            Pos2::new(rect.left() + 10.0 + icon_size + 8.0, y_center),
            Align2::LEFT_CENTER,
            label,
            font,
            color,
        );
    }
    // Icon-only compact buttons still explain themselves on hover, and a
    // disabled button says why it is unavailable.
    if enabled || tooltip.is_empty() {
        resp.on_hover_text(tooltip.to_owned())
    } else {
        // Said about the button itself, not about what the tooltip explains below.
        let (title, rest) = tooltip.split_at(tooltip.find('\n').unwrap_or(tooltip.len()));
        resp.on_hover_text(format!("{title} (unavailable){rest}"))
    }
}

/// Measures a toolbar button's width without drawing it.
fn button_width(ui: &mut Ui, label: &str, font: &FontId, theme: &NpiTheme) -> f32 {
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), theme.text)
        .size()
        .x;
    17.0 + 8.0 + text_w + 20.0
}

/// A small round-rect icon button used in the title bar.
/// Button fill for the title bar, which is dark in every theme. The normal input
/// colors are white in the light themes and would hide its light icons.
fn titlebar_tint(theme: &NpiTheme, strength: f32) -> Color32 {
    theme.titlebar_text.gamma_multiply(strength)
}

fn title_icon_button(
    ui: &mut Ui,
    rect: Rect,
    bar: Rect,
    theme: &NpiTheme,
    tooltip: &str,
    enabled: bool,
) -> egui::Response {
    let hit = screen_edge_hit_rect(ui, rect, bar);
    let (sense, cursor) = if enabled {
        (Sense::click(), egui::CursorIcon::PointingHand)
    } else {
        (Sense::hover(), egui::CursorIcon::NotAllowed)
    };
    let resp = ui
        .interact(
            hit,
            Id::unique(("icon-btn", rect.left() as i32, rect.top() as i32)),
            sense,
        )
        .on_hover_text(tooltip)
        .on_hover_cursor(cursor);
    if enabled && hovers(ui, hit) {
        ui.painter()
            .rect_filled(rect, 6.0, titlebar_tint(theme, 0.16));
    } else {
        ui.painter()
            .rect_filled(rect, 6.0, titlebar_tint(theme, 0.07));
        ui.painter().rect_stroke(
            rect,
            6.0,
            Stroke::new(1.0, titlebar_tint(theme, 0.14)),
            egui::StrokeKind::Inside,
        );
    }
    resp
}

/// Clickable part of a window control. The strip that resizes a window that is
/// not maximized has priority over the controls.
fn window_button_hit_rect(ui: &Ui, rect: Rect) -> Rect {
    if is_maximized(ui.ctx()) {
        return rect;
    }
    let window = ui.ctx().content_rect();
    let inside = Rect::from_min_max(
        window.min + Vec2::splat(RESIZE_EDGE),
        window.max - Vec2::splat(RESIZE_EDGE),
    );
    rect.intersect(inside)
}

/// Clickable part of any other control near the top or bottom edge: reaches the
/// screen border when the window is maximized, so it can be hit without aiming.
fn screen_edge_hit_rect(ui: &Ui, rect: Rect, bar: Rect) -> Rect {
    if !is_maximized(ui.ctx()) {
        return rect;
    }
    let window = ui.ctx().content_rect();
    let mut hit = rect;
    if bar.top() <= window.top() {
        hit.min.y = window.top();
    }
    if bar.bottom() >= window.bottom() {
        hit.max.y = window.bottom();
    }
    hit
}

struct WindowControl {
    clicked: bool,
    lit: bool,
}

/// Minimize, maximize or close. Like in other windows, only the places of the press and
/// the release count: egui sees no click if the pointer moved or was held for long.
fn window_control(ui: &mut Ui, rect: Rect, hover_fill: Color32) -> WindowControl {
    let hit = window_button_hit_rect(ui, rect);
    let id = Id::unique(("win-btn", rect.left() as i32));
    // Without a sense for drags, the title bar below would move the window.
    let resp = ui
        .interact(hit, id, Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::Default);
    let held = resp.is_pointer_button_down_on();
    let was_held = ui.data_mut(|data| {
        let was_held = data.get_temp(id).unwrap_or(false);
        data.insert_temp(id, held);
        was_held
    });
    let over = ui.rect_contains_pointer(hit);
    let released = ui.input(|input| input.pointer.primary_released());
    let lit = (held && over) || hovers(ui, hit);
    if lit {
        ui.painter().rect_filled(rect, 0.0, hover_fill);
    }
    WindowControl {
        clicked: resp.clicked() || (was_held && released && over),
        lit,
    }
}

fn separator(ui: &mut Ui, x: f32, y_center: f32, theme: &NpiTheme) {
    ui.painter().line_segment(
        [Pos2::new(x, y_center - 8.0), Pos2::new(x, y_center + 8.0)],
        Stroke::new(1.0, theme.border),
    );
}

fn footer_chip(ui: &mut Ui, x: f32, y_center: f32, text: &str, theme: &NpiTheme) -> f32 {
    let w = chip_width(ui, text) + 24.0;
    let rect = Rect::from_min_size(Pos2::new(x, y_center - 13.0), Vec2::new(w, 26.0));
    ui.painter().rect_filled(rect, 13.0, theme.panel_bg);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::new(12.0, egui::FontFamily::Proportional),
        theme.text,
    );
    rect.right()
}

fn chip_width(ui: &Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(
            text.to_owned(),
            FontId::new(12.0, egui::FontFamily::Proportional),
            Color32::WHITE,
        )
        .size()
        .x
}

/// Ellipsizes `text` so it fits `max_width`.
///
/// Text width grows monotonically with the kept prefix length, so the fit point
/// is found by binary search over character counts: O(log n) layout passes
/// instead of one per dropped character. That matters because this runs for
/// every visible row's name *and* value on every frame, and scan-sourced value
/// labels carry the full list of profile names a value was observed in — easily
/// thousands of characters.
fn truncate_to_width(painter: &egui::Painter, text: &str, font: FontId, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let width_of = |value: &str| {
        painter
            .layout_no_wrap(value.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    if width_of(text) <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    // Build the candidate that keeps `keep` characters plus the ellipsis.
    let candidate = |keep: usize| -> String {
        let mut kept: &[char] = &chars[..keep];
        while let Some((last, rest)) = kept.split_last() {
            if *last == ' ' {
                kept = rest;
            } else {
                break;
            }
        }
        kept.iter().collect::<String>() + "…"
    };
    // Largest `keep` in 0..chars.len() whose candidate still fits.
    let (mut low, mut high) = (0usize, chars.len());
    while low < high {
        let mid = (low + high).div_ceil(2);
        if width_of(&candidate(mid)) <= max_width {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    candidate(low)
}

/// `DrsUtil.TryParse{Dword,Qword,Binary}SettingValue` parity for the editable
/// value cell: a predefined value's name wins, otherwise the text is parsed by
/// the setting's type (`0x…`, `0x… trailing comment`, decimal, `AA-BB` bytes).
fn parse_value_input(
    ty: SettingType,
    candidates: &[DropdownOption],
    text: &str,
) -> Option<SettingValue> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(option) = candidates
        .iter()
        .find(|option| option.display_text.trim() == trimmed || option.text.trim() == trimmed)
    {
        return option.to_setting_value(ty);
    }
    match ty {
        SettingType::Dword => crate::drs_util::try_parse_dword(trimmed).map(SettingValue::Dword),
        SettingType::Qword => crate::drs_util::try_parse_qword(trimmed).map(SettingValue::Qword),
        SettingType::Binary => {
            crate::drs_util::parse_binary_by_input_safe(trimmed).map(SettingValue::Binary)
        }
        SettingType::AnsiString => Some(SettingValue::AnsiString(text.to_owned())),
        SettingType::WideString => Some(SettingValue::WideString(text.to_owned())),
    }
}

fn setting_value_from_kind(kind: &crate::meta::SourcedValueKind) -> SettingValue {
    use crate::meta::SourcedValueKind as K;
    match kind {
        K::Dword(v) => SettingValue::Dword(*v),
        K::Qword(v) => SettingValue::Qword(*v),
        K::String(s) => SettingValue::WideString(s.clone()),
        K::Binary(bytes) => SettingValue::Binary(bytes.clone()),
    }
}

fn raw_value_text_of(value: Option<&SettingValue>) -> String {
    match value {
        Some(SettingValue::Dword(v)) => format!("0x{v:08X}"),
        Some(SettingValue::Qword(v)) => format!("0x{v:016X}"),
        Some(SettingValue::WideString(text) | SettingValue::AnsiString(text)) => text.clone(),
        Some(SettingValue::Binary(bytes)) => crate::drs_util::binary_string(bytes),
        None => String::new(),
    }
}

/// The text the free-form value editor started from, for blur-commit and
/// Escape-revert comparisons. Refreshed only when editing (re)begins for this
/// row — `refresh` (fresh buffer or the field regaining focus) or when the
/// tracked id differs. Refreshing per frame instead would make
/// `typed != original` true only on a keystroke landing on the exact blur
/// frame, so a normal click-away silently discarded the typed value.
fn free_edit_baseline(
    tracked: &mut Option<(u32, String)>,
    id: u32,
    buffer: &str,
    refresh: bool,
) -> String {
    if refresh || tracked.as_ref().map(|(open_id, _)| *open_id) != Some(id) {
        *tracked = Some((id, buffer.to_owned()));
    }
    tracked
        .as_ref()
        .filter(|(open_id, _)| *open_id == id)
        .map(|(_, text)| text.clone())
        .unwrap_or_default()
}

fn value_display_text(
    candidates: &[DropdownOption],
    current: Option<&SettingValue>,
    current_key: &Option<String>,
    unknown_setting: bool,
) -> String {
    let matched = current_key
        .as_deref()
        .and_then(|key| candidates.iter().find(|option| option.key() == key))
        .map(|option| option.display_text.clone());
    let compact = current
        .map(SettingValue::compact)
        .unwrap_or_else(|| "<not set>".to_owned());
    if let Some(name) = matched {
        // Only names need the number in front; many values have none and show the number.
        let is_number = current.is_some_and(|value| value.as_u64().is_some());
        if unknown_setting && is_number && !name.starts_with(&compact) {
            return format!("{compact} {name}");
        }
        return name;
    }
    compact
}

// ---------------------------------------------------------------------------
// Dialogs
// ---------------------------------------------------------------------------

impl OriginalInspectorApp {
    fn dialogs(&mut self, ctx: &egui::Context) {
        // Escape closes one dialog at a time, and the others first.
        let others_open = self.inner.create_profile_open
            || self.inner.add_application_open
            || self.inner.import_problems.is_some()
            || self.inner.bit_editor.is_some()
            || !self.inner.confirmations.is_empty();
        if !others_open && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.inner.about_open = false;
        }
        create_profile_dialog(self, ctx);
        add_application_dialog(self, ctx);
        import_problems_dialog(&mut self.inner, ctx);
        bit_editor_dialog(self, ctx);
        confirmation_dialogs(&mut self.inner, ctx);
        about_dialog(&mut self.inner, ctx, self.backdrop_dark.is_some());
    }
}

fn dialog_frame(theme: &NpiTheme) -> Frame {
    Frame::new()
        .fill(theme.popup_bg)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(10.0)
        .inner_margin(Margin {
            left: 16,
            right: 16,
            top: 14,
            bottom: 14,
        })
}

fn create_profile_dialog(app: &mut OriginalInspectorApp, ctx: &egui::Context) {
    if !app.inner.create_profile_open {
        return;
    }
    let theme = NpiTheme::by_name(&app.inner.settings.theme);
    let mut open = true;
    let mut cancelled = false;
    let mut submitted = false;
    egui::Window::new(
        egui::RichText::new("Create Profile").text_style(TextStyle::Name("Bold".into())),
    )
    .collapsible(false)
    .pivot(Align2::CENTER_CENTER)
    .default_pos(ctx.content_rect().center())
    .resizable(false)
    .frame(dialog_frame(&theme))
    .open(&mut open)
    .show(ctx, |ui| {
        ui.label(egui::RichText::new(
            "Enter a unique name for your new custom driver profile.",
        ));
        ui.add_space(6.0);
        let field = ui.add(
            egui::TextEdit::singleline(&mut app.inner.new_profile_name)
                .desired_width(320.0)
                .hint_text("Profile name"),
        );
        // Enter submits like the Create button — including its non-empty
        // guard, so an empty name can never be applied from the keyboard.
        if field.lost_focus()
            && ui.input(|input| input.key_pressed(egui::Key::Enter))
            && !app.inner.new_profile_name.trim().is_empty()
        {
            submitted = true;
        }
        // Focus once on open — every-frame requests trap Tab inside the field.
        if app.inner.dialog_focus_requested {
            field.request_focus();
            app.inner.dialog_focus_requested = false;
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            submitted |= ui
                .add_enabled(
                    !app.inner.new_profile_name.trim().is_empty(),
                    egui::Button::new(
                        egui::RichText::new("Create")
                            .text_style(TextStyle::Name("Bold".into()))
                            .color(theme.green_dark),
                    )
                    .fill(theme.green),
                )
                .clicked();
            cancelled |= ui.button("Cancel").clicked();
        });
    });
    if cancelled {
        open = false;
    }
    if submitted {
        let name = app.inner.new_profile_name.trim().to_owned();
        app.inner.create_profile(name);
        open = false;
    }
    app.inner.create_profile_open = open && !submitted;
}

fn add_application_dialog(app: &mut OriginalInspectorApp, ctx: &egui::Context) {
    // The dialog adds to the open profile, which can change while it is shown.
    app.inner.add_application_open &= !app.inner.global_selected;
    if !app.inner.add_application_open {
        return;
    }
    let theme = NpiTheme::by_name(&app.inner.settings.theme);
    let mut open = true;
    let mut cancelled = false;
    let mut browse = false;
    let mut browse_by_path = false;
    let mut submitted = false;
    egui::Window::new(
        egui::RichText::new("Add Application").text_style(TextStyle::Name("Bold".into())),
    )
    .collapsible(false)
    .pivot(Align2::CENTER_CENTER)
    .default_pos(ctx.content_rect().center())
    .resizable(false)
    .frame(dialog_frame(&theme))
    .open(&mut open)
    .show(ctx, |ui| {
        ui.set_width(440.0);
        ui.label("Enter a file name such as game.exe, a path or a UWP ID, or choose the program.");
        ui.add_space(6.0);
        let field = ui.add(
            egui::TextEdit::singleline(&mut app.inner.new_application.text)
                .desired_width(f32::INFINITY)
                .hint_text("Application"),
        );
        // Enter submits like the Add button — including its non-empty guard,
        // so an empty application name can never be applied from the keyboard.
        if field.lost_focus()
            && ui.input(|input| input.key_pressed(egui::Key::Enter))
            && !app.inner.new_application.text.trim().is_empty()
        {
            submitted = true;
        }
        if app.inner.dialog_focus_requested {
            field.request_focus();
            app.inner.dialog_focus_requested = false;
        }
        app.inner.new_application.follow_text();
        if ui.button("Browse…").clicked() {
            browse = true;
        }
        ui.add_space(6.0);
        browse_by_path = application_scope(ui, &theme, &mut app.inner.new_application);
        ui.add_space(6.0);
        ui.label("Only if this file is in the same folder (optional):");
        ui.add(
            egui::TextEdit::singleline(&mut app.inner.new_find_file)
                .desired_width(f32::INFINITY)
                .hint_text("File name, for programs with a common name"),
        );
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            submitted |= ui
                .add_enabled(
                    !app.inner.new_application.text.trim().is_empty(),
                    egui::Button::new(
                        egui::RichText::new("Add")
                            .text_style(TextStyle::Name("Bold".into()))
                            .color(theme.green_dark),
                    )
                    .fill(theme.green),
                )
                .clicked();
            cancelled |= ui.button("Cancel").clicked();
        });
    });
    if cancelled {
        open = false;
    }
    if (browse || browse_by_path)
        && let Some(path) = rfd::FileDialog::new()
            .add_filter("Programs", &["exe"])
            .add_filter("All files", &["*"])
            .pick_file()
    {
        app.inner.new_application.choose(&path, browse_by_path);
    }
    if submitted {
        let name_and_find = app.inner.new_application.text.trim().to_owned();
        let find_file = app.inner.new_find_file.trim().to_owned();
        app.inner
            .add_application_dialog_confirm(name_and_find, find_file);
        open = false;
    }
    app.inner.add_application_open = open && !submitted;
}

/// Programs that an import did not add, because they belong to other profiles.
fn import_problems_dialog(app: &mut InspectorApp, ctx: &egui::Context) {
    let Some(problems) = &app.import_problems else {
        return;
    };
    let theme = NpiTheme::by_name(&app.settings.theme);
    let mut open = true;
    let mut closed = ctx.input(|input| input.key_pressed(egui::Key::Escape));
    egui::Window::new(
        egui::RichText::new("Import incomplete").text_style(TextStyle::Name("Bold".into())),
    )
    .collapsible(false)
    .pivot(Align2::CENTER_CENTER)
    .default_pos(ctx.content_rect().center())
    .resizable(false)
    .frame(dialog_frame(&theme))
    .open(&mut open)
    .show(ctx, |ui| {
        ui.set_width(520.0);
        ui.label(
            "These programs were not added. The driver allows a program only in one profile, \
             so remove it from the other one and import again. Everything else was imported.",
        );
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .max_height(260.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for problem in problems.lines() {
                    ui.label(egui::RichText::new(problem).color(theme.text_strong));
                }
            });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            closed |= ui.button("Close").clicked();
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(problems.clone());
            }
        });
    });
    if closed || !open {
        app.import_problems = None;
    }
}

/// Whether the driver applies the profile to one program or to all with the same name.
/// Returns true if the full path is wanted but not known yet, so a file must be chosen.
#[must_use]
fn application_scope(ui: &mut Ui, theme: &NpiTheme, application: &mut NewApplication) -> bool {
    let by_path = application.is_path();
    let path = application.path.clone();
    let (name, path_label) = match &path {
        Some(path) => (
            format!("By file name: {} in any folder", file_name(path)),
            format!("By full path: only {path}"),
        ),
        None => (
            "By file name: in any folder".to_owned(),
            "By full path: only one file, choose it…".to_owned(),
        ),
    };
    let width = ui.available_width();
    if menu_item_selected(ui, theme, &name, !by_path, width)
        && let Some(path) = &path
    {
        application.text = file_name(path).to_owned();
    }
    if menu_item_selected(ui, theme, &path_label, by_path, width) {
        match path {
            Some(path) => application.text = path,
            None => return true,
        }
    }
    false
}

#[allow(clippy::needless_pass_by_ref_mut)]
fn bit_editor_dialog(app: &mut OriginalInspectorApp, ctx: &egui::Context) {
    let Some(mut editor) = app.inner.bit_editor.take() else {
        return;
    };
    let theme = NpiTheme::by_name(&app.inner.settings.theme);
    let bits_total: u32 = if editor.setting_type == SettingType::Qword {
        64
    } else {
        32
    };
    let hex_width = (bits_total / 4) as usize;
    let bit_flags = bit_labels_for(&app.inner, editor.id, editor.setting_type);
    let defined_bits = bit_flags.len();
    let title = format!("Bit Value Editor — {}", editor.name);

    let mut committed: Option<u64> = None;
    let mut window_open = editor.open;
    egui::Window::new(egui::RichText::new(title).text_style(TextStyle::Name("Bold".into())))
        .open(&mut window_open)
        .collapsible(false)
        .resizable(true)
        .frame(dialog_frame(&theme))
        .default_size([760.0, 620.0])
        .min_width(560.0)
        .min_height(320.0)
        .show(ctx, |ui| {
            // Editable hex value, exactly like upstream's CurrentValueHex box.
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Value").color(theme.text_dim));
                let response = ui.add(
                    egui::TextEdit::singleline(&mut editor.hex_text)
                        .id(Id::unique("bit-editor-hex"))
                        .font(TextStyle::Monospace)
                        .desired_width(170.0),
                );
                if response.changed()
                    && let Some(parsed) = crate::drs_util::try_parse_qword(&editor.hex_text)
                {
                    editor.value = if bits_total == 32 {
                        u64::from(parsed as u32)
                    } else {
                        parsed
                    };
                    // A Dword wraps past 32 bits while the hex field would keep
                    // the wider typed value; rewrite it from the value that will
                    // actually be committed so hex and decimal readouts agree.
                    if bits_total == 32 && parsed > u64::from(u32::MAX) {
                        editor.hex_text = crate::drs_util::dword_string(editor.value as u32);
                    }
                }
                let valid = crate::drs_util::try_parse_qword(&editor.hex_text).is_some();
                if !valid {
                    ui.label(egui::RichText::new("invalid").color(theme.red));
                }
                // Decimal readout next to hex, for flag values that are easier to
                // reason about in base 10.
                ui.label(egui::RichText::new(format!("= {}", editor.value)).color(theme.text_dim));
                if ui
                    .small_button("Copy hex")
                    .on_hover_text("Copy the hex value to the clipboard")
                    .clicked()
                {
                    ui.ctx().copy_text(editor.hex_text.clone());
                }
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(format!("{defined_bits} of {bits_total} bits documented"))
                        .color(theme.text_dim),
                );
            });
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::singleline(&mut editor.filter)
                    .id(Id::unique("bit-editor-filter"))
                    .hint_text(egui::RichText::new("Filter bits…").color(theme.text_dim))
                    .desired_width(f32::INFINITY),
            );
            ui.separator();

            let filter = editor.filter.trim().to_lowercase();
            let mut changed = false;
            // Grow with the window instead of being pinned to a fixed height; the
            // trailing separator and button row keep their space.
            let list_height = (ui.available_height() - 52.0).max(120.0);
            egui::ScrollArea::vertical()
                .max_height(list_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for bit in 0..bits_total {
                        let mask = 1u64 << bit;
                        let label = bit_flags.get(&bit).cloned().unwrap_or_default();
                        if !filter.is_empty()
                            && !label.to_lowercase().contains(&filter)
                            && !format!("{bit}").contains(&filter)
                        {
                            continue;
                        }
                        let mut checked = editor.value & mask != 0;
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 24.0),
                            Sense::click(),
                        );
                        let hovered = hovers(ui, rect);
                        if hovered {
                            ui.painter().rect_filled(rect, 4.0, theme.popup_hover);
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let box_rect = Rect::from_center_size(
                            Pos2::new(rect.left() + 14.0, rect.center().y),
                            Vec2::splat(14.0),
                        );
                        let painter = &ui.painter_at(rect);
                        painter.rect_filled(
                            box_rect,
                            3.0,
                            if checked {
                                theme.green
                            } else {
                                Color32::TRANSPARENT
                            },
                        );
                        painter.rect_stroke(
                            box_rect,
                            3.0,
                            Stroke::new(
                                1.0,
                                if checked {
                                    theme.green
                                } else {
                                    theme.border_strong
                                },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        if checked {
                            icons::check(painter, shrink_rect(box_rect, 2.5), theme.green_dark);
                        }
                        painter.text(
                            Pos2::new(rect.left() + 30.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            format!("{bit:>2}"),
                            FontId::new(12.5, egui::FontFamily::Monospace),
                            theme.text_dim,
                        );
                        painter.text(
                            Pos2::new(rect.left() + 58.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            format!("0x{mask:0hex_width$X}"),
                            FontId::new(12.5, egui::FontFamily::Monospace),
                            if checked { theme.green } else { theme.text_dim },
                        );
                        let text_x = rect.left() + 76.0 + hex_width as f32 * 8.0;
                        let font = FontId::new(13.0, egui::FontFamily::Proportional);
                        painter.text(
                            Pos2::new(text_x, rect.center().y),
                            Align2::LEFT_CENTER,
                            truncate_to_width(
                                painter,
                                if label.is_empty() {
                                    "—"
                                } else {
                                    label.as_str()
                                },
                                font.clone(),
                                (rect.right() - text_x - 8.0).max(0.0),
                            ),
                            font,
                            if label.is_empty() {
                                theme.text_dim
                            } else {
                                theme.text_strong
                            },
                        );
                        if resp.clicked() {
                            checked = !checked;
                            if checked {
                                editor.value |= mask;
                            } else {
                                editor.value &= !mask;
                            }
                            changed = true;
                        }
                    }
                });
            if changed {
                editor.hex_text = if bits_total == 32 {
                    crate::drs_util::dword_string(editor.value as u32)
                } else {
                    crate::drs_util::qword_string(editor.value)
                };
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Use value")
                                .text_style(TextStyle::Name("Bold".into()))
                                .color(theme.green_dark),
                        )
                        .fill(theme.green),
                    )
                    .clicked()
                {
                    committed = Some(editor.value);
                }
                if ui.button("Clear all bits").clicked() {
                    editor.value = 0;
                    editor.hex_text = if bits_total == 32 {
                        crate::drs_util::dword_string(0)
                    } else {
                        crate::drs_util::qword_string(0)
                    };
                }
                if ui
                    .button("Select all bits")
                    .on_hover_text("Set every bit")
                    .clicked()
                {
                    editor.value = if bits_total == 64 {
                        u64::MAX
                    } else {
                        u64::from(u32::MAX)
                    };
                    editor.hex_text = if bits_total == 32 {
                        crate::drs_util::dword_string(editor.value as u32)
                    } else {
                        crate::drs_util::qword_string(editor.value)
                    };
                }
                if ui.button("Close").clicked() {
                    editor.open = false;
                }
            });

            // Escape closes like the other dialogs — but only when the user is not
            // editing a text field, where it belongs to the hex value or the bit
            // filter instead of discarding uncommitted toggles.
            let text_field_focused = ui.memory(|memory| {
                memory.has_focus(Id::unique("bit-editor-hex"))
                    || memory.has_focus(Id::unique("bit-editor-filter"))
            });
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) && !text_field_focused {
                editor.open = false;
            }
        });

    if let Some(value) = committed {
        let setting_value = if editor.setting_type == SettingType::Qword {
            SettingValue::Qword(value)
        } else {
            SettingValue::Dword(value as u32)
        };
        app.inner.stage_value(editor.id, setting_value);
        app.inner.edit_text.remove(&editor.id);
    }
    if editor.open && window_open {
        app.inner.bit_editor = Some(editor);
    }
}

/// Bit index -> human name, built from every predefined value that is a single
/// mask. `Reference.xml` entries win because upstream's editor names bits from
/// exactly that file (`BitEditorViewModel.GetMaskDescription`).
fn bit_labels_for(app: &InspectorApp, id: u32, ty: SettingType) -> HashMap<u32, String> {
    let meta = app.profile_meta_service.snapshot(id);
    let values = if ty == SettingType::Qword {
        &meta.qword_values
    } else {
        &meta.dword_values
    };
    let mut labels: HashMap<u32, String> = HashMap::new();
    for value in values {
        let raw = match &value.value {
            crate::meta::SourcedValueKind::Dword(v) => u64::from(*v),
            crate::meta::SourcedValueKind::Qword(v) => *v,
            _ => continue,
        };
        if raw == 0 || raw & (raw - 1) != 0 {
            continue;
        }
        labels
            .entry(raw.trailing_zeros())
            .or_insert_with(|| clean_bit_name(&value.name));
    }
    if let Some(reference) = app.profile_meta_service.sources().reference.as_ref()
        && let Some(entry) = reference.entries.get(&id)
    {
        for (name, value) in &entry.values {
            if *value != 0 && value & (value - 1) == 0 {
                labels.insert(value.trailing_zeros(), clean_bit_name(name));
            }
        }
    }
    labels
}

/// Upstream trims everything from the first "(" of a mask's friendly name.
fn clean_bit_name(name: &str) -> String {
    match name.find('(') {
        Some(index) => name[..index].trim_end().to_owned(),
        None => name.trim().to_owned(),
    }
}

fn confirmation_dialogs(app: &mut InspectorApp, ctx: &egui::Context) {
    // One modal per frame keeps focus deterministic. FIFO: the first-queued
    // confirmation is answered first, like upstream's sequential message pump
    // — popping from the back answered the newest prompt while older ones
    // waited their turn.
    let Some(confirmation) = app.confirmations.pop_front() else {
        return;
    };
    let mut result: Option<bool> = None;
    let theme = NpiTheme::by_name(&app.settings.theme);
    let frame = dialog_frame(&theme);
    let modal = match &confirmation {
        // It takes effect at once, so it names the profile.
        Confirmation::RestoreProfile(name) => {
            egui::Modal::new(egui::Id::unique("confirm-restore-profile"))
                .frame(frame)
                .show(ctx, |ui| {
                    ui.label(format!("Reset “{name}” to NVIDIA's defaults?"));
                    dialog_buttons(ui, &theme, &mut result);
                })
        }
        Confirmation::RestoreAll => egui::Modal::new(egui::Id::unique("confirm-restore-all"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.label("Really reset ALL profiles to NVIDIA's defaults?");
                dialog_buttons(ui, &theme, &mut result);
            }),
        Confirmation::DeleteProfile(name) => {
            let prompt = format!(
                "Really delete this profile?\r\n\r\nNote: NVIDIA predefined profiles can not be restored until next driver installation!\n\n{name}"
            );
            egui::Modal::new(egui::Id::unique("confirm-delete-profile"))
                .frame(frame)
                .show(ctx, |ui| {
                    ui.label(prompt);
                    dialog_buttons(ui, &theme, &mut result);
                })
        }
        Confirmation::DiscardEdits(next) => {
            let (NextProfile::Existing(name) | NextProfile::New(name)) = next;
            let prompt = format!(
                "Discard {} change(s) to “{}” that were not applied, and open “{name}”?",
                app.edits.len(),
                app.selected_profile
            );
            egui::Modal::new(egui::Id::unique("confirm-discard-edits"))
                .frame(frame)
                .show(ctx, |ui| {
                    ui.label(prompt);
                    dialog_buttons(ui, &theme, &mut result);
                })
        }
        Confirmation::RemoveApplication { program, .. } => {
            egui::Modal::new(egui::Id::unique("confirm-remove-app"))
                .frame(frame)
                .show(ctx, |ui| {
                    ui.label(match &program.find_file {
                        Some(file) => {
                            format!("Remove {} [{file}] from the profile?", program.name)
                        }
                        None => format!("Remove {} from the profile?", program.name),
                    });
                    dialog_buttons(ui, &theme, &mut result);
                })
        }
        Confirmation::ImportPrompt { paths, suggested } => {
            let files = paths
                .iter()
                .map(|entry| entry.display().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            // Preselect order follows the explicit request, else the
            // persisted preference: keyboard users land on the right
            // button, mouse users still see a marked default.
            let suggested = suggested.unwrap_or(app.import_hint());
            egui::Modal::new(egui::Id::unique("import-prompt"))
                .frame(frame)
                .show(ctx, |ui| {
                    ui.label("How should the selected profiles be imported?");
                    ui.monospace(files);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let replace_label = if suggested == ImportMode::Replace {
                            "● Replace"
                        } else {
                            "○ Replace"
                        };
                        let merge_label = if suggested == ImportMode::Merge {
                            "● Merge"
                        } else {
                            "○ Merge"
                        };
                        if ui.button(replace_label).clicked() {
                            app.dispatch_import(paths.clone(), NipImportMode::Replace);
                            result = Some(true);
                        }
                        if ui.button(merge_label).clicked() {
                            app.dispatch_import(paths.clone(), NipImportMode::Merge);
                            result = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            result = Some(false);
                        }
                    });
                })
        }
    };
    // Escape and a backdrop click close the modal and mean "decline" — every
    // prompt here has cancel semantics (the import prompt also offers an
    // explicit Cancel button). `should_close` consumes the Escape key, so it
    // cannot leak into shortcuts behind the modal.
    if result.is_none() && modal.should_close() {
        result = Some(false);
    }
    match result {
        Some(true) => app.execute_confirmation(&confirmation),
        // Declined prompts are discarded; unanswered ones (None) stay queued so
        // the modal reopens on the next frame until the user decides.
        None => app.confirmations.push_front(confirmation),
        Some(false) => {}
    }
}

fn dialog_buttons(ui: &mut Ui, theme: &NpiTheme, result: &mut Option<bool>) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new("Yes")
                        .text_style(TextStyle::Name("Bold".into()))
                        .color(theme.green_dark),
                )
                .fill(theme.green),
            )
            .clicked()
        {
            *result = Some(true);
        }
        if ui.button("No").clicked() {
            *result = Some(false);
        }
    });
}

/// A web address as people write it.
fn without_scheme(url: &str) -> &str {
    url.trim_start_matches("https://")
}

fn backdrop_choices(app: &mut InspectorApp, ui: &mut Ui, theme: &NpiTheme, live: bool) {
    use crate::backdrop::Backdrop;
    about_section_label(ui, theme, "WINDOW BACKDROP");
    let selected = Backdrop::from_setting(&app.settings.win11_backdrop_mode, false);
    #[cfg(windows)]
    let choices = [
        ("Mica Alt (default)", "Default", 155.0),
        ("Mica", "MainWindow", 85.0),
        ("Acrylic", "Acrylic", 95.0),
        ("Off", "Disabled", 75.0),
    ];
    #[cfg(not(windows))]
    let choices = [("On", "Default", 85.0), ("Off", "Disabled", 85.0)];
    ui.horizontal_wrapped(|ui| {
        for (label, value, width) in choices {
            let mode = Backdrop::from_setting(value, false);
            let active = mode == selected
                || (cfg!(not(windows)) && value == "Default" && selected != Backdrop::Opaque);
            if menu_item_selected(ui, theme, label, active, width) && !active {
                app.settings.win11_backdrop_mode = value.to_owned();
                app.dirty_settings = true;
                ui.ctx().request_repaint();
            }
        }
    });
    if !live {
        ui.weak("Applies on the next launch with transparency available.");
    }
}

fn about_dialog(app: &mut InspectorApp, ctx: &egui::Context, live_backdrop: bool) {
    if !app.about_open {
        return;
    }
    let theme = NpiTheme::by_name(&app.settings.theme);
    let mut open = true;
    egui::Window::new(
        egui::RichText::new("About nvoxide").text_style(TextStyle::Name("Bold".into())),
    )
    .open(&mut open)
    .collapsible(false)
    .resizable(false)
    .pivot(Align2::CENTER_CENTER)
    .default_pos(ctx.content_rect().center())
    .frame(dialog_frame(&theme))
    .show(ctx, |ui| {
        ui.set_width(520.0);
        // Taller than the smallest window allows, so the content scrolls and the
        // title bar with its close button always stays reachable.
        let max_height = ctx.content_rect().height() - 120.0;
        egui::ScrollArea::vertical()
            .min_scrolled_height(max_height)
            .max_height(max_height)
            .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (logo, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                icons::logo(ui.painter(), logo);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("nvoxide").text_style(TextStyle::Name(
                        "Bold".into(),
                    )));
                    ui.label(concat!("Version ", env!("CARGO_PKG_VERSION"), " by aufkrawall"));
                    ui.weak("A Rust rewrite of Nvidia Profile Inspector, free under the MIT license");
                });
            });
            ui.horizontal(|ui| {
                ui.label("nvoxide on GitHub:");
                ui.hyperlink_to(without_scheme(REPOSITORY), REPOSITORY);
            });
            ui.horizontal(|ui| {
                ui.label("Based on the original by Orbmu2k:");
                ui.hyperlink_to(without_scheme(ORIGINAL_REPOSITORY), ORIGINAL_REPOSITORY);
            });
            ui.separator();
            ui.label(
                egui::RichText::new("APPEARANCE")
                    .text_style(TextStyle::Name("BoldSmall".into()))
                    .color(theme.green),
            );
            for (label, theme_name) in [
                ("Dark (NVIDIA)", "DarkTheme.xaml"),
                ("Midnight", "MidnightTheme.xaml"),
                ("Slate Light", "SlateLightTheme.xaml"),
                ("Clean White", "CleanWhiteTheme.xaml"),
            ] {
                let selected = app.settings.theme == theme_name;
                if menu_item_selected(ui, &theme, label, selected, ui.available_width()) {
                    app.settings.theme = theme_name.to_owned();
                    let density = Density::from_settings(&app.settings.display_density);
                    apply_upstream_theme(ctx.clone(), theme_name, density);
                    app.dirty_settings = true;
                }
            }
            ui.add_space(4.0);
            backdrop_choices(app, ui, &theme, live_backdrop);
            ui.add_space(4.0);
            about_section_label(ui, &theme, "DENSITY");
            for (label, density) in [
                ("Modern — comfortable spacing", crate::settings::DisplayDensity::Modern),
                ("Compact — dense rows", crate::settings::DisplayDensity::Compact),
            ] {
                let selected = app.settings.density() == density;
                if menu_item_selected(ui, &theme, label, selected, ui.available_width()) {
                    app.settings.set_density(density);
                    let density_value = Density::from_settings(&app.settings.display_density);
                    apply_upstream_theme(ctx.clone(), &app.settings.theme, density_value);
                    app.dirty_settings = true;
                }
            }
            ui.separator();
            about_section_label(ui, &theme, "SETTING CATALOGS");
            ui.weak("Names, groups and descriptions are built in. A file with the same name next to the application replaces the built-in one.");
            for (file_name, external) in &app.catalog_origins {
                match external {
                    Some(path) => ui
                        .colored_label(theme.gold, format!("{file_name}: custom file in use"))
                        .on_hover_text(path.display().to_string()),
                    None => ui.label(format!("{file_name}: built-in")),
                };
            }
            ui.separator();
            about_updates_section(app, ui, &theme);
            ui.separator();
            ui.label(
                egui::RichText::new("SHORTCUTS")
                    .text_style(TextStyle::Name("BoldSmall".into()))
                    .color(theme.green),
            );
            for (keys, what) in [
                ("Ctrl+F", "Focus the search field"),
                ("Ctrl+S", "Apply staged changes"),
                ("Ctrl+R", "Rescan profiles"),
                ("Ctrl+D", "Add the open profile to the favorites or remove it"),
                ("Ctrl+Alt+D", "Toggle developer mode"),
                ("Esc", "Close a dialog or list, or clear the search field"),
            ] {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(keys)
                            .monospace()
                            .color(theme.text_strong),
                    );
                    ui.label(egui::RichText::new(what).color(theme.text_dim));
                });
            }
            ui.separator();
            ui.weak("List options and dropdown value sources live in the filter button next to the search field.");
        });
    });
    app.about_open = open;
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::meta::{SettingMeta, Source, SourcedValue, SourcedValueKind};

    fn meta_with(values: &[u32]) -> SettingMeta {
        meta_from(Source::Reference, values)
    }

    fn meta_from(source: Source, values: &[u32]) -> SettingMeta {
        let _ = source;
        SettingMeta {
            id: 0x00D5_5F7D,
            setting_type: SettingType::Dword,
            name: Some("Test".into()),
            group_name: None,
            alternate_names: None,
            description: String::new(),
            is_api_exposed: true,
            is_setting_hidden: false,
            default_value: None,
            dword_values: values
                .iter()
                .enumerate()
                .map(|(pos, value)| SourcedValue {
                    source,
                    pos,
                    name: format!("v{value}"),
                    value: SourcedValueKind::Dword(*value),
                })
                .collect(),
            qword_values: Vec::new(),
            string_values: Vec::new(),
            binary_values: Vec::new(),
        }
    }

    #[test]
    fn bit_editor_unlocks_only_for_bitmask_settings() {
        // Free-form integer settings (Antialiasing/AO compatibility, rBAR flags)
        // carry no predefined values at all.
        assert!(bit_editor_applies(&meta_with(&[]), SettingType::Dword));
        // Flag settings expose many individual masks.
        assert!(bit_editor_applies(
            &meta_with(&[0x1, 0x2, 0x4, 0x8, 0x10, 0x20]),
            SettingType::Dword
        ));
        // Plain enumerations (Vertical Sync) must keep the button greyed out.
        assert!(!bit_editor_applies(
            &meta_with(&[0x0841_6747, 0x4781_4940, 0x1888_8888, 0x6092_5292]),
            SettingType::Dword
        ));
        // On/off pairs are not bitmasks either.
        assert!(!bit_editor_applies(
            &meta_with(&[0x0, 0x1]),
            SettingType::Dword
        ));
        // Non-integer settings never qualify.
        assert!(!bit_editor_applies(
            &meta_with(&[]),
            SettingType::WideString
        ));
    }

    #[test]
    fn scanned_values_do_not_lock_the_bit_editor() {
        // Compatibility-bit settings are documented with an empty value list but
        // occur in hundreds of predefined profiles, so the scan source reports a
        // pile of arbitrary raw values for them. Those must not count.
        let scanned = meta_from(
            Source::Scanned,
            &[
                0x00D5_5F7D,
                0x0000_0041,
                0x0000_00C1,
                0x1234_5678,
                0x0000_0004,
            ],
        );
        assert!(bit_editor_applies(&scanned, SettingType::Dword));
    }

    fn options() -> Vec<DropdownOption> {
        vec![DropdownOption {
            display_text: "Enabled".into(),
            list_text: None,
            key: "d1".into(),
            kind: ValueKindSel::Dword,
            dword: 1,
            qword: 1,
            text: "Enabled".into(),
            bytes: Vec::new(),
        }]
    }

    #[test]
    fn value_input_accepts_names_hex_and_decimal() {
        let candidates = options();
        assert_eq!(
            parse_value_input(SettingType::Dword, &candidates, "Enabled"),
            Some(SettingValue::Dword(1))
        );
        assert_eq!(
            parse_value_input(SettingType::Dword, &candidates, "0x00000001"),
            Some(SettingValue::Dword(1))
        );
        assert_eq!(
            parse_value_input(SettingType::Dword, &candidates, " 0x0000000A "),
            Some(SettingValue::Dword(10))
        );
        assert_eq!(
            parse_value_input(SettingType::Dword, &candidates, "42"),
            Some(SettingValue::Dword(42))
        );
        assert_eq!(
            parse_value_input(SettingType::Dword, &candidates, "nonsense"),
            None
        );
        assert_eq!(
            parse_value_input(SettingType::Qword, &candidates, "0x0000000000000FF0"),
            Some(SettingValue::Qword(0xFF0))
        );
    }

    /// Regression test for the inline value editor pushing the rows below it up:
    /// `Ui::scope_builder` advances the parent cursor by the child's height, so
    /// the selected row used to overlap its successor. `Ui::place` must not.
    #[test]
    fn compact_density_is_tighter_than_modern() {
        assert_eq!(Density::Modern.row_height(), 30.0);
        assert_eq!(Density::Compact.row_height(), 26.0);
        assert_eq!(Density::Modern.header_height(), 30.0);
        assert_eq!(Density::Compact.header_height(), 24.0);
        for density in [Density::Modern, Density::Compact] {
            // The inline editor is 4 points lower than its row and must still
            // hold one line of Segoe UI (line height 1.33 em).
            assert!(density.row_height() - 4.0 >= density.row_font() * 1.33);
        }
        assert!(Density::Compact.row_font() < Density::Modern.row_font());
        assert!(Density::Compact.toolbar_height() < Density::Modern.toolbar_height());
        assert!(Density::Compact.search_height() < Density::Modern.search_height());
        assert!(Density::Compact.chip_height() < Density::Modern.chip_height());
    }

    #[test]
    fn inline_editor_does_not_shift_following_rows() {
        let ctx = egui::Context::default();
        let mut rects: Vec<Rect> = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let row_h = Density::Modern.row_height();
                for index in 0..3 {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(400.0, row_h), Sense::click());
                    rects.push(rect);
                    if index == 1 {
                        // The selected row hosts the editable value combo.
                        let inner = Rect::from_min_max(
                            Pos2::new(rect.left() + 100.0, rect.top() + 2.0),
                            Pos2::new(rect.right() - 20.0, rect.bottom() - 2.0),
                        );
                        let mut text = String::from("0x00000001");
                        ui.place(inner, egui::TextEdit::singleline(&mut text));
                    }
                }
            });
        });
        // The headless pass still produces font-atlas deltas; epaint panics if
        // they are dropped unhandled.
        output.textures_delta.clear();

        assert_eq!(rects.len(), 3);
        for pair in rects.windows(2) {
            let pitch = pair[1].top() - pair[0].top();
            assert!(
                (pitch - Density::Modern.row_height()).abs() < 0.5,
                "row pitch must stay {} regardless of inline editors, got {pitch}",
                Density::Modern.row_height()
            );
        }
    }

    #[test]
    fn entries_end_beside_the_scroll_bar() {
        let ctx = egui::Context::default();
        apply_upstream_theme(ctx.clone(), "DarkTheme.xaml", Density::Modern);
        let theme = NpiTheme::by_name("DarkTheme.xaml");
        let mut free = f32::NAN;
        // The bar appears once the height of the content is known, and grows for a moment.
        for time in 0..5 {
            let input = egui::RawInput {
                time: Some(f64::from(time)),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let right = ui.available_rect_before_wrap().right();
                egui::ScrollArea::vertical()
                    .max_height(100.0)
                    .show(ui, |ui| {
                        for _ in 0..20 {
                            let row = popup_row(ui, &theme, "entry", false, 26.0);
                            free = right - row.rect.right();
                        }
                    });
            });
            output.textures_delta.clear();
        }
        let bar = ctx.global_style().spacing.scroll.allocated_width();
        assert!(bar >= 12.0 && (free - bar).abs() < 0.5, "{free} for {bar}");
    }

    #[test]
    fn dragging_a_scroll_bar_lights_up_nothing_else() {
        let ctx = egui::Context::default();
        let entry = |index: usize| {
            Rect::from_min_size(Pos2::new(0.0, 30.0 * index as f32), Vec2::new(200.0, 30.0))
        };
        // Like egui's scroll bar, on top of the entries at their right end.
        let bar = Rect::from_min_size(Pos2::new(190.0, 0.0), Vec2::new(10.0, 300.0));
        let lit = |events: Vec<egui::Event>| {
            let mut lit = Vec::new();
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0))),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                for index in 0..10 {
                    ui.interact(entry(index), Id::unique(("entry", index)), Sense::click());
                    lit.extend(hovers(ui, entry(index)).then_some(index));
                }
                ui.interact(bar, Id::unique("bar"), Sense::click_and_drag());
            });
            output.textures_delta.clear();
            lit
        };
        let moved = |x: f32, y: f32| vec![egui::Event::PointerMoved(Pos2::new(x, y))];
        let button = |x: f32, y: f32, pressed| {
            vec![egui::Event::PointerButton {
                pos: Pos2::new(x, y),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]
        };
        lit(moved(195.0, 15.0));
        assert_eq!(lit(moved(195.0, 15.0)), [0]);
        lit(button(195.0, 15.0, true));
        for y in [45.0, 100.0, 15.0] {
            lit(moved(195.0, y));
            assert_eq!(lit(moved(150.0, y)), [0usize; 0], "at {y}");
        }
        lit(button(150.0, 75.0, false));
        assert_eq!(lit(moved(150.0, 75.0)), [2], "released");
        lit(button(150.0, 75.0, true));
        assert_eq!(lit(Vec::new()), [2], "a pressed entry stays lit");
    }

    /// An open value list with ten entries, of which the third is the current one.
    struct MenuTest {
        ctx: egui::Context,
        menu: ValueMenu,
        chosen: Option<usize>,
        close: bool,
        time: f64,
        /// Something else in the window was clicked.
        clicked_below: bool,
        entries: usize,
        /// Whether the last frame has shown the whole row of the pick.
        pick_visible: bool,
    }

    const MENU_ANCHOR: Rect = Rect::from_min_max(Pos2::new(100.0, 40.0), Pos2::new(400.0, 70.0));

    impl MenuTest {
        fn open() -> Self {
            Self::with_entries(10)
        }

        fn with_entries(entries: usize) -> Self {
            let mut test = Self {
                ctx: egui::Context::default(),
                menu: ValueMenu::new(7),
                chosen: None,
                close: false,
                time: 0.0,
                clicked_below: false,
                entries,
                pick_visible: false,
            };
            test.frame(Vec::new());
            test.frame(Vec::new());
            test
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            self.time += 0.01;
            let input = egui::RawInput {
                time: Some(self.time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 700.0))),
                events,
                ..Default::default()
            };
            let theme = NpiTheme::by_name("DarkTheme.xaml");
            let labels = vec!["entry"; self.entries];
            let Self {
                ctx,
                menu,
                clicked_below,
                ..
            } = self;
            let mut result = None;
            let mut output = ctx.run_ui(input, |ui| {
                let button = Rect::from_center_size(Pos2::new(700.0, 600.0), Vec2::splat(50.0));
                let button = ui.interact(button, Id::unique("button"), Sense::click());
                *clicked_below |= button.clicked();
                // Like the table of settings, which has no space between its rows.
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                result = Some(show_value_menu(
                    ui,
                    MENU_ANCHOR,
                    &theme,
                    menu,
                    &labels,
                    Some(2),
                ));
            });
            output.textures_delta.clear();
            let highlight = theme.green.gamma_multiply(0.22);
            self.pick_visible = output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(rect)
                    if rect.fill == highlight && shape.clip_rect.contains_rect(rect.rect))
            });
            let result = result.expect("shown");
            self.chosen = result.chosen;
            self.close = result.close;
        }

        /// Middle of an entry.
        fn entry(index: usize) -> Pos2 {
            let spacing = egui::Style::default().spacing.item_spacing.y;
            let top = MENU_ANCHOR.bottom() + 4.0 + 7.0;
            let pitch = MENU_ROW_HEIGHT + spacing;
            Pos2::new(200.0, top + pitch * index as f32 + MENU_ROW_HEIGHT / 2.0)
        }

        /// Lets the wheel come to rest.
        fn rest(&mut self) {
            self.time += 1.0;
            self.frame(Vec::new());
        }

        fn point(&mut self, pos: Pos2) {
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            self.frame(Vec::new());
        }

        fn wheel(&mut self, unit: egui::MouseWheelUnit, y: f32) {
            self.frame(vec![egui::Event::MouseWheel {
                unit,
                delta: Vec2::new(0.0, y),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            }]);
        }

        fn click(&mut self, pos: Pos2) -> Option<usize> {
            self.click_with(egui::PointerButton::Primary, pos)
        }

        fn click_with(&mut self, button: egui::PointerButton, pos: Pos2) -> Option<usize> {
            for pressed in [true, false] {
                self.frame(vec![egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            self.chosen
        }
    }

    /// Regression: when the list had to scroll, it did so one frame after the pick had moved,
    /// so the row at the edge flickered.
    #[test]
    fn the_pick_is_visible_in_every_frame() {
        let mut test = MenuTest::with_entries(60);
        // A new list fades in.
        test.rest();
        for step in [-1.0, -3.0, 1.0, 3.0] {
            for turn in 0..70 {
                test.wheel(egui::MouseWheelUnit::Line, step);
                assert!(test.pick_visible, "step {step}, turn {turn}");
                test.frame(Vec::new());
                assert!(test.pick_visible, "after step {step}, turn {turn}");
            }
        }
    }

    #[test]
    fn the_wheel_moves_the_pick_and_a_click_anywhere_in_the_list_takes_it() {
        use egui::MouseWheelUnit::{Line, Point};
        let mut test = MenuTest::open();
        let pointer = MenuTest::entry(2);
        test.point(pointer);
        test.wheel(Line, -1.0);
        assert_eq!(test.menu.pick, Some(3), "one below the current value");
        test.wheel(Line, -2.0);
        test.wheel(Line, 1.0);
        assert_eq!(test.menu.pick, Some(4));
        // A touchpad reports many small movements.
        for _ in 0..4 {
            test.wheel(Point, -MENU_ROW_HEIGHT / 4.0);
        }
        assert_eq!(test.menu.pick, Some(5));
        test.wheel(Line, -99.0);
        assert_eq!(test.menu.pick, Some(9), "stops at the end");
        test.wheel(Line, 1.0);
        // The hand is not perfectly steady.
        test.rest();
        let pointer = pointer + Vec2::new(3.0, -4.0);
        test.point(pointer);
        assert_eq!(test.click(pointer), Some(8));
    }

    #[test]
    fn the_wheel_also_works_on_the_field_that_opened_the_list() {
        let mut test = MenuTest::open();
        let field = MENU_ANCHOR.center();
        test.point(field);
        assert_eq!(test.click(field), None, "nothing picked yet");
        assert!(!test.close);
        test.wheel(egui::MouseWheelUnit::Line, -2.0);
        assert_eq!(test.menu.pick, Some(4));
        let below = test.ctx.input(|input| input.smooth_scroll_delta());
        assert_eq!(below, Vec2::ZERO, "the settings list stays in place");
        let elsewhere = field + Vec2::new(60.0, 5.0);
        test.point(elsewhere);
        assert_eq!(test.click(elsewhere), Some(4));
    }

    #[test]
    fn moving_the_mouse_while_the_wheel_turns_does_not_disturb_it() {
        let mut test = MenuTest::open();
        test.point(MenuTest::entry(4));
        for (step, entry) in [4, 6, 3, 1].into_iter().enumerate() {
            test.wheel(egui::MouseWheelUnit::Line, -1.0);
            assert_eq!(test.menu.pick, Some(3 + step));
            test.point(MenuTest::entry(entry));
        }
        // Not even when it slips off the list.
        test.point(Pos2::new(700.0, 600.0));
        test.wheel(egui::MouseWheelUnit::Line, -1.0);
        assert_eq!(test.menu.pick, Some(7));
    }

    #[test]
    fn small_movements_after_opening_or_scrolling_change_nothing() {
        let mut test = MenuTest::open();
        test.point(MENU_ANCHOR.center());
        test.click(MENU_ANCHOR.center());
        // The hand slips onto the first entry.
        test.point(MenuTest::entry(0));
        test.wheel(egui::MouseWheelUnit::Line, -3.0);
        assert_eq!(test.menu.pick, Some(5), "counted from the current value");
        test.rest();
        for entry in [1, 0, 1] {
            test.point(MenuTest::entry(entry));
            test.rest();
            assert_eq!(test.menu.pick, Some(5));
        }
        // Between two entries.
        let gap = MenuTest::entry(1) + Vec2::new(0.0, MENU_ROW_HEIGHT / 2.0 + 1.0);
        test.point(gap);
        assert_eq!(test.click(gap), Some(5));
    }

    /// Regression: it did so only outside of the list.
    #[test]
    fn a_right_click_closes_the_list_and_takes_nothing() {
        let gap = MenuTest::entry(1) + Vec2::new(0.0, MENU_ROW_HEIGHT / 2.0 + 1.0);
        let outside = Pos2::new(700.0, 600.0);
        for pos in [MenuTest::entry(4), gap, MENU_ANCHOR.center(), outside] {
            for steps in [0.0, -3.0] {
                let mut test = MenuTest::open();
                test.point(pos);
                test.wheel(egui::MouseWheelUnit::Line, steps);
                assert_eq!(test.menu.pick.is_some(), steps != 0.0);
                assert!(!test.close);
                let taken = test.click_with(egui::PointerButton::Secondary, pos);
                assert_eq!(taken, None, "at {pos}, {steps} steps");
                assert!(test.close, "at {pos}, {steps} steps");
            }
        }
    }

    #[test]
    fn without_the_wheel_a_click_takes_the_entry_below_the_pointer() {
        let mut test = MenuTest::open();
        test.point(MENU_ANCHOR.center());
        test.point(MenuTest::entry(0));
        assert_eq!(test.click(MenuTest::entry(0)), Some(0));
    }

    #[test]
    fn the_wheel_goes_on_from_the_entry_the_mouse_was_moved_to() {
        let mut test = MenuTest::open();
        test.point(MenuTest::entry(4));
        test.wheel(egui::MouseWheelUnit::Line, -3.0);
        test.rest();
        test.point(MenuTest::entry(1));
        assert_eq!(test.menu.pick, None);
        test.wheel(egui::MouseWheelUnit::Line, -1.0);
        assert_eq!(test.menu.pick, Some(2));
    }

    #[test]
    fn moving_to_another_entry_takes_that_one() {
        let mut test = MenuTest::open();
        test.point(MenuTest::entry(8));
        test.wheel(egui::MouseWheelUnit::Line, -1.0);
        test.rest();
        test.point(MenuTest::entry(1));
        assert_eq!(test.menu.pick, None);
        assert_eq!(test.click(MenuTest::entry(1)), Some(1));
    }

    #[test]
    fn after_the_wheel_a_click_anywhere_takes_the_entry_and_does_nothing_else() {
        let mut test = MenuTest::open();
        let outside = Pos2::new(700.0, 600.0);
        test.point(outside);
        test.wheel(egui::MouseWheelUnit::Line, -1.0);
        assert_eq!(test.menu.pick, Some(3));
        let below = test.ctx.input(|input| input.smooth_scroll_delta());
        assert_eq!(below, Vec2::ZERO, "nothing else scrolls");
        test.rest();
        assert_eq!(test.click(outside), Some(3));
        assert!(!test.clicked_below);
    }

    #[test]
    fn without_the_wheel_a_click_outside_only_closes_the_list() {
        let mut test = MenuTest::open();
        let outside = Pos2::new(700.0, 600.0);
        test.point(outside);
        assert_eq!(test.click(outside), None);
        assert!(test.close);
        assert!(test.clicked_below);
    }

    #[test]
    fn a_new_application_can_be_a_name_or_a_path() {
        // is_path uses the host's absolute path syntax.
        #[cfg(windows)]
        let game = r"C:\Games\Doom\doom.exe";
        #[cfg(not(windows))]
        let game = "/Games/Doom/doom.exe";
        let mut application = NewApplication::default();
        application.choose(std::path::Path::new(game), false);
        assert_eq!(application.text, "doom.exe");
        application.follow_text();
        assert_eq!(application.path.as_deref(), Some(game));

        // Typed or pasted.
        application.text = format!(r#" "{game}" "#);
        application.follow_text();
        assert!(application.is_path());
        assert_eq!(application.path.as_deref(), Some(game));

        // The path does not belong to another name.
        application.text = "quake.exe".into();
        application.follow_text();
        assert!(!application.is_path());
        assert_eq!(application.path, None);
    }

    /// Regression: a value without a name was shown as "0x00000001 0x00000001".
    #[test]
    fn unknown_settings_show_the_number_once() {
        let mut candidates = options();
        let value = SettingValue::Dword(1);
        let key = Some(dropdown_key_of(&value));
        let mut shown = |name: &str| {
            candidates[0].display_text = name.into();
            value_display_text(&candidates, Some(&value), &key, true)
        };
        assert_eq!(shown("0x00000001"), "0x00000001");
        assert_eq!(shown("0x00000001 (Game)"), "0x00000001 (Game)");
        assert_eq!(shown("Enabled"), "0x00000001 Enabled");
    }

    #[test]
    fn unset_integer_rows_render_a_zero_value() {
        // Upstream never shows "<not set>" for DWORD/QWORD settings; the value
        // column falls back to the metadata default, which is zero.
        assert_eq!(
            value_display_text(&[], zero_default(SettingType::Dword).as_ref(), &None, false),
            "0x00000000"
        );
        assert_eq!(
            value_display_text(&[], zero_default(SettingType::Qword).as_ref(), &None, false),
            "0x0000000000000000"
        );
        assert_eq!(
            raw_value_text_of(zero_default(SettingType::Dword).as_ref()),
            "0x00000000"
        );
        // Strings and binaries keep the explicit marker rather than a blank cell.
        assert!(zero_default(SettingType::WideString).is_none());
        assert!(zero_default(SettingType::Binary).is_none());
    }

    /// egui silently ignores `TextEdit::margin` once a custom frame is set (the
    /// frame's own inner margin wins), which put the search text underneath the
    /// magnifier icon. The padding has to travel on the frame.
    #[test]
    fn frameless_text_edit_honours_frame_padding() {
        let ctx = egui::Context::default();
        let mut offsets: Vec<f32> = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for left in [0i8, 36i8] {
                    let mut text = String::new();
                    let edit = egui::TextEdit::singleline(&mut text)
                        .hint_text("hint")
                        .frame(Frame::NONE.inner_margin(Margin {
                            left,
                            right: 10,
                            top: 9,
                            bottom: 9,
                        }));
                    let shown = edit.show(ui);
                    offsets.push(shown.galley_pos.x - shown.response.rect.left());
                }
            });
        });
        output.textures_delta.clear();

        assert_eq!(offsets.len(), 2);
        let delta = offsets[1] - offsets[0];
        assert!(
            (delta - 36.0).abs() < 1.0,
            "frame padding must inset the text; got {offsets:?} (delta {delta})"
        );
    }

    /// Regression: the text cursor of the search field stayed over its x.
    #[test]
    fn the_x_of_the_search_field_has_the_normal_pointer() {
        let ctx = egui::Context::default();
        let theme = NpiTheme::by_name("DarkTheme.xaml");
        let field = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(300.0, 38.0));
        let cursor_at = |x: f32| {
            let mut icon = egui::CursorIcon::None;
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 100.0))),
                    events: vec![egui::Event::PointerMoved(Pos2::new(x, field.center().y))],
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    let mut text = "vsync".to_owned();
                    ui.place(field, egui::TextEdit::singleline(&mut text));
                    clear_button(ui, field, &theme);
                });
                output.textures_delta.clear();
                icon = output.platform_output.cursor_icon;
            }
            icon
        };
        assert_eq!(cursor_at(field.left() + 60.0), egui::CursorIcon::Text);
        assert_eq!(cursor_at(field.right() - 18.0), egui::CursorIcon::Default);
        assert_eq!(cursor_at(field.right() - 60.0), egui::CursorIcon::Text);
    }

    #[test]
    fn bit_name_cleanup_matches_upstream() {
        assert_eq!(clean_bit_name("Force AA (DX9 only)"), "Force AA");
        assert_eq!(clean_bit_name("  Plain  "), "Plain");
    }

    /// Regression: the free-form value editor cloned its "original" text every
    /// frame, so `typed != original` held only when a keystroke landed on the
    /// exact blur frame — normal click-away silently discarded the edit. The
    /// baseline must be snapshotted when editing starts and stay stable while
    /// the user types.
    #[test]
    fn free_form_editor_baseline_is_stable_while_typing() {
        let mut tracked: Option<(u32, String)> = None;
        // The editor opens: the buffer content becomes the baseline.
        assert_eq!(
            free_edit_baseline(&mut tracked, 7, "0x00000001", true),
            "0x00000001"
        );
        // Later frames (user typing) must not refresh the baseline.
        assert_eq!(
            free_edit_baseline(&mut tracked, 7, "0x000000AB", false),
            "0x00000001"
        );
        assert_eq!(
            free_edit_baseline(&mut tracked, 7, "0x0000ABCD", false),
            "0x00000001"
        );
        // Clicking back into the field restarts the edit from the buffer.
        assert_eq!(
            free_edit_baseline(&mut tracked, 7, "0x000000AB", true),
            "0x000000AB"
        );
        // Another row's editor gets its own baseline.
        assert_eq!(free_edit_baseline(&mut tracked, 9, "text", false), "text");
        assert_eq!(
            free_edit_baseline(&mut tracked, 7, "0x000000AB", false),
            "0x000000AB"
        );
    }

    /// The ellipsis search was rewritten from "drop one character per layout
    /// pass" to a binary search; the result must be unchanged and must stay
    /// within the budget for the very long scan-sourced value labels.
    #[test]
    fn truncation_fits_the_budget_and_keeps_a_prefix() {
        let ctx = egui::Context::default();
        let mut results: Vec<(String, f32, f32)> = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let painter = ui.painter().clone();
                let font = FontId::new(13.0, egui::FontFamily::Proportional);
                let long: String = std::iter::repeat_n("Profile Name, ", 400).collect();
                for (text, budget) in [
                    ("short", 500.0f32),
                    ("Antialiasing - Compatibility", 60.0),
                    (long.as_str(), 220.0),
                    ("x", 0.0),
                ] {
                    let cut = truncate_to_width(&painter, text, font.clone(), budget);
                    let width = painter
                        .layout_no_wrap(cut.clone(), font.clone(), Color32::WHITE)
                        .size()
                        .x;
                    results.push((cut, width, budget));
                }
            });
        });
        output.textures_delta.clear();

        let (short, _, _) = &results[0];
        assert_eq!(short, "short", "text that fits must come back untouched");
        for (cut, width, budget) in &results[1..] {
            assert!(
                *width <= *budget + 0.5,
                "{cut:?} is {width} wide, budget {budget}"
            );
        }
        let (clipped, _, _) = &results[1];
        assert!(
            clipped.ends_with('…') && clipped.starts_with("Antial"),
            "got {clipped:?}"
        );
        assert_eq!(results[3].0, "", "a zero budget yields no text at all");
    }

    #[test]
    fn only_the_value_column_follows_the_window_width() {
        for total in [1000.0f32, 1280.0, 2400.0] {
            let layout = column_boundaries(0.0, total, 440.0, 176.0);
            assert_eq!(layout.name_boundary, 440.0);
            assert_eq!(total - layout.hex_boundary, 176.0);
            assert!(layout.value_right > layout.value_x);
        }
    }

    #[test]
    fn column_boundaries_keep_minimum_widths() {
        // Oversized, negative and corrupt widths leave room for all columns.
        for (name, hex) in [
            (9e9, 9e9),
            (-5.0, -5.0),
            (f32::NAN, f32::NAN),
            (9e9, 0.0),
            (0.0, 9e9),
        ] {
            let layout = column_boundaries(100.0, 1000.0, name, hex);
            assert!(layout.name_boundary - 100.0 - NAME_GUTTER >= MIN_NAME_TEXT);
            assert!(layout.hex_boundary - layout.name_boundary >= MIN_VALUE_TEXT);
            assert!(1100.0 - layout.hex_boundary >= MIN_HEX_WIDTH);
        }
        // Narrow lists floor at 320 points without inverting the dividers.
        let narrow = column_boundaries(100.0, 200.0, 0.0, 0.0);
        assert_eq!(narrow.width, 320.0);
        assert!(narrow.name_boundary <= narrow.hex_boundary);
    }

    /// Feeds pointer events to a divider and returns (dragged distance,
    /// double-click seen).
    fn drive_column_handle(events: &[(f64, egui::Event)]) -> (f32, bool) {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 100.0));
        let mut dragged = 0.0;
        let mut double_clicked = false;
        let warm_up = std::iter::once((0.0, None));
        for (time, event) in warm_up.chain(
            events
                .iter()
                .map(|(time, event)| (*time, Some(event.clone()))),
        ) {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                time: Some(time),
                events: event.into_iter().collect(),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let rect = Rect::from_center_size(Pos2::new(200.0, 50.0), Vec2::new(10.0, 26.0));
                let handle = column_handle(ui, rect, Id::unique("test-handle"));
                dragged += handle.drag_delta().x;
                double_clicked |= handle.double_clicked();
            });
            output.textures_delta.clear();
        }
        (dragged, double_clicked)
    }

    #[test]
    fn the_description_only_appears_over_the_setting_column() {
        let tooltip_at = |x: f32| {
            let ctx = egui::Context::default();
            let mut shown = false;
            for step in 0..5 {
                let moved = (step == 1).then(|| egui::Event::PointerMoved(Pos2::new(x, 20.0)));
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
                    time: Some(f64::from(step) * 2.0),
                    events: moved.into_iter().collect(),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    let row = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 40.0));
                    let response = setting_tooltip(ui, row, 150.0, 1, "description");
                    shown |= egui::Tooltip::was_tooltip_open_last_frame(ui.ctx(), response.id);
                });
                output.textures_delta.clear();
            }
            shown
        };
        assert!(tooltip_at(100.0));
        assert!(!tooltip_at(200.0));
        assert!(!tooltip_at(390.0));
    }

    /// Clicks into a picker row at `x` and returns (row clicked, star clicked).
    fn click_picker_row(kind: ProfileKind, x: f32) -> (bool, bool) {
        let theme = NpiTheme::by_name("DarkTheme.xaml");
        let entry = PickerEntry {
            name: "Doom".into(),
            kind,
        };
        let mut result = (false, false);
        click_at(Pos2::new(x, 13.0), |ui| {
            let (row, star) = picker_row(
                ui,
                &theme,
                &entry,
                26.0,
                false,
                false,
                false,
                Some("Steam"),
                true,
            );
            result.0 |= row.clicked();
            result.1 |= star;
        });
        result
    }

    /// Shows the content while the mouse moves to a position and clicks there.
    fn click_at(pos: Pos2, mut content: impl FnMut(&mut Ui)) {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.spacing.item_spacing = Vec2::ZERO);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for (step, event) in [
            None,
            Some(egui::Event::PointerMoved(pos)),
            Some(button(true)),
            Some(button(false)),
        ]
        .into_iter()
        .enumerate()
        {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 100.0))),
                time: Some(step as f64 * 0.05),
                events: event.into_iter().collect(),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, &mut content);
            output.textures_delta.clear();
        }
    }

    #[test]
    fn a_disabled_title_button_takes_no_clicks() {
        let theme = NpiTheme::by_name("DarkTheme.xaml");
        let bar = Rect::from_min_size(Pos2::new(0.0, 20.0), Vec2::new(400.0, 56.0));
        let rect = Rect::from_center_size(bar.center(), Vec2::splat(32.0));
        for enabled in [true, false] {
            let mut clicked = false;
            click_at(rect.center(), |ui| {
                clicked |= title_icon_button(ui, rect, bar, &theme, "Add", enabled).clicked();
            });
            assert_eq!(clicked, enabled);
        }
    }

    /// Regression: the entry for the full path did not react before a program was chosen.
    #[test]
    fn the_full_path_can_be_wanted_before_a_program_is_chosen() {
        let theme = NpiTheme::by_name("DarkTheme.xaml");
        let game = r"C:\Games\Doom\doom.exe";
        let click_full_path = |application: &mut NewApplication| {
            let mut browse = false;
            click_at(Pos2::new(100.0, 26.0 + 13.0), |ui| {
                browse |= application_scope(ui, &theme, application);
            });
            browse
        };

        let mut application = NewApplication::default();
        assert!(click_full_path(&mut application));
        application.choose(std::path::Path::new(game), true);
        assert_eq!(application.text, game);

        // A known path is taken without asking for the file again.
        application.choose(std::path::Path::new(game), false);
        assert_eq!(application.text, "doom.exe");
        assert!(!click_full_path(&mut application));
        assert_eq!(application.text, game);
    }

    #[test]
    fn the_star_of_a_picker_row_does_not_open_the_profile() {
        assert_eq!(
            click_picker_row(ProfileKind::Predefined, 382.0),
            (false, true)
        );
        assert_eq!(
            click_picker_row(ProfileKind::Predefined, 100.0),
            (true, false)
        );
        // The global profile has no star, so the whole row opens it.
        assert_eq!(click_picker_row(ProfileKind::Global, 382.0), (true, false));
    }

    /// The whole window with the mock driver, used like by a person.
    struct WindowTest {
        ctx: egui::Context,
        app: OriginalInspectorApp,
        time: f64,
        system_theme: Option<egui::Theme>,
        texts: Vec<(String, Rect)>,
        looks: Vec<(String, FontId, Color32)>,
        /// Places of the drawings in the green that marks what can be done.
        green: Vec<Rect>,
        clears: Vec<Rect>,
        /// What the last frame asked the window to do.
        commands: Vec<egui::ViewportCommand>,
    }

    impl WindowTest {
        fn open(profile: &str) -> Self {
            let ctx = egui::Context::default();
            let cc = eframe::CreationContext::_new_kittest(ctx.clone());
            let driver = DriverClient::spawn(true);
            let app = OriginalInspectorApp::new_with_forwarding(
                &cc,
                driver,
                Vec::new(),
                false,
                true,
                true,
                None,
                None,
            );
            let mut test = Self {
                ctx,
                app,
                time: 0.0,
                system_theme: None,
                texts: Vec::new(),
                looks: Vec::new(),
                green: Vec::new(),
                clears: Vec::new(),
                commands: Vec::new(),
            };
            test.wait(|app| app.profile.is_some());
            test.app.inner.select_profile(profile.into());
            test.wait(|app| app.profile.is_some());
            test
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            self.time += 0.1;
            let input = egui::RawInput {
                time: Some(self.time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 920.0))),
                system_theme: self.system_theme,
                events,
                ..Default::default()
            };
            let Self { ctx, app, .. } = self;
            let mut output = ctx.run_ui(input, |ui| {
                let ctx = ui.ctx().clone();
                app.inner.poll_driver(&ctx);
                app.inner.handle_shortcuts(&ctx);
                app.show_upstream(&ctx, ui);
            });
            output.textures_delta.clear();
            self.clears = output
                .shapes
                .iter()
                .filter_map(|shape| match shape.shape {
                    egui::Shape::Clear(rect) => Some(rect.intersect(shape.clip_rect)),
                    _ => None,
                })
                .collect();
            self.commands = output
                .viewport_output
                .remove(&egui::ViewportId::ROOT)
                .map(|window| window.commands)
                .unwrap_or_default();
            let green = format!("{:?}", self.app.theme().green);
            self.green = output
                .shapes
                .iter()
                .filter(|shape| !matches!(shape.shape, egui::Shape::Text(_)))
                .filter(|shape| format!("{:?}", shape.shape).contains(&green))
                .map(|shape| shape.shape.visual_bounding_rect())
                .collect();
            self.looks = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => {
                        let section = text.galley.job.sections.first()?;
                        let color = text
                            .override_text_color
                            .or(Some(section.format.color))
                            .filter(|color| *color != Color32::PLACEHOLDER)
                            .unwrap_or(text.fallback_color);
                        let font = section.format.font_id.clone();
                        Some((text.galley.text().to_owned(), font, color))
                    }
                    _ => None,
                })
                .collect();
            self.texts = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => {
                        Some((text.galley.text().to_owned(), text.visual_bounding_rect()))
                    }
                    _ => None,
                })
                .collect();
        }

        /// Draws frames until the driver has done something.
        fn wait(&mut self, done: impl Fn(&InspectorApp) -> bool) {
            let start = std::time::Instant::now();
            while !done(&self.app.inner) {
                assert!(
                    start.elapsed().as_secs() < 20,
                    "{}",
                    self.app.inner.status_note
                );
                self.frame(Vec::new());
            }
            self.frame(Vec::new());
            self.frame(Vec::new());
        }

        fn shows(&self, text: &str) -> bool {
            self.texts.iter().any(|(shown, _)| shown == text)
        }

        /// Clicks the text that was drawn last, so the topmost one.
        fn click(&mut self, text: &str) {
            let found = self.texts.iter().rfind(|(shown, _)| shown == text);
            let pos = found
                .unwrap_or_else(|| panic!("{text} is not shown"))
                .1
                .center();
            self.click_at(pos);
        }

        fn click_at(&mut self, pos: Pos2) {
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.frame(vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            self.frame(Vec::new());
        }

        fn key(&mut self, key: egui::Key) {
            for pressed in [true, false] {
                self.frame(vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            self.frame(Vec::new());
        }
    }

    #[cfg(windows)]
    #[test]
    fn native_theme_command_matches_the_backdrop_even_when_windows_disagrees() {
        let mut test = WindowTest::open("Starfield");
        for (name, system, expected) in [
            (
                "CleanWhiteTheme.xaml",
                egui::Theme::Dark,
                egui::SystemTheme::Light,
            ),
            (
                "MidnightTheme.xaml",
                egui::Theme::Light,
                egui::SystemTheme::Dark,
            ),
        ] {
            test.system_theme = Some(system);
            test.app.inner.settings.theme = name.into();
            test.app.apply_appearance(&test.ctx);
            test.frame(Vec::new());
            assert!(test.commands.iter().any(|command| {
                matches!(command, egui::ViewportCommand::SetTheme(value) if *value == expected)
            }));
        }
    }

    #[test]
    fn about_selects_the_upstream_backdrop_setting() {
        let mut test = WindowTest::open("Starfield");
        test.app.inner.about_open = true;
        test.frame(Vec::new());
        test.frame(Vec::new());
        test.click("○ Off");
        assert_eq!(test.app.inner.settings.win11_backdrop_mode, "Disabled");
        #[cfg(windows)]
        test.click("○ Mica Alt (default)");
        #[cfg(not(windows))]
        test.click("○ On");
        assert_eq!(test.app.inner.settings.win11_backdrop_mode, "Default");
    }

    #[test]
    fn backdrop_exposes_only_the_title_and_toolbar() {
        let mut test = WindowTest::open("Starfield");
        assert!(test.clears.is_empty());
        test.app.backdrop = crate::backdrop::Backdrop::Mica;
        test.frame(Vec::new());
        assert_eq!(test.clears.len(), 2);
        assert!(test.clears[0].contains(Pos2::new(700.0, 25.0)));
        assert!(test.clears[1].top() >= test.clears[0].bottom());
        assert!(test.clears.iter().all(|rect| rect.bottom() < 200.0));
        test.app.backdrop = crate::backdrop::Backdrop::Opaque;
        test.frame(Vec::new());
        assert!(test.clears.is_empty());
    }

    /// Regression: the answer went into a copy, so no profile could be deleted.
    #[test]
    fn a_profile_can_be_deleted_in_the_window() {
        const NAME: &str = "_MY_CUSTOM_PROFILE";
        let mut test = WindowTest::open(NAME);
        test.click("Delete");
        test.click("No");
        assert!(test.app.inner.confirmations.is_empty());
        assert_eq!(test.app.inner.selected_profile, NAME);

        test.click("Delete");
        test.click("Yes");
        test.wait(|app| app.profile.is_some() && !app.profiles.iter().any(|p| p.name == NAME));
        assert!(test.app.inner.global_selected);
    }

    /// Regression: staged changes were lost without a word.
    #[test]
    fn opening_another_profile_asks_before_staged_changes_are_lost() {
        let mut test = WindowTest::open("Starfield");
        test.app
            .inner
            .stage_value(0x1095_DEF8, SettingValue::Dword(7));
        test.app.inner.select_profile("Control".into());
        test.frame(Vec::new());
        test.frame(Vec::new());
        test.click("No");
        assert_eq!(test.app.inner.selected_profile, "Starfield");
        assert_eq!(test.app.inner.edits.len(), 1);

        test.app.inner.create_profile("New".into());
        test.frame(Vec::new());
        test.frame(Vec::new());
        test.key(egui::Key::Escape);
        assert!(test.app.inner.confirmations.is_empty());
        assert_eq!(test.app.inner.edits.len(), 1);

        test.app.inner.select_profile("Control".into());
        test.frame(Vec::new());
        test.frame(Vec::new());
        test.click("Yes");
        test.wait(|app| app.profile.is_some());
        assert_eq!(test.app.inner.selected_profile, "Control");
        assert!(test.app.inner.edits.is_empty());
    }

    /// Regression: only the number of the driver's error was shown, and another profile opened.
    #[test]
    fn a_taken_profile_name_is_explained_and_changes_nothing() {
        let mut test = WindowTest::open("Starfield");
        test.app
            .inner
            .stage_value(0x1095_DEF8, SettingValue::Dword(7));
        test.app.inner.create_profile("Control".into());
        test.frame(Vec::new());
        let (message, ..) = test.app.inner.snackbar.clone().expect("message");
        assert_eq!(message, "a profile named “Control” already exists");
        assert_eq!(test.app.inner.selected_profile, "Starfield");
        assert!(test.app.inner.profile.is_some());
        assert_eq!(test.app.inner.edits.len(), 1);
    }

    /// Regression: a selected setting was bold and bright, like one that the user has changed.
    #[test]
    fn only_changed_settings_look_changed() {
        const VERTICAL_SYNC: u32 = 0x00A8_79CF;
        let mut test = WindowTest::open("Starfield");
        test.app.inner.search = "vertical sync".into();
        // Name, value and number of the only row with this name.
        let look = |test: &mut WindowTest, selected: bool| {
            test.app.inner.selected_setting_id = selected.then_some(VERTICAL_SYNC);
            test.frame(Vec::new());
            test.frame(Vec::new());
            let name = test
                .looks
                .iter()
                .position(|(text, ..)| text == "Vertical Sync");
            let row = &test.looks[name.expect("row")..][..3];
            row.iter()
                .map(|(_, font, color)| (font.family.to_string(), *color))
                .collect::<Vec<_>>()
        };
        let plain = look(&mut test, false);
        assert_eq!(look(&mut test, true), plain);
        test.app
            .inner
            .stage_value(VERTICAL_SYNC, SettingValue::Dword(0x0841_6747));
        let changed = look(&mut test, false);
        assert_eq!(look(&mut test, true), changed);
        for (plain, changed) in plain.iter().zip(&changed) {
            assert_ne!(plain.0, changed.0);
            assert_ne!(plain.1, changed.1);
        }
    }

    /// Regression: only the small icon showed where a value comes from.
    #[test]
    fn setting_names_have_the_color_of_their_state() {
        const VERTICAL_SYNC: u32 = 0x00A8_79CF;
        let name_color = |test: &mut WindowTest| {
            test.frame(Vec::new());
            test.frame(Vec::new());
            let mut looks = test.looks.iter();
            looks
                .find(|(text, ..)| text == "Vertical Sync")
                .expect("row")
                .2
        };
        let mut test = WindowTest::open("Starfield");
        test.app.inner.search = "vertical sync".into();
        let theme = test.app.theme();
        assert_eq!(name_color(&mut test), theme.text, "not assigned");
        let place = |test: &mut WindowTest, location| {
            let value = SettingValue::Dword(0x6092_5292);
            let state = crate::model::SettingState {
                id: VERTICAL_SYNC,
                driver_name: "Vertical Sync".into(),
                setting_type: SettingType::Dword,
                location,
                current_is_predefined: true,
                predefined_valid: true,
                predefined_value: value.clone(),
                current_value: value,
            };
            let profile = test.app.inner.profile.as_mut().expect("profile");
            profile.settings.insert(VERTICAL_SYNC, state);
        };
        place(&mut test, crate::model::SettingLocation::CurrentProfile);
        assert_eq!(name_color(&mut test), theme.green, "from NVIDIA");
        place(&mut test, crate::model::SettingLocation::GlobalProfile);
        assert_eq!(name_color(&mut test), theme.blue, "from the global profile");
        test.app
            .inner
            .stage_value(VERTICAL_SYNC, SettingValue::Dword(0x0841_6747));
        assert_eq!(name_color(&mut test), theme.text_strong, "changed");
    }

    #[test]
    fn the_profile_list_can_be_filtered_to_modified_profiles() {
        let mut test = WindowTest::open("Starfield");
        // An own file, because other tests load the shared one at the same time.
        let file = format!("nvoxide-picker-{}.xml", std::process::id());
        let file = std::env::temp_dir().join(file);
        test.app.inner.profile_prefs = crate::profile_prefs::ProfilePrefs::load_from(file.clone());
        test.app.inner.modified_profiles = None;
        test.app.inner.profile_picker_open = true;
        test.app
            .inner
            .profile_prefs
            .set_filter(ProfileFilter::Modified);
        test.app.inner.profile_picker_list_query = None;
        test.frame(Vec::new());
        test.frame(Vec::new());
        assert!(test.shows("Not searched yet — press Ctrl+R to look for modified profiles."));

        test.app.inner.rescan();
        test.wait(|app| app.modified_profiles.is_some() && !app.scan_in_progress);
        test.wait(|app| {
            let entries = &app.profile_picker_list.entries;
            entries
                .iter()
                .any(|entry| entry.name == "_MY_CUSTOM_PROFILE")
        });
        assert!(test.shows("_MY_CUSTOM_PROFILE"));
        assert!(test.shows("● Modified"));
        // The filters do not cover each other and stay in the window.
        let right = |text: &str| {
            let found = test.texts.iter().find(|(shown, _)| shown == text);
            found.expect("filter").1
        };
        assert!(right("○ Installed").right() < right("● Modified").left());
        assert!(right("● Modified").right() < 1400.0);
        std::fs::remove_file(&file).expect("saved filter");
    }

    /// Regression: selecting a setting moved its value to the right and down.
    #[test]
    fn selecting_a_setting_does_not_move_its_value() {
        const VERTICAL_SYNC: u32 = 0x00A8_79CF;
        let mut test = WindowTest::open("Starfield");
        test.app.inner.search = "vertical sync".into();
        for density in ["Modern", "Compact"] {
            test.app.inner.settings.display_density = density.into();
            let parsed = test.app.density();
            apply_upstream_theme(test.ctx.clone(), "DarkTheme.xaml", parsed);
            for scale in [1.0, 1.25, 1.5, 2.0] {
                test.ctx.set_pixels_per_point(scale);
                let mut value = |selected: bool| {
                    test.app.inner.selected_setting_id = selected.then_some(VERTICAL_SYNC);
                    for _ in 0..3 {
                        test.frame(Vec::new());
                    }
                    let mut texts = test.texts.iter();
                    texts
                        .find(|(text, _)| text == "Vertical Sync")
                        .expect("row");
                    texts.next().expect("value").clone()
                };
                let (plain, selected) = (value(false), value(true));
                assert_eq!(plain.0, selected.0);
                let moved = selected.1.min - plain.1.min;
                // Text is put on whole pixels.
                assert!(
                    moved.x.abs() < 0.1 && moved.y.abs() <= 0.51 / scale,
                    "{density} at {scale}: {moved:?}"
                );
            }
        }
    }

    /// Regression: moving the pressed pointer dragged the window and lost the click.
    #[test]
    fn window_buttons_work_when_the_pressed_pointer_moves() {
        use egui::ViewportCommand::{Close, Maximized, Minimized, StartDrag};
        let moved = |pos| egui::Event::PointerMoved(pos);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        // Presses, moves and releases; returns what the window was asked to do.
        let mut test = WindowTest::open("Starfield");
        let mut gesture = |from: Pos2, path: &[Pos2], frames: usize| {
            let mut commands = Vec::new();
            let to = *path.last().expect("end");
            let mut events = vec![vec![moved(from)], vec![button(from, true)]];
            events.extend(path.iter().map(|pos| vec![moved(*pos)]));
            events.extend(vec![Vec::new(); frames]);
            events.push(vec![button(to, false)]);
            events.push(Vec::new());
            for events in events {
                test.frame(events);
                commands.append(&mut test.commands);
            }
            commands
        };
        for (x, command) in [
            (1377.0, Close),
            (1331.0, Maximized(true)),
            (1285.0, Minimized(true)),
        ] {
            let from = Pos2::new(x, 20.0);
            let near = Pos2::new(x + 12.0, 40.0);
            let below = Pos2::new(x, 300.0);
            let done = [command];
            assert_eq!(gesture(from, &[from], 0), done, "click");
            assert_eq!(gesture(from, &[from], 20), done, "held for long");
            assert_eq!(gesture(from, &[near], 0), done, "moved");
            assert_eq!(gesture(from, &[below, near], 0), done, "came back");
            assert_eq!(gesture(from, &[below], 0), [], "released elsewhere");
            let bar = Pos2::new(250.0, 20.0);
            assert_eq!(gesture(bar, &[from], 0), [StartDrag], "pressed elsewhere");
        }
    }

    /// Regression: the arrow stayed green after a click, as if there were more to reset.
    #[test]
    fn the_reset_arrow_is_gray_once_the_reset_is_staged() {
        const CHANGED: u32 = 0x10E4_1E01;
        let mut test = WindowTest::open("_MY_CUSTOM_PROFILE");
        test.app.inner.search = "0x10E41E01".into();
        test.app.inner.selected_setting_id = Some(CHANGED);
        test.frame(Vec::new());
        test.frame(Vec::new());
        // The only green drawing in the right half of the list.
        let arrow = |test: &WindowTest| {
            let list = Rect::from_min_max(Pos2::new(700.0, 200.0), Pos2::new(1380.0, 600.0));
            let green = test.green.iter().find(|rect| list.contains_rect(**rect));
            green.map(|rect| rect.center())
        };
        let place = arrow(&test).expect("something to reset");
        test.click_at(place);
        assert!(staged_reset(&test.app.inner.edits, CHANGED));
        assert_eq!(arrow(&test), None);

        // Another value can be reset again.
        test.app.inner.stage_value(CHANGED, SettingValue::Dword(7));
        test.frame(Vec::new());
        assert!(arrow(&test).is_some());
    }

    /// Regression: "Discard" had almost the same color with and without changes.
    #[test]
    fn unavailable_toolbar_buttons_are_clearly_dimmer() {
        let mut test = WindowTest::open("Starfield");
        for theme in OriginalInspectorApp::THEME_ORDER {
            test.app.inner.settings.theme = theme.into();
            let background = test.app.theme().toolbar_bg;
            // Difference to the background, as it is seen.
            let contrast = |test: &mut WindowTest| {
                test.frame(Vec::new());
                let label = test.looks.iter().find(|(text, ..)| text == "Discard");
                let seen = background.blend(label.expect("button").2);
                (i32::from(seen.g()) - i32::from(background.g())).abs()
            };
            let unavailable = contrast(&mut test);
            test.app
                .inner
                .stage_value(0x1095_DEF8, SettingValue::Dword(7));
            let available = contrast(&mut test);
            test.app.inner.edits.settings.clear();
            assert!(
                unavailable * 2 < available && unavailable > 30,
                "{theme}: {unavailable} and {available}"
            );
        }
    }

    #[test]
    fn the_apply_button_is_bold_while_there_are_changes() {
        let mut test = WindowTest::open("Starfield");
        let bold = |test: &WindowTest| {
            let label = test
                .looks
                .iter()
                .find(|(t, ..)| t.starts_with("Apply Changes"));
            label.expect("button").1.family == egui::FontFamily::Name("Bold".into())
        };
        assert!(!bold(&test));
        test.app
            .inner
            .stage_value(0x1095_DEF8, SettingValue::Dword(7));
        test.frame(Vec::new());
        assert!(bold(&test));
        test.app.inner.discard_edits();
        test.frame(Vec::new());
        assert!(!bold(&test));
    }

    /// Regression: the list stayed open.
    #[test]
    fn enter_takes_a_typed_value_and_closes_the_list() {
        const VERTICAL_SYNC: u32 = 0x00A8_79CF;
        let mut test = WindowTest::open("Starfield");
        test.app.inner.search = "vertical sync".into();
        test.app.inner.selected_setting_id = Some(VERTICAL_SYNC);
        test.frame(Vec::new());
        test.frame(Vec::new());
        let value = test.app.inner.edit_text[&VERTICAL_SYNC].clone();
        // The number is also in the column to the right, so take the first one.
        let pos = test.texts.iter().find(|(shown, _)| *shown == value);
        let pos = pos.expect("value").1.center();
        for pressed in [true, false] {
            test.frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
        }
        test.frame(Vec::new());
        assert!(test.app.inner.value_menu.is_some());
        test.app
            .inner
            .edit_text
            .insert(VERTICAL_SYNC, "Force off".into());
        test.key(egui::Key::Enter);
        assert!(matches!(
            test.app.inner.edits.settings.get(&VERTICAL_SYNC),
            Some(crate::model::SettingEdit::Set {
                value: SettingValue::Dword(0x0841_6747),
                ..
            })
        ));
        assert!(test.app.inner.value_menu.is_none());
    }

    /// Regression: the box always had room for three lines.
    #[test]
    fn the_description_box_is_as_high_as_its_text() {
        let mut test = WindowTest::open("Starfield");
        test.app.inner.group_filter = VIEW_ALL.into();
        test.frame(Vec::new());
        let (mut heights, mut limited) = (Vec::new(), 0);
        for id in test.app.inner.layout_visible_ids() {
            test.app.inner.selected_setting_id = Some(id);
            let Some(text) = test.app.selected_description() else {
                continue;
            };
            test.frame(Vec::new());
            test.frame(Vec::new());
            let place = |wanted: &str| {
                let mut texts = test.texts.iter().rev();
                texts.find(|(shown, _)| shown == wanted).map(|text| text.1)
            };
            let title = place("DESCRIPTION").expect("title");
            let text = place(&text).expect("text");
            // The footer is 42 points high.
            let below = 920.0 - 42.0 - text.bottom();
            if text.height() > DESCRIPTION_MAX_HEIGHT - 40.0 {
                limited += 1;
            } else {
                assert!((8.0..24.0).contains(&below), "0x{id:08X}: {below}");
            }
            heights.push((920.0 - title.top()).round() as i32);
        }
        heights.sort_unstable();
        heights.dedup();
        println!("heights {heights:?}, {limited} at the limit");
        assert!(heights.len() > 1);
    }

    /// The box can grow with the next setting, which must not hide the row that was clicked.
    #[test]
    fn a_selected_row_is_not_covered_by_its_description() {
        let mut test = WindowTest::open("Starfield");
        test.app.inner.group_filter = VIEW_ALL.into();
        test.frame(Vec::new());
        // Rows right above the footer that have a description.
        let names: Vec<(u32, String)> = {
            let ids = test.app.inner.layout_visible_ids();
            let service = &mut test.app.inner.profile_meta_service;
            ids.into_iter()
                .map(|id| (id, service.snapshot(id)))
                .filter(|(_, meta)| !meta.description.trim().is_empty())
                .map(|(id, meta)| (id, display_name_for(meta.as_ref(), false)))
                .collect()
        };
        let mut lowest: Option<(u32, String, Rect)> = None;
        for (shown, rect) in &test.texts {
            let named = names.iter().find(|(_, name)| name == shown);
            if let Some((id, name)) = named
                && rect.bottom() < 870.0
                && lowest
                    .as_ref()
                    .is_none_or(|(.., low)| low.top() < rect.top())
            {
                lowest = Some((*id, name.clone(), *rect));
            }
        }
        let (id, name, rect) = lowest.expect("row with a description");
        assert!(rect.top() > 780.0, "{name} is not where the box will be");
        test.click_at(rect.center());
        for _ in 0..3 {
            test.frame(Vec::new());
        }
        assert_eq!(test.app.inner.selected_setting_id, Some(id));
        let place = |wanted: &str| {
            let text = test.texts.iter().find(|(shown, _)| shown == wanted);
            text.expect("shown").1
        };
        assert!(place(&name).bottom() < place("DESCRIPTION").top());
    }

    /// Regression: the entries reached far beyond their text, up to 600 points.
    #[test]
    fn toolbar_menus_are_as_wide_as_their_text() {
        let mut test = WindowTest::open("Starfield");
        for (button, longest) in [
            ("Defaults", "Reset this profile to NVIDIA defaults"),
            (
                "Export",
                "Include NVIDIA predefined values (current profile)",
            ),
            ("Import", "Import all profiles (NVIDIA text format)…"),
        ] {
            test.click(button);
            test.frame(Vec::new());
            let text = test.texts.iter().find(|(shown, _)| shown == longest);
            let text = text.unwrap_or_else(|| panic!("{longest} is cut off")).1;
            // Just outside the menu, right of its longest text.
            let outside = text.right_center() + Vec2::new(24.0, 0.0);
            let layer = test.ctx.layer_id_at(outside);
            assert!(
                layer.is_none_or(|layer| layer.order == egui::Order::Background),
                "{button}: {layer:?}"
            );
            let inside = test.ctx.layer_id_at(text.center()).expect("menu");
            assert_eq!(inside.order, egui::Order::Foreground);
            test.click_at(Pos2::new(700.0, 700.0));
        }
    }

    #[test]
    fn filter_menus_show_their_whole_text() {
        let mut test = WindowTest::open("Starfield");
        test.app.inner.filter_menu_open = true;
        test.frame(Vec::new());
        test.frame(Vec::new());
        assert!(test.shows("Common: add settings active in the profile"));
        assert!(test.shows("Add predefined app list to common values"));
        test.app.inner.filter_menu_open = false;
        test.app.inner.group_filter_open = true;
        test.frame(Vec::new());
        test.frame(Vec::new());
        for option in test.app.inner.view_options().iter().take(10) {
            assert!(test.shows(option), "{option}");
        }
    }

    #[test]
    fn resetting_a_profile_names_it() {
        let mut test = WindowTest::open("Starfield");
        test.click("Defaults");
        test.frame(Vec::new());
        test.click("Reset this profile to NVIDIA defaults");
        test.frame(Vec::new());
        test.frame(Vec::new());
        assert!(test.shows("Reset “Starfield” to NVIDIA's defaults?"));
    }

    /// Regression: with light apps in Windows, every dialog crashed nvoxide.
    #[test]
    fn dialogs_open_with_both_themes_of_windows() {
        let mut test = WindowTest::open("Starfield");
        for system_theme in [egui::Theme::Light, egui::Theme::Dark] {
            test.system_theme = Some(system_theme);
            test.app.inner.about_open = true;
            test.app.inner.create_profile_open = true;
            test.app.inner.add_application_open = true;
            test.app.inner.import_problems = Some("game.exe".into());
            test.app.inner.confirmations = [Confirmation::RestoreAll].into();
            // The first frame only measures the windows.
            test.frame(Vec::new());
            test.frame(Vec::new());
            for title in [
                "About nvoxide",
                "Create Profile",
                "Add Application",
                "Import incomplete",
            ] {
                assert!(test.shows(title), "{title} with {system_theme:?}");
            }
        }
    }

    /// Regression: only its button closed it.
    #[test]
    fn escape_closes_about_after_the_dialogs_above_it() {
        let mut test = WindowTest::open("_MY_CUSTOM_PROFILE");
        test.app.inner.about_open = true;
        test.frame(Vec::new());
        // The first frame only measures the window.
        test.frame(Vec::new());
        assert!(test.shows("About nvoxide"));
        test.app
            .inner
            .confirmations
            .push_back(Confirmation::RestoreAll);
        test.frame(Vec::new());
        test.key(egui::Key::Escape);
        assert!(test.app.inner.confirmations.is_empty());
        assert!(test.app.inner.about_open);
        test.key(egui::Key::Escape);
        assert!(!test.app.inner.about_open);
    }

    #[test]
    fn ctrl_d_marks_a_favorite_but_ctrl_alt_d_does_not() {
        for (alt, expected) in [(false, true), (true, false)] {
            let modifiers = egui::Modifiers {
                alt,
                ..egui::Modifiers::CTRL | egui::Modifiers::COMMAND
            };
            let ctx = egui::Context::default();
            let input = egui::RawInput {
                events: vec![
                    egui::Event::ModifiersChanged(modifiers),
                    egui::Event::Key {
                        key: egui::Key::D,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    },
                ],
                ..Default::default()
            };
            let mut seen = false;
            let mut output = ctx.run_ui(input, |ui| seen |= ui.input(favorite_shortcut));
            output.textures_delta.clear();
            assert_eq!(seen, expected);
        }
    }

    fn primary_button(pressed: bool, x: f32) -> egui::Event {
        egui::Event::PointerButton {
            pos: Pos2::new(x, 50.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn column_handle_reports_double_clicks() {
        let (_, double_clicked) = drive_column_handle(&[
            (0.10, egui::Event::PointerMoved(Pos2::new(200.0, 50.0))),
            (0.15, primary_button(true, 200.0)),
            (0.20, primary_button(false, 200.0)),
            (0.25, primary_button(true, 200.0)),
            (0.30, primary_button(false, 200.0)),
        ]);
        assert!(double_clicked, "double-click must reach the auto-fit");
    }

    #[test]
    fn column_handle_follows_the_pointer_when_dragged() {
        let (dragged, double_clicked) = drive_column_handle(&[
            (0.10, egui::Event::PointerMoved(Pos2::new(200.0, 50.0))),
            (0.15, primary_button(true, 200.0)),
            (0.20, egui::Event::PointerMoved(Pos2::new(230.0, 50.0))),
            (0.25, egui::Event::PointerMoved(Pos2::new(260.0, 50.0))),
            (0.30, primary_button(false, 260.0)),
        ]);
        assert_eq!(dragged, 60.0);
        assert!(!double_clicked);
    }
}
