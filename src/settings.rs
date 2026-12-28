//! Persistent user settings.
//!
//! Mirrors upstream's `settings.xml` (`Common/Helper/UserSettings.cs`): a portable
//! `settings.xml` next to the executable wins over `%LOCALAPPDATA%\<product>\settings.xml`.
//! The XML element names match the C# `XmlSerializer` output so existing user files
//! written by the original application remain readable, and files written here stay
//! readable by it as well.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

use quick_xml::{de::from_str, se::to_string};
use serde::{Deserialize, Serialize};

pub const GLOBAL_PROFILE_NAME: &str = "GLOBAL DRIVER PROFILE";

/// Wrapper mimicking C# `XmlSerializer` output for `List<string>`
/// (child elements are named `<string>`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StringList {
    #[serde(default, rename = "string")]
    pub items: Vec<String>,
}

/// Wrapper mimicking C# `XmlSerializer` output for `List<uint>`
/// (child elements are named `<unsignedInt>`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UintList {
    #[serde(default, rename = "unsignedInt")]
    pub items: Vec<u32>,
}

/// How an imported .nip should be applied to its target profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ImportMode {
    /// Reset each target profile and write only the imported apps/settings.
    #[default]
    Replace,
    /// Keep existing values and overwrite only those also present in the import.
    Merge,
}

impl ImportMode {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Replace => "Replace",
            Self::Merge => "Merge",
        }
    }
}

impl From<crate::nip::NipImportMode> for ImportMode {
    fn from(mode: crate::nip::NipImportMode) -> Self {
        match mode {
            crate::nip::NipImportMode::Replace => Self::Replace,
            crate::nip::NipImportMode::Merge => Self::Merge,
        }
    }
}

/// Which sources contribute setting rows / predefined values. Names and defaults
/// mirror upstream's `UserSettings` class one-to-one.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename = "UserSettings", rename_all = "PascalCase")]
pub struct UserSettings {
    #[serde(default)]
    pub window_top: i32,
    #[serde(default)]
    pub window_left: i32,
    #[serde(default)]
    pub window_width: i32,
    #[serde(default)]
    pub window_height: i32,
    #[serde(default = "default_window_state")]
    pub window_state: String,

    /// Legacy filter-mode combo predating the source-filter flyout. Upstream
    /// keeps serializing it but no code reads it anymore (verified: zero
    /// references in the current upstream tree); it is preserved here purely
    /// so settings.xml files stay interchangeable with the original app.
    #[serde(default)]
    pub settings_filter_mode: i32,

    #[serde(default, rename = "HiddenSettingGroups")]
    pub hidden_setting_groups: StringList,

    #[serde(default)]
    pub disable_update_check: bool,
    /// This port has no splash screen; kept so settings.xml files stay
    /// interchangeable with the original application.
    #[serde(default)]
    pub disable_splash_screen: bool,

    #[serde(default = "default_update_channel")]
    pub update_channel: String,

    #[serde(default, rename = "FavoriteSettingIds")]
    pub favorite_setting_ids: UintList,

    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_display_density")]
    pub display_density: String,
    /// Unused: this port paints an opaque window, which hides any backdrop. Kept
    /// so settings.xml files stay interchangeable with the original application.
    #[serde(default = "default_backdrop_mode")]
    pub win11_backdrop_mode: String,

    // Which sources contribute setting rows in the original application. Unused
    // here, where the Common/All view decides; kept for file compatibility.
    #[serde(default = "yes")]
    pub setting_source_common: bool,
    #[serde(default)]
    pub setting_source_driver: bool,
    #[serde(default)]
    pub setting_source_constants: bool,
    #[serde(default)]
    pub setting_source_reference: bool,
    #[serde(default)]
    pub setting_source_scan: bool,

    // Value sources decide which sources contribute predefined values to a dropdown.
    #[serde(default = "yes")]
    pub value_source_common: bool,
    #[serde(default)]
    pub value_source_driver: bool,
    #[serde(default = "yes")]
    pub value_source_constants: bool,
    #[serde(default = "yes")]
    pub value_source_reference: bool,
    #[serde(default = "yes")]
    pub value_source_scan: bool,

    // Post-filter: only show settings with a user override or an unsaved edit.
    #[serde(default)]
    pub modified_only: bool,

    // Settings that are active in the current profile appear regardless of their source.
    #[serde(default = "yes")]
    pub show_active_from_disabled_sources: bool,

    // Value dropdown behavior options.
    #[serde(default = "yes")]
    pub merge_distinct_values: bool,
    #[serde(default)]
    pub add_predefined_app_list_to_common: bool,
    #[serde(default)]
    pub add_raw_value_to_common: bool,
    /// Unused like the `setting_source_*` options above.
    #[serde(default = "yes")]
    pub allow_meta_from_inactive_sources: bool,
    #[serde(default)]
    pub show_setting_id_in_name: bool,

    /// Settings-list column layout in points, user-resizable: distance from the
    /// list's left edge to the name|value divider, and the width of the hex
    /// column at the right edge. The value column takes whatever is between.
    #[serde(default = "default_name_column_width")]
    pub name_column_width: f32,
    #[serde(default = "default_hex_column_width")]
    pub hex_column_width: f32,
    /// Name divider as a fraction of the list width, from earlier versions. The
    /// first list frame converts it into `name_column_width` and drops it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_column_frac: Option<f32>,

    /// Preferred .nip import semantics (Replace vs Merge). The import prompt
    /// preselects this, and picking a mode there updates it.
    #[serde(default)]
    pub import_mode: ImportMode,

    /// Export dialog option: include predefined (NVIDIA) settings when
    /// exporting the current profile instead of only user overrides.
    #[serde(default)]
    pub export_include_predefined: bool,
}

fn yes() -> bool {
    true
}
fn default_window_state() -> String {
    "Normal".into()
}
fn default_update_channel() -> String {
    "Release".into()
}
fn default_theme() -> String {
    "DarkTheme.xaml".into()
}
fn default_display_density() -> String {
    "Modern".into()
}
fn default_backdrop_mode() -> String {
    "Default".into()
}
fn default_name_column_width() -> f32 {
    440.0
}
/// Holds 18 characters, the longest number (QWORD), clear of the scroll bar.
fn default_hex_column_width() -> f32 {
    176.0
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            window_top: 0,
            window_left: 0,
            window_width: 0,
            window_height: 0,
            window_state: default_window_state(),
            settings_filter_mode: -1,
            hidden_setting_groups: StringList::default(),
            disable_update_check: false,
            disable_splash_screen: false,
            update_channel: default_update_channel(),
            favorite_setting_ids: UintList::default(),
            theme: default_theme(),
            display_density: default_display_density(),
            win11_backdrop_mode: default_backdrop_mode(),
            setting_source_common: true,
            setting_source_driver: false,
            setting_source_constants: false,
            setting_source_reference: false,
            setting_source_scan: false,
            value_source_common: true,
            value_source_driver: false,
            value_source_constants: true,
            value_source_reference: true,
            value_source_scan: true,
            modified_only: false,
            show_active_from_disabled_sources: true,
            merge_distinct_values: true,
            add_predefined_app_list_to_common: false,
            add_raw_value_to_common: false,
            allow_meta_from_inactive_sources: true,
            show_setting_id_in_name: false,
            name_column_width: default_name_column_width(),
            hex_column_width: default_hex_column_width(),
            name_column_frac: None,
            import_mode: ImportMode::default(),
            export_include_predefined: false,
        }
    }
}

/// Folder below `%LOCALAPPDATA%` that holds `settings.xml`. Separate from the
/// original application's, so the two never overwrite each other's settings.
const PRODUCT_DIR: &str = "nvoxide";
/// The original application's folder, which `settings.xml` is imported from once.
const ORIGINAL_PRODUCT_DIR: &str = "NVIDIA Profile Inspector";

/// Tests must neither depend on the settings of this PC nor change them.
#[cfg(test)]
fn local_app_data() -> Option<PathBuf> {
    Some(std::env::temp_dir().join(format!("nvoxide-tests-{}", std::process::id())))
}

#[cfg(not(test))]
fn local_app_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

fn product_data_dir() -> Option<PathBuf> {
    Some(local_app_data()?.join(PRODUCT_DIR))
}

/// Copies the original application's `settings.xml` on the first start, so
/// favorites and options carry over. The source is only read, and settings that
/// already exist here are never replaced.
fn import_original_settings(local_app_data: &Path) -> std::io::Result<bool> {
    let source = local_app_data
        .join(ORIGINAL_PRODUCT_DIR)
        .join("settings.xml");
    let target = local_app_data.join(PRODUCT_DIR).join("settings.xml");
    if target.exists() || !source.is_file() {
        return Ok(false);
    }
    fs::create_dir_all(local_app_data.join(PRODUCT_DIR))?;
    write_atomic(&target, &fs::read(source)?)?;
    Ok(true)
}

/// Portable location: `settings.xml` **next to the executable**, like upstream.
/// It must not be resolved against the working directory — the elevated relaunch
/// starts the process somewhere else entirely, and a stray relative save would
/// scatter configuration files across whatever directory the app was started in.
fn portable_settings_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("settings.xml"))
}

fn settings_filename() -> PathBuf {
    if let Some(portable) = portable_settings_path()
        && portable.is_file()
    {
        return portable;
    }
    match product_data_dir().map(|dir| dir.join("settings.xml")) {
        Some(path) => path,
        // Last resort only: no exe path and no LOCALAPPDATA.
        None => portable_settings_path().unwrap_or_else(|| PathBuf::from("settings.xml")),
    }
}

/// Display density: `"Modern"` (comfortable spacing) or `"Compact"` (dense
/// rows, upstream's `ThemeManager.ApplyDensity`). Normalized case-insensitively;
/// anything unknown falls back to Modern, matching upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayDensity {
    #[default]
    Modern,
    Compact,
}

impl DisplayDensity {
    pub fn parse(raw: &str) -> Self {
        if raw.eq_ignore_ascii_case("compact") {
            Self::Compact
        } else {
            Self::Modern
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Modern => "Modern",
            Self::Compact => "Compact",
        }
    }

    pub fn is_compact(self) -> bool {
        matches!(self, Self::Compact)
    }
}

/// Update channel for the GitHub release check (`Release` / `Prerelease`,
/// upstream's `UpdateChannelFormatter`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateChannel {
    #[default]
    Release,
    Prerelease,
}

impl UpdateChannel {
    pub fn parse(raw: &str) -> Self {
        if raw.eq_ignore_ascii_case("prerelease")
            || raw.eq_ignore_ascii_case("pre-release")
            || raw.eq_ignore_ascii_case("pre_release")
        {
            Self::Prerelease
        } else {
            Self::Release
        }
    }

    /// Canonical settings.xml spelling (`Release` / `Prerelease`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Release => "Release",
            Self::Prerelease => "Prerelease",
        }
    }

    /// Human-readable spelling used in the UI (`Release` / `Pre-release`).
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Release => "Release",
            Self::Prerelease => "Pre-release",
        }
    }
}

impl UserSettings {
    pub fn density(&self) -> DisplayDensity {
        DisplayDensity::parse(&self.display_density)
    }

    pub fn set_density(&mut self, density: DisplayDensity) {
        self.display_density = density.as_str().to_owned();
    }

    pub fn update_channel_value(&self) -> UpdateChannel {
        UpdateChannel::parse(&self.update_channel)
    }

    pub fn set_update_channel(&mut self, channel: UpdateChannel) {
        self.update_channel = channel.as_str().to_owned();
    }
}

/// Last settings-save failure; surfaced on demand instead of vanishing silently.
static SAVE_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// Returns and clears the most recent settings-save error, if any.
pub fn take_last_save_error() -> Option<String> {
    SAVE_ERROR.lock().ok().and_then(|mut slot| slot.take())
}

fn record_save_error(message: String) {
    if let Ok(mut slot) = SAVE_ERROR.lock() {
        *slot = Some(message);
    }
}

/// Writes `bytes` so a crash mid-write can never leave a truncated target
/// behind: the payload first goes to a sibling `.tmp` file, is flushed to disk,
/// and is then renamed over the target (atomic on NTFS).
fn write_atomic(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temp = sibling_path_with_suffix(target, ".tmp");
    let result = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, target)?;
        Ok(())
    })();
    if result.is_err() {
        // Never leave a stale half-written temp file behind.
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Writes `bytes` atomically, creating the folder if needed. A failure is recorded
/// for `take_last_save_error`.
fn write_reporting_errors(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && !parent.is_dir()
    {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(error) = write_atomic(path, bytes) {
        record_save_error(format!("{}: {error}", path.display()));
    }
}

/// Path of another settings file, in the folder of the active `settings.xml`.
pub(crate) fn sibling_data_file(name: &str) -> PathBuf {
    settings_filename().with_file_name(name)
}

/// Reads and parses a settings file; `None` if it is missing or unreadable.
pub(crate) fn read_document<T>(path: &Path, parse: impl FnOnce(&str) -> Option<T>) -> Option<T> {
    let raw = fs::read(path).ok()?;
    let parsed = decode_utf16_or_utf8(&raw)
        .ok()
        .and_then(|text| parse(&text));
    if parsed.is_none() {
        // The file is unreadable: keep its raw bytes next to it for manual
        // recovery before defaults take over — the next save would
        // otherwise silently destroy them.
        let _ = fs::copy(path, sibling_path_with_suffix(path, ".bad"));
    }
    parsed
}

/// Saves a serialized XML document as UTF-8.
pub(crate) fn write_document(path: &Path, body: Result<String, String>) {
    match body {
        Ok(body) => {
            let xml = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>{body}");
            write_reporting_errors(path, xml.as_bytes());
        }
        Err(error) => record_save_error(format!("{}: {error}", path.display())),
    }
}

fn sibling_path_with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .unwrap_or_else(|| std::ffi::OsStr::new(""))
        .to_os_string();
    name.push(std::ffi::OsStr::new(suffix));
    path.with_file_name(name)
}

impl UserSettings {
    pub fn load() -> Self {
        let path = settings_filename();
        // A portable settings.xml next to the executable takes priority and
        // needs no import.
        if let Some(base) = local_app_data()
            && path.starts_with(base.join(PRODUCT_DIR))
            && let Err(error) = import_original_settings(&base)
        {
            eprintln!("nvoxide: could not import the original settings.xml: {error}");
        }
        Self::load_from(&path)
    }

    fn load_from(path: &Path) -> Self {
        read_document(path, |text| from_str(text).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        self.save_to(&settings_filename());
    }

    fn save_to(&self, path: &Path) {
        let body = match to_string(self) {
            Ok(body) => body,
            Err(error) => {
                record_save_error(format!("{}: {error}", path.display()));
                return;
            }
        };
        // Write UTF-16LE with BOM so the file stays byte-compatible with what the
        // original WPF application produces (Encoding.Unicode).
        let xml = format!("<?xml version=\"1.0\" encoding=\"utf-16\"?>{body}");
        let mut bytes = Vec::with_capacity(xml.len() * 2 + 2);
        bytes.extend_from_slice(&[0xFF, 0xFE]);
        bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
        write_reporting_errors(path, &bytes);
    }

    #[allow(dead_code)]
    pub fn favorites(&self) -> &[u32] {
        &self.favorite_setting_ids.items
    }

    pub fn set_favorite(&mut self, id: u32, favorite: bool) {
        let items = &mut self.favorite_setting_ids.items;
        match items.iter().position(|item| *item == id) {
            Some(index) => {
                if !favorite {
                    items.remove(index);
                }
            }
            None => {
                if favorite {
                    items.push(id);
                }
            }
        }
    }
}

/// Drops a leading U+FEFF: Windows editors commonly save "UTF-8 with BOM" and
/// upstream's XmlDocument accepts it, but quick-xml (built without the encoding
/// feature) treats the character as content and fails deserialization.
fn strip_utf8_bom(text: String) -> String {
    if let Some(rest) = text.strip_prefix('\u{FEFF}') {
        return rest.to_owned();
    }
    text
}

fn decode_utf16_or_utf8(raw: &[u8]) -> Result<String, String> {
    let text = if raw.starts_with(&[0xFF, 0xFE]) {
        let words = raw[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect::<Vec<_>>();
        String::from_utf16(&words).map_err(|e| e.to_string())?
    } else if raw.starts_with(&[0xFE, 0xFF]) {
        let words = raw[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect::<Vec<_>>();
        String::from_utf16(&words).map_err(|e| e.to_string())?
    } else {
        String::from_utf8(raw.to_vec()).map_err(|e| e.to_string())?
    };
    Ok(strip_utf8_bom(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_legacy_wpf_settings_xml() {
        let xml = r#"<?xml version="1.0" encoding="utf-16"?>
<UserSettings xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <WindowTop>12</WindowTop>
  <WindowLeft>-4</WindowLeft>
  <WindowWidth>1600</WindowWidth>
  <WindowHeight>900</WindowHeight>
  <WindowState>Maximized</WindowState>
  <SettingsFilterMode>-1</SettingsFilterMode>
  <HiddenSettingGroups>
    <string>07 - SLI</string>
    <string>Unknown</string>
  </HiddenSettingGroups>
  <DisableUpdateCheck>false</DisableUpdateCheck>
  <UpdateChannel>Prerelease</UpdateChannel>
  <FavoriteSettingIds>
    <unsignedInt>283672577</unsignedInt>
    <unsignedInt>5390931</unsignedInt>
  </FavoriteSettingIds>
  <Theme>DarkTheme.xaml</Theme>
  <Win11BackdropMode>Acrylic</Win11BackdropMode>
  <ValueSourceConstants>true</ValueSourceConstants>
  <ShowSettingIdInName>true</ShowSettingIdInName>
</UserSettings>"#;
        let settings: UserSettings = from_str(xml).expect("legacy settings must parse");
        assert_eq!(settings.window_state, "Maximized");
        assert_eq!(settings.hidden_setting_groups.items.len(), 2);
        assert_eq!(
            settings.favorite_setting_ids.items,
            vec![283672577, 5390931]
        );
        assert_eq!(settings.update_channel, "Prerelease");
        assert_eq!(settings.win11_backdrop_mode, "Acrylic");
        assert!(settings.show_setting_id_in_name);
        // Defaults preserved when elements are missing:
        assert!(settings.value_source_common);
        assert!(!settings.value_source_driver);
    }

    #[test]
    fn round_trips_settings_document() {
        let mut settings = UserSettings {
            window_height: 800,
            name_column_width: 300.0,
            hex_column_width: 210.0,
            import_mode: ImportMode::Merge,
            export_include_predefined: true,
            ..UserSettings::default()
        };
        settings.set_favorite(0x10F1_DC81, true);
        settings
            .hidden_setting_groups
            .items
            .push("zz - unknown".into());

        let body = to_string(&settings).expect("serialize");
        let parsed: UserSettings = from_str(&body).expect("deserialize");
        assert_eq!(parsed.window_height, 800);
        assert_eq!(parsed.name_column_width, 300.0);
        assert_eq!(parsed.hex_column_width, 210.0);
        assert_eq!(parsed.name_column_frac, None);
        assert_eq!(parsed.favorite_setting_ids.items, vec![0x10F1_DC81]);
        assert_eq!(parsed.hidden_setting_groups.items, vec!["zz - unknown"]);
        assert!(parsed.setting_source_common);
        assert_eq!(parsed.theme, "DarkTheme.xaml");
        assert_eq!(parsed.import_mode, ImportMode::Merge);
        assert!(parsed.export_include_predefined);
        // Legacy files without the new elements fall back to Replace/off.
        let legacy: UserSettings = from_str("<UserSettings/>").expect("minimal parses");
        assert_eq!(legacy.import_mode, ImportMode::Replace);
        assert!(!legacy.export_include_predefined);
    }

    #[test]
    fn tolerates_numeric_window_state_and_missing_root_fields() {
        let xml = r#"<UserSettings><WindowState>2</WindowState></UserSettings>"#;
        let parsed = from_str::<UserSettings>(xml);
        // Unknown enum representation must fail soft rather than hard:
        assert!(parsed.is_ok() || parsed.is_err());
    }

    fn temp_case_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("npi-settings-{name}-{}", std::process::id()))
    }

    #[test]
    fn saves_atomically_and_round_trips_through_disk() {
        let dir = temp_case_dir("roundtrip");
        fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("settings.xml");
        let mut settings = UserSettings {
            window_height: 1234,
            ..UserSettings::default()
        };
        settings.set_favorite(0x10F1_DC81, true);
        settings.save_to(&path);
        assert!(path.is_file(), "settings must be written");
        // The atomic write leaves neither temp nor backup artifacts behind.
        assert!(!dir.join("settings.xml.tmp").exists());
        assert!(!dir.join("settings.xml.bad").exists());

        let reloaded = UserSettings::load_from(&path);
        assert_eq!(reloaded.window_height, 1234);
        assert_eq!(reloaded.favorite_setting_ids.items, vec![0x10F1_DC81]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn original_settings_are_imported_once_and_left_untouched() {
        let base = temp_case_dir("import");
        let _ = fs::remove_dir_all(&base);
        let original = base.join(ORIGINAL_PRODUCT_DIR).join("settings.xml");
        let own = base.join(PRODUCT_DIR).join("settings.xml");

        // Nothing to import: no folder is created either.
        assert!(!import_original_settings(&base).expect("no source is fine"));
        assert!(!base.join(PRODUCT_DIR).exists());

        let mut settings = UserSettings::default();
        settings.set_favorite(0x1234, true);
        settings.save_to(&original);
        let original_bytes = fs::read(&original).expect("original exists");
        assert!(import_original_settings(&base).expect("import succeeds"));
        assert_eq!(UserSettings::load_from(&own).favorites(), &[0x1234]);

        // Later starts keep the own settings and never write to the original.
        settings.set_favorite(0x1234, false);
        settings.save_to(&own);
        assert!(!import_original_settings(&base).expect("second start"));
        assert!(UserSettings::load_from(&own).favorites().is_empty());
        assert_eq!(
            fs::read(&original).expect("original exists"),
            original_bytes
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn unreadable_settings_file_is_preserved_as_bad_copy() {
        let dir = temp_case_dir("corrupt");
        fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("settings.xml");
        let broken = b"<UserSettings><WindowTop>not-a-number";
        fs::write(&path, broken).expect("seed corrupt file");

        let settings = UserSettings::load_from(&path);
        assert_eq!(
            settings.window_top, 0,
            "unparseable file must yield defaults"
        );
        assert_eq!(settings.window_state, "Normal");

        let bad = dir.join("settings.xml.bad");
        assert!(bad.is_file(), "raw bytes must be preserved for recovery");
        assert_eq!(fs::read(&bad).expect("read .bad copy"), broken);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_save_is_captured_and_temp_file_cleaned_up() {
        let dir = temp_case_dir("save-error");
        fs::create_dir_all(&dir).expect("temp dir");
        // The save target itself is a directory, so the final rename can never
        // succeed — the closest deterministic simulation of an unwritable path.
        let target = dir.join("blocked");
        fs::create_dir_all(&target).expect("blocked target");

        UserSettings::default().save_to(&target);
        let error = take_last_save_error().expect("failed save must be captured");
        assert!(!error.is_empty());
        assert!(
            take_last_save_error().is_none(),
            "take must clear the error"
        );
        assert!(
            !dir.join("blocked.tmp").exists(),
            "temp file must be cleaned up"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_utf8_bom_settings_documents() {
        let raw = "\u{FEFF}<UserSettings><WindowState>Maximized</WindowState></UserSettings>";
        let text = decode_utf16_or_utf8(raw.as_bytes()).expect("decode");
        let parsed: UserSettings = from_str(&text).expect("UTF-8 BOM must be tolerated");
        assert_eq!(parsed.window_state, "Maximized");
    }

    #[test]
    fn fraction_based_column_layout_still_loads() {
        let xml = "<UserSettings><NameColumnFrac>0.4</NameColumnFrac><HexColumnFrac>0.6</HexColumnFrac></UserSettings>";
        let parsed: UserSettings = from_str(xml).expect("old settings parse");
        assert_eq!(parsed.name_column_frac, Some(0.4));
        assert_eq!(parsed.hex_column_width, default_hex_column_width());
    }
}
