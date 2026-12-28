//! Setting metadata resolution across the five upstream sources
//! (port of `Common/Meta/*` and `Common/DrsSettingsMetaService.cs`).
//!
//! Sources, with their original enum ordering (names win by ascending order) and
//! value-name / type priorities:
//!
//! | Source              | Order | ValueNamePrio | TypePrio |
//! |---------------------|-------|---------------|----------|
//! | CustomSettings      | 10    | 1             | 3        |
//! | DriverSettings      | 20    | 5             | 1        |
//! | ConstantSettings    | 30    | 2             | 5        |
//! | ReferenceSettings   | 40    | 4             | 4        |
//! | ScannedSettings     | 50    | 3             | 2        |

use std::collections::{BTreeSet, HashMap};

use crate::dlss;
use crate::driver_constants;
use crate::drs_util;
use crate::model::SettingType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    Custom,
    Driver,
    Constants,
    Reference,
    Scanned,
}

impl Source {
    pub fn all() -> [Source; 5] {
        [
            Self::Custom,
            Self::Driver,
            Self::Constants,
            Self::Reference,
            Self::Scanned,
        ]
    }

    /// Display name used by the filter flyout.
    #[allow(dead_code)]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Custom => "Common",
            Self::Driver => "Driver",
            Self::Constants => "Constants",
            Self::Reference => "Reference",
            Self::Scanned => "Scan",
        }
    }
}

/// One predefined value candidate together with its source label.
#[derive(Debug, Clone, PartialEq)]
pub struct SourcedValue {
    pub source: Source,
    /// Insertion position inside its own source list (drives stable final ordering).
    pub pos: usize,
    pub name: String,
    pub value: SourcedValueKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SourcedValueKind {
    Dword(u32),
    Qword(u64),
    String(String),
    Binary(Vec<u8>),
}

impl SourcedValueKind {
    fn key(&self) -> String {
        match self {
            // Numeric/string values merge by their literal value; binary uses a hex key.
            Self::Dword(v) => format!("d{v}"),
            Self::Qword(v) => format!("q{v}"),
            Self::String(v) => format!("s{v}"),
            Self::Binary(bytes) => format!(
                "b{}",
                bytes.iter().map(|b| format!("{b:02X}")).collect::<String>()
            ),
        }
    }
}

/// Resolved aggregate for one setting id — consumed directly by the UI.
#[derive(Debug, Clone)]
#[allow(dead_code)] // is_api_exposed/default_value mirror upstream metadata consumers
pub struct SettingMeta {
    pub id: u32,
    pub setting_type: SettingType,
    pub name: Option<String>,
    pub group_name: Option<String>,
    pub alternate_names: Option<String>,
    pub description: String,
    pub is_api_exposed: bool,
    pub is_setting_hidden: bool,

    pub default_value: Option<SourcedValueKind>,
    pub dword_values: Vec<SourcedValue>,
    pub qword_values: Vec<SourcedValue>,
    pub string_values: Vec<SourcedValue>,
    pub binary_values: Vec<SourcedValue>,
}

// ---------------------------------------------------------------------------
// Source implementations
// ---------------------------------------------------------------------------

/// Entry stored per XML catalog (CSN or Reference).
#[derive(Debug, Clone, Default)]
pub struct XmlEntry {
    pub name: String,
    pub description: String,
    pub group: String,
    pub alternate_names: String,
    pub fallback_type: Option<SettingType>,
    pub hidden: bool,
    /// Carried from <HasConstraints>; informational, never filters behavior.
    #[allow(dead_code)]
    pub has_constraints: bool,
    pub min_driver: f32,
    pub max_driver: f32,
    pub override_default: Option<u64>,
    /// Ordered `<CustomSettingValue>` list: `(friendly name, hex value as u64)`.
    pub values: Vec<(String, u64)>,
    /// FallbackType == "BINARY" selects the binary code paths for this entry.
    pub binary_fallback: bool,
}

impl XmlEntry {
    fn is_binary(&self) -> bool {
        self.binary_fallback
    }
}

/// Shared implementation of CustomSettingMetaService; `source` distinguishes the
/// CSN copy from the Reference.xml copy.
pub struct XmlMetaSource {
    pub source: Source,
    pub entries: HashMap<u32, XmlEntry>,
}

fn map_fallback_type(raw: &str) -> Option<SettingType> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "" | "DWORD" => None,
        "STRING" | "WIDESTRING" => Some(SettingType::WideString),
        "ANSISTRING" => Some(SettingType::AnsiString),
        "BINARY" => Some(SettingType::Binary),
        "QWORD" => Some(SettingType::Qword),
        _ => None,
    }
}

impl XmlMetaSource {
    pub fn from_entries(source: Source, entries: HashMap<u32, XmlEntry>) -> Self {
        Self { source, entries }
    }

    fn entry(&self, id: u32) -> Option<&XmlEntry> {
        self.entries.get(&id)
    }

    /// `CustomSettingMetaService.IsSettingHidden` including driver-range logic.
    pub fn is_setting_hidden(&self, id: u32, driver_version: f32) -> bool {
        let setting = self.entry(id);
        if driver_version > 0.0 {
            if driver_version > 425.31 && (id & 0xFF00_0000) == 0x7000_0000 {
                return true; // 3D vision settings removed after 425.31
            }
            let Some(setting) = setting else { return false };
            if setting.min_driver > 0.0 && setting.min_driver > driver_version {
                return true;
            }
            if setting.max_driver > 0.0 && setting.max_driver < driver_version {
                return true;
            }
        }
        setting.map(|setting| setting.hidden).unwrap_or(false)
    }

    pub fn description_of(&self, id: u32) -> Option<&str> {
        self.entry(id).map(|entry| entry.description.as_str())
    }

    fn format_value_name(&self, friendly: &str, hex_prefix: &str) -> String {
        let name = dlss::replace_dlss_versions(friendly);
        if self.source != Source::Reference {
            return name;
        }
        if !hex_prefix.is_empty() && name.starts_with(hex_prefix) {
            return name;
        }
        format!("{hex_prefix} {name}")
    }
}

impl MetaSourceService for XmlMetaSource {
    fn source(&self) -> Source {
        self.source
    }

    fn ids(&self) -> Vec<u32> {
        self.entries.keys().copied().collect()
    }

    fn value_type(&self, id: u32) -> Option<SettingType> {
        self.entry(id).and_then(|entry| entry.fallback_type)
    }

    fn name(&self, id: u32) -> Option<String> {
        let entry = self.entry(id)?;
        (!entry.name.is_empty()).then(|| dlss::replace_dlss_versions(&entry.name))
    }

    fn group(&self, id: u32) -> Option<String> {
        let entry = self.entry(id)?;
        (!entry.group.trim().is_empty()).then(|| entry.group.clone())
    }

    fn alternates(&self, id: u32) -> Option<String> {
        self.entry(id).map(|entry| entry.alternate_names.clone())
    }

    fn dword_default(&self, id: u32) -> Option<u32> {
        self.entry(id)?
            .override_default
            .and_then(|value| u32::try_from(value).ok())
    }

    fn qword_default(&self, id: u32) -> Option<u64> {
        self.entry(id)?.override_default
    }

    fn string_default(&self, _id: u32) -> Option<String> {
        None
    }

    fn binary_default(&self, id: u32) -> Option<Vec<u8>> {
        let entry = self.entry(id)?;
        if entry.is_binary()
            && let Some(default) = entry.override_default
        {
            return drs_util::parse_binary_by_input_safe(&format!("{default:#x}"));
        }
        None
    }

    fn dword_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let entry = self.entry(id)?;
        Some(
            entry
                .values
                .iter()
                .enumerate()
                .filter_map(|(pos, (name, raw))| {
                    let value = u32::try_from(*raw).ok()?;
                    let prefix = drs_util::dword_string(value);
                    Some(SourcedValue {
                        source: self.source,
                        pos,
                        name: self.format_value_name(name, &prefix),
                        value: SourcedValueKind::Dword(value),
                    })
                })
                .collect(),
        )
    }

    fn qword_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let entry = self.entry(id)?;
        if entry.values.is_empty() {
            return None;
        }
        Some(
            entry
                .values
                .iter()
                .enumerate()
                .map(|(pos, (name, raw))| {
                    let prefix = drs_util::qword_string(*raw);
                    SourcedValue {
                        source: self.source,
                        pos,
                        name: self.format_value_name(name, &prefix),
                        value: SourcedValueKind::Qword(*raw),
                    }
                })
                .collect(),
        )
    }

    fn string_values(&self, _id: u32) -> Option<Vec<SourcedValue>> {
        None
    }

    fn binary_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let entry = self.entry(id)?;
        if !entry.is_binary() {
            return None;
        }
        Some(
            entry
                .values
                .iter()
                .enumerate()
                .filter_map(|(pos, (name, raw))| {
                    let bytes = drs_util::parse_binary_by_input_safe(&format!("{raw:#x}"))?;
                    Some(SourcedValue {
                        source: self.source,
                        pos,
                        name: dlss::replace_dlss_versions(name),
                        value: SourcedValueKind::Binary(bytes),
                    })
                })
                .collect(),
        )
    }
}

// --- Constant source --------------------------------------------------------

/// Generated table port of ConstantSettingMetaService.
pub struct ConstantMetaSource;

impl MetaSourceService for ConstantMetaSource {
    fn source(&self) -> Source {
        Source::Constants
    }

    fn ids(&self) -> Vec<u32> {
        driver_constants::CONSTANT_SETTINGS
            .iter()
            .map(|setting| setting.id)
            .collect()
    }

    fn value_type(&self, _id: u32) -> Option<SettingType> {
        None
    }

    fn name(&self, id: u32) -> Option<String> {
        driver_constants::CONSTANT_SETTINGS
            .iter()
            .find(|setting| setting.id == id)
            .map(|setting| setting.esetting_name.to_owned())
    }

    fn group(&self, _id: u32) -> Option<String> {
        None
    }

    fn alternates(&self, _id: u32) -> Option<String> {
        None
    }

    fn dword_default(&self, id: u32) -> Option<u32> {
        driver_constants::CONSTANT_SETTINGS
            .iter()
            .find(|setting| setting.id == id)?
            .default_value
    }

    fn dword_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let setting = driver_constants::CONSTANT_SETTINGS
            .iter()
            .find(|setting| setting.id == id)?;
        Some(
            setting
                .values
                .iter()
                .enumerate()
                .map(|(pos, value)| SourcedValue {
                    source: Source::Constants,
                    pos,
                    name: format!("{} {}", drs_util::dword_string(value.value), value.symbol),
                    value: SourcedValueKind::Dword(value.value),
                })
                .collect(),
        )
    }

    fn qword_values(&self, _id: u32) -> Option<Vec<SourcedValue>> {
        None
    }

    fn string_values(&self, _id: u32) -> Option<Vec<SourcedValue>> {
        None
    }

    fn binary_values(&self, _id: u32) -> Option<Vec<SourcedValue>> {
        None
    }
}

// --- Scan source ------------------------------------------------------------

/// Cached observation of one predefined value seen in any profile during the scan.
#[derive(Debug, Clone, PartialEq)]
pub enum ScannedValue {
    Dword(u32),
    Qword(u64),
    String(String),
    Binary(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct ScannedCachedValue {
    pub value: ScannedValue,
    /// Comma-joined profile names in which the value was observed.
    pub profile_names: String,
    pub profile_count: u32,
}

#[derive(Debug, Clone, Default)]
pub struct ScannedSettingCache {
    pub id: u32,
    pub setting_type: SettingType,
    pub profile_count: u32,
    pub values: Vec<ScannedCachedValue>,
}

/// Port of ScannedSettingMetaService over the scanner's cache.
pub struct ScannedMetaSource {
    cache: HashMap<u32, ScannedSettingCache>,
}

impl ScannedMetaSource {
    pub fn new(values: &[ScannedSettingCache]) -> Self {
        Self {
            cache: values.iter().cloned().map(|item| (item.id, item)).collect(),
        }
    }

    #[allow(dead_code)]
    pub fn cached(&self, id: u32) -> Option<&ScannedSettingCache> {
        self.cache.get(&id)
    }

    /// Number of distinct setting ids the scan saw in any profile.
    pub fn seen_count(&self) -> usize {
        self.cache.len()
    }

    pub fn was_seen(&self, id: u32) -> bool {
        self.cache.contains_key(&id)
    }
}

impl MetaSourceService for ScannedMetaSource {
    fn source(&self) -> Source {
        Source::Scanned
    }

    fn ids(&self) -> Vec<u32> {
        self.cache.keys().copied().collect()
    }

    fn value_type(&self, id: u32) -> Option<SettingType> {
        self.cache.get(&id).map(|cache| cache.setting_type)
    }

    fn name(&self, id: u32) -> Option<String> {
        let cache = self.cache.get(&id)?;
        Some(format!("0x{id:08X} ({} Profiles)", cache.profile_count))
    }

    fn dword_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let cache = self.cache.get(&id)?;
        if cache.setting_type != SettingType::Dword || cache.values.is_empty() {
            return None;
        }
        Some(
            cache
                .values
                .iter()
                .enumerate()
                .filter_map(|(pos, cached)| {
                    let ScannedValue::Dword(value) = cached.value else {
                        return None;
                    };
                    Some(SourcedValue {
                        source: Source::Scanned,
                        pos,
                        name: format!(
                            "{} ({})",
                            drs_util::dword_string(value),
                            cached.profile_names
                        ),
                        value: SourcedValueKind::Dword(value),
                    })
                })
                .collect(),
        )
    }

    fn qword_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let cache = self.cache.get(&id)?;
        if cache.setting_type != SettingType::Qword || cache.values.is_empty() {
            return None;
        }
        Some(
            cache
                .values
                .iter()
                .enumerate()
                .filter_map(|(pos, cached)| {
                    let ScannedValue::Qword(value) = cached.value else {
                        return None;
                    };
                    Some(SourcedValue {
                        source: Source::Scanned,
                        pos,
                        name: format!(
                            "{} ({})",
                            drs_util::qword_string(value),
                            cached.profile_names
                        ),
                        value: SourcedValueKind::Qword(value),
                    })
                })
                .collect(),
        )
    }

    fn string_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let cache = self.cache.get(&id)?;
        if cache.setting_type != SettingType::WideString || cache.values.is_empty() {
            return None;
        }
        Some(
            cache
                .values
                .iter()
                .enumerate()
                .filter_map(|(pos, cached)| {
                    let ScannedValue::String(value) = &cached.value else {
                        return None;
                    };
                    Some(SourcedValue {
                        source: Source::Scanned,
                        pos,
                        name: format!("'{}' ({})", value.trim(), cached.profile_names),
                        value: SourcedValueKind::String(value.clone()),
                    })
                })
                .collect(),
        )
    }

    fn binary_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let cache = self.cache.get(&id)?;
        if cache.setting_type != SettingType::Binary || cache.values.is_empty() {
            return None;
        }
        Some(
            cache
                .values
                .iter()
                .enumerate()
                .filter_map(|(pos, cached)| {
                    let ScannedValue::Binary(bytes) = &cached.value else {
                        return None;
                    };
                    Some(SourcedValue {
                        source: Source::Scanned,
                        pos,
                        name: format!(
                            "{} ({})",
                            drs_util::binary_string(bytes.as_slice()),
                            cached.profile_names
                        ),
                        value: SourcedValueKind::Binary(bytes.clone()),
                    })
                })
                .collect(),
        )
    }
}

// --- Driver source ----------------------------------------------------------

/// Snapshot of one driver-side lookup result. Filled in lazily by the worker via
/// `DescribeSettings` requests so no NVAPI calls happen on the UI thread.
#[derive(Debug, Clone)]
pub struct DriverMetaEntry {
    /// Resolved setting name (DRS_GetSettingNameFromId, hex fallback already applied).
    pub name: String,
    /// Raw `NVDRS_SETTING_TYPE` reported by DRS_EnumAvailableSettingValues.
    pub reported_type_raw: i32,
    /// True when predefined values exist (the only case where the raw type is trusted).
    pub reliable_type: bool,
    pub default_value: Option<DriverRawValue>,
    pub values: Vec<DriverRawValue>,
}

/// Enumerated available value exactly as returned by DRS_EnumAvailableSettingValues.
#[derive(Debug, Clone, PartialEq)]
pub enum DriverRawValue {
    Dword(u32),
    Qword(u64),
    AnsiString(String),
    WideString(String),
    Binary(Vec<u8>),
}

fn raw_type_to_setting(raw: i32) -> Option<SettingType> {
    match raw {
        0 => Some(SettingType::Dword),
        1 => Some(SettingType::Binary),
        2 => Some(SettingType::AnsiString),
        3 => Some(SettingType::WideString),
        4 => Some(SettingType::Qword),
        _ => None,
    }
}

/// Port of DriverSettingMetaService over lazily gathered snapshots.
pub struct DriverMetaSource {
    ids: BTreeSet<u32>,
    entries: HashMap<u32, DriverMetaEntry>,
}

impl DriverMetaSource {
    pub fn new(ids: Vec<u32>) -> Self {
        Self {
            ids: ids.into_iter().collect(),
            entries: HashMap::new(),
        }
    }

    pub fn is_exposed(&self, id: u32) -> bool {
        self.ids.contains(&id)
    }

    pub fn has_ids(&self) -> bool {
        !self.ids.is_empty()
    }

    pub fn install_entry(&mut self, id: u32, entry: DriverMetaEntry) {
        self.entries.insert(id, entry);
    }

    pub fn pending_ids<'a>(&self, wanted: impl IntoIterator<Item = &'a u32>) -> Vec<u32> {
        wanted
            .into_iter()
            .copied()
            .filter(|id| !self.entries.contains_key(id) && *id != 0)
            // Mirrors the upstream 571.96 overflow workaround: those ids are skipped forever.
            .filter(|id| (id & 0xFFFF_F000) != 0x10C7_D000)
            .collect()
    }

    fn reliable_type(&self, id: u32) -> Option<SettingType> {
        let entry = self.entries.get(&id)?;
        if !entry.reliable_type {
            return None;
        }
        raw_type_to_setting(entry.reported_type_raw)
    }
}

impl MetaSourceService for DriverMetaSource {
    fn source(&self) -> Source {
        Source::Driver
    }

    fn ids(&self) -> Vec<u32> {
        self.ids.iter().copied().collect()
    }

    fn value_type(&self, id: u32) -> Option<SettingType> {
        self.reliable_type(id)
    }

    fn name(&self, id: u32) -> Option<String> {
        let entry = self.entries.get(&id)?;
        Some(entry.name.clone())
    }

    fn group(&self, _id: u32) -> Option<String> {
        None
    }

    fn alternates(&self, _id: u32) -> Option<String> {
        None
    }

    fn dword_default(&self, id: u32) -> Option<u32> {
        let entry = self.entries.get(&id)?;
        (entry.reported_type_raw == 0)
            .then_some(())
            .and(entry.default_value.as_ref())
            .and_then(|value| match value {
                DriverRawValue::Dword(value) => Some(*value),
                _ => None,
            })
    }

    fn qword_default(&self, id: u32) -> Option<u64> {
        let entry = self.entries.get(&id)?;
        (entry.reported_type_raw == 4)
            .then_some(())
            .and(entry.default_value.as_ref())
            .and_then(|value| match value {
                DriverRawValue::Qword(value) => Some(*value),
                _ => None,
            })
    }

    fn string_default(&self, id: u32) -> Option<String> {
        let entry = self.entries.get(&id)?;
        (entry.reported_type_raw == 3)
            .then_some(())
            .and(entry.default_value.as_ref())
            .and_then(|value| match value {
                DriverRawValue::WideString(value) => Some(value.clone()),
                _ => None,
            })
    }

    fn binary_default(&self, id: u32) -> Option<Vec<u8>> {
        let entry = self.entries.get(&id)?;
        (entry.reported_type_raw == 1)
            .then_some(())
            .and(entry.default_value.as_ref())
            .and_then(|value| match value {
                DriverRawValue::Binary(bytes) => Some(bytes.clone()),
                _ => None,
            })
    }

    fn dword_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let entry = self.entries.get(&id)?;
        if entry.reported_type_raw != 0 || !entry.reliable_type || entry.values.is_empty() {
            return None;
        }
        Some(
            entry
                .values
                .iter()
                .enumerate()
                .filter_map(|(pos, value)| match value {
                    DriverRawValue::Dword(value) => Some(SourcedValue {
                        source: Source::Driver,
                        pos,
                        name: drs_util::dword_string(*value),
                        value: SourcedValueKind::Dword(*value),
                    }),
                    _ => None,
                })
                .collect(),
        )
    }

    fn qword_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let entry = self.entries.get(&id)?;
        if entry.reported_type_raw != 4 || !entry.reliable_type || entry.values.is_empty() {
            return None;
        }
        Some(
            entry
                .values
                .iter()
                .enumerate()
                .filter_map(|(pos, value)| match value {
                    DriverRawValue::Qword(value) => Some(SourcedValue {
                        source: Source::Driver,
                        pos,
                        name: drs_util::qword_string(*value),
                        value: SourcedValueKind::Qword(*value),
                    }),
                    _ => None,
                })
                .collect(),
        )
    }

    fn string_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let entry = self.entries.get(&id)?;
        if entry.reported_type_raw != 3 || !entry.reliable_type || entry.values.is_empty() {
            return None;
        }
        Some(
            entry
                .values
                .iter()
                .enumerate()
                .filter_map(|(pos, value)| match value {
                    DriverRawValue::WideString(value) => Some(SourcedValue {
                        source: Source::Driver,
                        pos,
                        name: value.clone(),
                        value: SourcedValueKind::String(value.clone()),
                    }),
                    _ => None,
                })
                .collect(),
        )
    }

    fn binary_values(&self, id: u32) -> Option<Vec<SourcedValue>> {
        let entry = self.entries.get(&id)?;
        if entry.reported_type_raw != 1 || !entry.reliable_type || entry.values.is_empty() {
            return None;
        }
        Some(
            entry
                .values
                .iter()
                .enumerate()
                .filter_map(|(pos, value)| match value {
                    DriverRawValue::Binary(bytes) => Some(SourcedValue {
                        source: Source::Driver,
                        pos,
                        name: drs_util::binary_string(bytes.as_slice()),
                        value: SourcedValueKind::Binary(bytes.clone()),
                    }),
                    _ => None,
                })
                .collect(),
        )
    }
}

// ---------------------------------------------------------------------------
// Service trait + aggregator
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Dword,
    Qword,
    String,
    Binary,
}

/// One metadata source, mirroring the C# ISettingMetaService surface.
pub trait MetaSourceService {
    fn source(&self) -> Source;
    fn ids(&self) -> Vec<u32>;

    /// Selects one of the four typed value lists through dynamic dispatch.
    fn values_of_kind(&self, id: u32, kind: ValueKind) -> Option<Vec<SourcedValue>> {
        match kind {
            ValueKind::Dword => self.dword_values(id),
            ValueKind::Qword => self.qword_values(id),
            ValueKind::String => self.string_values(id),
            ValueKind::Binary => self.binary_values(id),
        }
    }
    fn value_type(&self, _id: u32) -> Option<SettingType> {
        None
    }
    fn name(&self, _id: u32) -> Option<String> {
        None
    }
    fn group(&self, _id: u32) -> Option<String> {
        None
    }
    fn alternates(&self, _id: u32) -> Option<String> {
        None
    }
    fn dword_default(&self, _id: u32) -> Option<u32> {
        None
    }
    fn qword_default(&self, _id: u32) -> Option<u64> {
        None
    }
    fn string_default(&self, _id: u32) -> Option<String> {
        None
    }
    fn binary_default(&self, _id: u32) -> Option<Vec<u8>> {
        None
    }
    fn dword_values(&self, _id: u32) -> Option<Vec<SourcedValue>> {
        None
    }
    fn qword_values(&self, _id: u32) -> Option<Vec<SourcedValue>> {
        None
    }
    fn string_values(&self, _id: u32) -> Option<Vec<SourcedValue>> {
        None
    }
    fn binary_values(&self, _id: u32) -> Option<Vec<SourcedValue>> {
        None
    }
}

fn value_name_prio(source: Source) -> u32 {
    match source {
        Source::Custom => 1,
        Source::Constants => 2,
        Source::Scanned => 3,
        Source::Reference => 4,
        Source::Driver => 5,
    }
}

fn type_prio(source: Source) -> u32 {
    match source {
        Source::Driver => 1,
        Source::Scanned => 2,
        Source::Custom => 3,
        Source::Reference => 4,
        Source::Constants => 5,
    }
}

#[derive(Debug, Clone)]
pub struct ResolutionOptions {
    pub enabled_setting_sources: BTreeSet<Source>,
    pub enabled_value_sources: BTreeSet<Source>,
    pub merge_distinct_values: bool,
    pub add_predefined_app_list_to_common: bool,
    pub add_raw_value_to_common: bool,
    pub allow_meta_from_inactive_sources: bool,
    /// Driver version in "546.33" float form, used by the hidden-setting rules.
    pub driver_version: f32,
}

impl Default for ResolutionOptions {
    fn default() -> Self {
        Self {
            enabled_setting_sources: [Source::Custom].into_iter().collect(),
            enabled_value_sources: [
                Source::Custom,
                Source::Constants,
                Source::Reference,
                Source::Scanned,
            ]
            .into_iter()
            .collect(),
            merge_distinct_values: true,
            add_predefined_app_list_to_common: false,
            add_raw_value_to_common: false,
            allow_meta_from_inactive_sources: true,
            driver_version: 0.0,
        }
    }
}

/// All concrete sources; `Option` mirrors services that are not available yet
/// (no scanner results / no driver session).
pub struct MetaSources {
    pub custom: XmlMetaSource,
    pub driver: DriverMetaSource,
    pub constants: ConstantMetaSource,
    pub reference: Option<XmlMetaSource>,
    pub scanned: Option<ScannedMetaSource>,
}

impl MetaSources {
    fn collect_values(
        &self,
        options: &ResolutionOptions,
        kind: ValueKind,
        id: u32,
    ) -> Vec<SourcedValue> {
        let mut collected = Vec::new();
        // Descending ValueNamePrio collection order like upstream.
        let mut sources = Source::all();
        sources.sort_by_key(|source| std::cmp::Reverse(value_name_prio(*source)));
        for source in sources {
            if !options.enabled_value_sources.contains(&source) {
                continue;
            }
            let service: Option<&dyn MetaSourceService> = match source {
                Source::Custom => Some(&self.custom),
                Source::Driver => Some(&self.driver),
                Source::Constants => Some(&self.constants),
                Source::Reference => self
                    .reference
                    .as_ref()
                    .map(|reference| reference as &dyn MetaSourceService),
                Source::Scanned => self
                    .scanned
                    .as_ref()
                    .map(|scanned| scanned as &dyn MetaSourceService),
            };
            let Some(service) = service else { continue };
            if let Some(values) = service.values_of_kind(id, kind) {
                collected.extend(values);
            }
        }
        collected
    }
}

// ---------------------------------------------------------------------------
// Aggregator (DrsSettingsMetaService)
// ---------------------------------------------------------------------------

struct RawMeta {
    setting_type: SettingType,
    name: Option<String>,
    group_name: Option<String>,
    alternate_names: Option<String>,
    description: String,
    is_api_exposed: bool,
    is_setting_hidden: bool,
    default_value: Option<SourcedValueKind>,
    dword_values: Vec<SourcedValue>,
    qword_values: Vec<SourcedValue>,
    string_values: Vec<SourcedValue>,
    binary_values: Vec<SourcedValue>,
}

/// Cached, options-aware resolver. Mirrors DrsSettingsMetaService including both
/// cache layers and invalidation on option changes.
pub struct DrsMetaService {
    sources: MetaSources,
    options: ResolutionOptions,
    /// The resolver lives behind the UI thread; RefCell keeps the resolve() path
    /// immutable for the caller while caches are filled lazily.
    raw_cache: std::cell::RefCell<HashMap<u32, std::rc::Rc<RawMeta>>>,
    post_cache: std::cell::RefCell<HashMap<u32, std::rc::Rc<SettingMeta>>>,
    /// Bumped on every cache reset so views can cheaply detect stale derived
    /// state (visible-id lists, per-row display text) without rehashing sources.
    generation: u64,
}

impl DrsMetaService {
    pub fn new(sources: MetaSources, options: ResolutionOptions) -> Self {
        Self {
            sources,
            options,
            raw_cache: std::cell::RefCell::new(HashMap::new()),
            post_cache: std::cell::RefCell::new(HashMap::new()),
            generation: 0,
        }
    }

    /// Monotonic counter, incremented whenever resolved metadata may have changed.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Non-mutating metadata access, safe from sort comparators. Mirrors the
    /// cached PostProcessMeta output without writing cache entries.
    pub fn snapshot(&self, id: u32) -> std::rc::Rc<SettingMeta> {
        if let Some(cached) = self.post_cache.borrow().get(&id) {
            return cached.clone();
        }
        self.resolve(id)
    }

    pub fn sources(&self) -> &MetaSources {
        &self.sources
    }

    /// Whether the live driver query exposes `id` as a supported setting id.
    pub fn driver_exposes(&self, id: u32) -> bool {
        self.sources.driver.is_exposed(id)
    }

    /// Whether the driver's exposed-id list has been received at all. Before the
    /// backend reports it (or for mocks/backends without the list) no filtering
    /// must happen.
    pub fn has_driver_exposure_info(&self) -> bool {
        self.sources.driver.has_ids()
    }

    pub fn sources_mut(&mut self) -> &mut MetaSources {
        &mut self.sources
    }

    #[allow(dead_code)]
    pub fn options(&self) -> &ResolutionOptions {
        &self.options
    }

    /// SetSourceFilters + ResetMetaCache in one step.
    pub fn set_options(&mut self, options: ResolutionOptions) {
        self.options = options;
        self.invalidate();
    }

    /// ResetMetaCache: value lists are cached per setting so they must be rebuilt
    /// whenever new scan results or driver snapshots arrive.
    pub fn invalidate(&mut self) {
        self.raw_cache.borrow_mut().clear();
        self.post_cache.borrow_mut().clear();
        self.generation = self.generation.wrapping_add(1);
    }

    #[allow(dead_code)]
    pub fn has_reference_source(&self) -> bool {
        self.sources.reference.is_some()
    }

    fn for_each_ordered<'a>(&'a self, callback: &mut impl FnMut(&'a dyn MetaSourceService)) {
        let sources = &self.sources;
        callback(&sources.custom as &dyn MetaSourceService);
        callback(&sources.driver);
        callback(&sources.constants);
        if let Some(reference) = &sources.reference {
            callback(reference);
        }
        if let Some(scanned) = &sources.scanned {
            callback(scanned);
        }
    }

    /// Union of all enabled source ids, ordered by Source.
    pub fn get_setting_ids(&self) -> Vec<u32> {
        let mut ids = BTreeSet::new();
        self.for_each_ordered(&mut |service| {
            if self
                .options
                .enabled_setting_sources
                .contains(&service.source())
            {
                ids.extend(service.ids());
            }
        });
        ids.into_iter().collect()
    }

    fn get_setting_type(&self, id: u32) -> SettingType {
        // TypePrio ascending; static sources must never override the live driver.
        let mut best: Option<(u32, SettingType)> = None;
        self.for_each_ordered(&mut |service| {
            if best
                .as_ref()
                .is_some_and(|(prio, _)| type_prio(service.source()) >= *prio)
            {
                return;
            }
            if let Some(value_type) = service.value_type(id) {
                best = Some((type_prio(service.source()), value_type));
            }
        });
        best.map(|(_, value_type)| value_type)
            .unwrap_or(SettingType::Dword)
    }

    fn get_group_name(&self, id: u32) -> Option<String> {
        let mut result = None;
        self.for_each_ordered(&mut |service| {
            if result.is_none()
                && let Some(group) = service.group(id)
            {
                result = Some(group);
            }
        });
        result
    }

    fn get_alternate_names(&self, id: u32) -> Option<String> {
        let mut result = None;
        self.for_each_ordered(&mut |service| {
            if result.is_none()
                && let Some(names) = service.alternates(id)
            {
                result = Some(names);
            }
        });
        result
    }

    fn get_is_api_exposed(&self, id: u32) -> bool {
        self.sources.driver.is_exposed(id)
    }

    fn get_is_setting_hidden(&self, id: u32) -> bool {
        let version = self.options.driver_version;
        self.sources.custom.is_setting_hidden(id, version)
            || self
                .sources
                .reference
                .as_ref()
                .map(|reference| reference.is_setting_hidden(id, version))
                .unwrap_or(false)
    }

    fn get_description(&self, id: u32) -> String {
        let custom_allowed = self.options.allow_meta_from_inactive_sources
            || self
                .options
                .enabled_setting_sources
                .contains(&Source::Custom);
        let reference_allowed = self.options.allow_meta_from_inactive_sources
            || self
                .options
                .enabled_setting_sources
                .contains(&Source::Reference);

        let custom_description = if custom_allowed {
            self.sources.custom.description_of(id).unwrap_or("")
        } else {
            ""
        };
        let reference_description = if reference_allowed {
            self.sources
                .reference
                .as_ref()
                .and_then(|reference| reference.description_of(id))
                .unwrap_or("")
        } else {
            ""
        };

        (!custom_description.is_empty())
            .then(|| custom_description.to_owned())
            .or_else(|| {
                (!reference_description.is_empty()).then(|| reference_description.to_owned())
            })
            .unwrap_or_default()
    }

    fn get_fallback_group_name(&self, id: u32, name: Option<&str>) -> &'static str {
        if (id & 0x7000_0000) == 0x7000_0000 {
            return "09 - Stereo";
        }
        if (id & 0x2000_0000) == 0x2000_0000 {
            return "10 - OpenGL";
        }
        let Some(name) = name else {
            return "11 - Unknown Driver Settings";
        };
        let normalized = name.to_ascii_uppercase();
        if normalized.contains("STEREO") {
            "09 - Stereo"
        } else if normalized.contains("OGL") || normalized.contains("OPENGL") {
            "10 - OpenGL"
        } else {
            "11 - Unknown Driver Settings"
        }
    }

    fn aggregate(
        &self,
        collected: Vec<SourcedValue>,
        raw_formatter: impl Fn(&SourcedValue) -> Option<String>,
    ) -> Vec<SourcedValue> {
        let options = &self.options;
        let merged: Vec<SourcedValue> =
            if options.merge_distinct_values && options.add_predefined_app_list_to_common {
                merge_with_app_lists(collected)
            } else if options.merge_distinct_values {
                // Merge non-scanned by value; scanned entries stay distinct rows.
                let mut seen: Vec<(String, SourcedValue)> = Vec::new();
                let mut scanned_only = Vec::new();
                for value in collected {
                    if value.source == Source::Scanned {
                        scanned_only.push(value);
                        continue;
                    }
                    let key = value.value.key();
                    match seen
                        .iter_mut()
                        .find(|(existing_key, _)| *existing_key == key)
                    {
                        Some((_, existing)) => {
                            if value_name_prio(value.source) < value_name_prio(existing.source) {
                                *existing = value;
                            }
                        }
                        None => seen.push((key, value)),
                    }
                }
                seen.into_iter()
                    .map(|(_, value)| value)
                    .chain(scanned_only)
                    .collect()
            } else {
                // Keep every entry, drop only exact (value, name) duplicates keeping the first by source order.
                let mut seen: Vec<(String, SourcedValue)> = Vec::new();
                for value in collected {
                    let key = format!("{}|{}", value.value.key(), value.name);
                    if !seen.iter().any(|(existing_key, _)| *existing_key == key) {
                        seen.push((key, value));
                    }
                }
                seen.into_iter().map(|(_, value)| value).collect()
            };

        let mut ordered = if options.merge_distinct_values {
            join_unnamed_with_profiles(merged)
        } else {
            merged
        };
        ordered.sort_by(|a, b| {
            a.source
                .cmp(&b.source)
                .then(a.pos.cmp(&b.pos))
                .then(a.name.cmp(&b.name))
        });

        if options.add_raw_value_to_common {
            for value in ordered.iter_mut() {
                if value.source != Source::Custom {
                    continue;
                }
                let Some(raw) = raw_formatter(value) else {
                    continue;
                };
                if raw.is_empty() || value.name.starts_with(&raw) {
                    continue;
                }
                value.name = format!("{raw} {}", value.name);
            }
        }
        ordered
    }

    fn values_by_kind(
        &self,
        id: u32,
        kind: ValueKind,
        raw_formatter: fn(&SourcedValue) -> Option<String>,
    ) -> Vec<SourcedValue> {
        let collected = self.sources.collect_values(&self.options, kind, id);
        let filtered: Vec<SourcedValue> = match kind {
            // DWORD keeps PREFERRED_PSTATE_PREFER_MIN/_MAX exceptions like upstream.
            ValueKind::Dword => collected
                .into_iter()
                .filter(|value| {
                    !(value.name.ends_with("_NUM")
                        || value.name.ends_with("_MASK")
                        || (value.name.ends_with("_MIN")
                            && value.name != "PREFERRED_PSTATE_PREFER_MIN")
                        || (value.name.ends_with("_MAX")
                            && value.name != "PREFERRED_PSTATE_PREFER_MAX"))
                })
                .collect(),
            ValueKind::Qword => collected
                .into_iter()
                .filter(|value| {
                    !(value.name.ends_with("_NUM")
                        || value.name.ends_with("_MASK")
                        || value.name.ends_with("_MIN")
                        || value.name.ends_with("_MAX"))
                })
                .collect(),
            ValueKind::String | ValueKind::Binary => collected,
        };
        self.aggregate(filtered, raw_formatter)
    }

    fn create_raw_meta(&self, id: u32) -> RawMeta {
        let setting_type = self.get_setting_type(id);

        let name = self.get_name_of_sources(id);
        let group_name = self.get_group_name(id);

        let collect = |kind: ValueKind, formatter: fn(&SourcedValue) -> Option<String>| {
            self.values_by_kind(id, kind, formatter)
        };

        let (default_value, values) = match setting_type {
            SettingType::Dword => (
                self.default_for(id, |service, id| service.dword_default(id))
                    .map(SourcedValueKind::Dword),
                collect(ValueKind::Dword, |value| match value.value {
                    SourcedValueKind::Dword(value) => Some(drs_util::dword_string(value)),
                    _ => None,
                }),
            ),
            SettingType::Qword => (
                self.default_for(id, |service, id| service.qword_default(id))
                    .map(SourcedValueKind::Qword),
                collect(ValueKind::Qword, |value| match value.value {
                    SourcedValueKind::Qword(value) => Some(drs_util::qword_string(value)),
                    _ => None,
                }),
            ),
            SettingType::WideString | SettingType::AnsiString => (
                self.default_for(id, |service, id| service.string_default(id))
                    .map(SourcedValueKind::String),
                collect(ValueKind::String, |value| match &value.value {
                    SourcedValueKind::String(value) => Some(value.clone()),
                    _ => None,
                }),
            ),
            SettingType::Binary => (
                self.default_for(id, |service, id| service.binary_default(id))
                    .map(SourcedValueKind::Binary),
                collect(ValueKind::Binary, |value| match &value.value {
                    SourcedValueKind::Binary(bytes) => {
                        Some(drs_util::binary_string(bytes.as_slice()))
                    }
                    _ => None,
                }),
            ),
        };

        // Group fallback runs after the name is known (matches upstream CreateSettingMeta).
        let group_name = group_name
            .or_else(|| Some(self.get_fallback_group_name(id, name.as_deref()).to_owned()));

        RawMeta {
            setting_type,
            name,
            group_name,
            alternate_names: self.get_alternate_names(id),
            description: self.get_description(id),
            is_api_exposed: self.get_is_api_exposed(id),
            is_setting_hidden: self.get_is_setting_hidden(id),
            default_value,
            dword_values: if matches!(setting_type, SettingType::Dword) {
                values.clone()
            } else {
                Vec::new()
            },
            qword_values: if matches!(setting_type, SettingType::Qword) {
                values.clone()
            } else {
                Vec::new()
            },
            string_values: if matches!(
                setting_type,
                SettingType::WideString | SettingType::AnsiString
            ) {
                values.clone()
            } else {
                Vec::new()
            },
            binary_values: if matches!(setting_type, SettingType::Binary) {
                values
            } else {
                Vec::new()
            },
        }
    }

    fn get_name_of_sources(&self, id: u32) -> Option<String> {
        let mut result: Option<String> = None;
        let mut hex_candidate: Option<String> = None;
        self.for_each_ordered(&mut |service| {
            if result.is_some() {
                return;
            }
            if !self.options.allow_meta_from_inactive_sources
                && !self
                    .options
                    .enabled_setting_sources
                    .contains(&service.source())
            {
                return;
            }
            if let Some(name) = service.name(id).filter(|name| !name.is_empty()) {
                if name.starts_with("0x") {
                    hex_candidate.get_or_insert(name);
                } else {
                    result = Some(name);
                }
            }
        });
        result.or(hex_candidate)
    }

    fn default_for<T>(
        &self,
        id: u32,
        getter: fn(&dyn MetaSourceService, u32) -> Option<T>,
    ) -> Option<T> {
        let mut result = None;
        self.for_each_ordered(&mut |service| {
            if result.is_none()
                && let Some(value) = getter(service, id)
            {
                result = Some(value);
            }
        });
        result
    }

    /// GetSettingMeta followed by PostProcessMeta; returns the cached meta.
    pub fn resolve(&self, id: u32) -> std::rc::Rc<SettingMeta> {
        if let Some(cached) = self.post_cache.borrow().get(&id) {
            return cached.clone();
        }
        let cached_raw = self.raw_cache.borrow().get(&id).cloned();
        let raw = match cached_raw {
            Some(raw) => raw,
            None => {
                let raw = std::rc::Rc::new(self.create_raw_meta(id));
                self.raw_cache.borrow_mut().insert(id, raw.clone());
                raw
            }
        };

        let name = match &raw.name {
            Some(name) if !name.is_empty() => name.clone(),
            _ => format!("0x{id:08X}"),
        };

        let meta = SettingMeta {
            id,
            setting_type: raw.setting_type,
            name: Some(name),
            group_name: raw.group_name.clone(),
            alternate_names: raw.alternate_names.clone(),
            description: raw.description.clone(),
            is_api_exposed: raw.is_api_exposed,
            is_setting_hidden: raw.is_setting_hidden,
            default_value: raw.default_value.clone(),
            dword_values: raw.dword_values.clone(),
            qword_values: raw.qword_values.clone(),
            string_values: raw.string_values.clone(),
            binary_values: raw.binary_values.clone(),
        };
        let meta = std::rc::Rc::new(meta);
        self.post_cache.borrow_mut().insert(id, meta.clone());
        meta
    }
}

/// MergeDistinctValues + AddPredefinedAppListToCommon path of AggregateValues.
fn merge_with_app_lists(collected: Vec<SourcedValue>) -> Vec<SourcedValue> {
    // Groups form in collection order like LINQ GroupBy.
    let mut groups: Vec<Vec<&SourcedValue>> = Vec::new();
    for value in &collected {
        match groups
            .iter_mut()
            .find(|group| group[0].value.key() == value.value.key())
        {
            Some(group) => group.push(value),
            None => groups.push(vec![value]),
        }
    }

    let mut output: Vec<SourcedValue> = Vec::new();
    for group in groups {
        let non_scanned: Vec<&&SourcedValue> = group
            .iter()
            .filter(|value| value.source != Source::Scanned)
            .collect();
        let scanned = group
            .iter()
            .find(|value| value.source == Source::Scanned)
            .copied();

        if non_scanned.is_empty() {
            // Value only observed during the scan -> keep the scan entry as-is.
            let winner = group
                .iter()
                .min_by_key(|value| value_name_prio(value.source))
                .expect("group cannot be empty");
            output.push((*winner).clone());
            continue;
        }

        let winner_ref = **non_scanned
            .iter()
            .min_by_key(|value| value_name_prio(value.source))
            .expect("non-empty");
        let mut winner = winner_ref.clone();

        if let Some(scanned) = scanned
            && let Some(app_list) = extract_app_list(&scanned.name)
            && winner.source == Source::Custom
        {
            winner.name = if winner.name.is_empty() {
                app_list
            } else {
                format!("{} - {}", winner.name, app_list)
            };
            output.push(winner);
            continue;
        }

        output.push(winner);
        if let Some(scanned) = scanned {
            output.push(scanned.clone());
        }
    }
    output
}

/// A value without a name of its own is only a number. If the profile scan has found it, too,
/// the list would show the number twice, once with the profiles; one entry says it all.
fn join_unnamed_with_profiles(mut values: Vec<SourcedValue>) -> Vec<SourcedValue> {
    let mut scanned: HashMap<String, String> = values
        .iter()
        .filter(|value| value.source == Source::Scanned)
        .map(|value| (value.value.key(), value.name.clone()))
        .collect();
    let mut joined = std::collections::HashSet::new();
    for value in &mut values {
        if value.source == Source::Scanned {
            continue;
        }
        let key = value.value.key();
        // Texts are always shown without the profiles.
        let is_text = matches!(value.value, SourcedValueKind::String(_));
        let unnamed = scanned.get(&key).is_some_and(|name| {
            name.strip_prefix(&value.name)
                .is_some_and(|rest| rest.starts_with(" ("))
        });
        if unnamed && let Some(name) = scanned.remove(&key) {
            value.name = name;
            joined.insert(key);
        } else if is_text && scanned.contains_key(&key) {
            joined.insert(key);
        }
    }
    values.retain(|value| value.source != Source::Scanned || !joined.contains(&value.value.key()));
    values
}

/// Pulls the trailing "(ProfileA, ProfileB)" out of a scanned value label.
fn extract_app_list(name: &str) -> Option<String> {
    let open = name.find('(')?;
    let close = name.rfind(')')?;
    (close > open).then(|| name[open..=close].to_owned())
}

// ---------------------------------------------------------------------------
// CSN XML loading (CustomSettingNames.xml / Reference.xml)
// ---------------------------------------------------------------------------

/// Loads a CustomSettingNames-style document from raw bytes (UTF-8 or UTF-16 BOM).
pub fn parse_csn_bytes(raw: &[u8]) -> Result<Vec<(u32, XmlEntry)>, String> {
    use serde::Deserialize;

    #[derive(Deserialize, Default)]
    #[serde(rename = "CustomSettingNames")]
    struct Root {
        #[serde(rename = "Settings", default)]
        settings: Settings,
    }
    #[derive(Deserialize, Default)]
    struct Settings {
        #[serde(rename = "CustomSetting", default)]
        items: Vec<XmlItem>,
    }
    #[derive(Deserialize, Default)]
    struct XmlItem {
        #[serde(rename = "UserfriendlyName", default)]
        user_friendly_name: String,
        #[serde(rename = "HexSettingID", default)]
        hex_setting_id: String,
        #[serde(rename = "Description", default)]
        description: String,
        #[serde(rename = "GroupName", default)]
        group_name: String,
        #[serde(rename = "AlternateNames", default)]
        alternate_names: String,
        #[serde(rename = "OverrideDefault", default)]
        override_default: String,
        #[serde(rename = "MinRequiredDriverVersion", default)]
        min_driver: f32,
        #[serde(rename = "MaxRequiredDriverVersion", default)]
        max_driver: f32,
        #[serde(rename = "Hidden", default)]
        hidden: bool,
        #[serde(rename = "HasConstraints", default)]
        #[allow(dead_code)]
        has_constraints: bool,
        #[serde(rename = "FallbackType", default)]
        fallback_type: String,
        #[serde(rename = "DataType", default)]
        legacy_data_type: String,
        #[serde(rename = "SettingValues", default)]
        setting_values: XmlValues,
    }
    #[derive(Deserialize, Default)]
    struct XmlValues {
        #[serde(rename = "CustomSettingValue", default)]
        values: Vec<XmlValue>,
    }
    #[derive(Deserialize, Default)]
    struct XmlValue {
        #[serde(rename = "UserfriendlyName", default)]
        user_friendly_name: String,
        #[serde(rename = "HexValue", default)]
        hex_value: String,
    }

    fn parse_hex_u64(text: &str) -> Option<u64> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        let hex = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
            .unwrap_or(trimmed);
        u64::from_str_radix(hex, 16).ok()
    }

    let text = decode_xml_text(raw)?;
    let parsed: Root =
        quick_xml::de::from_str(&text).map_err(|error| format!("CSN parse error: {error}"))?;

    Ok(parsed
        .settings
        .items
        .into_iter()
        .filter_map(|item| {
            let id = parse_hex_u64(&item.hex_setting_id)? as u32;
            // The legacy <DataType> alias only applies when FallbackType is absent.
            let type_source = if item.fallback_type.is_empty() {
                &item.legacy_data_type
            } else {
                &item.fallback_type
            };
            Some((
                id,
                XmlEntry {
                    name: item.user_friendly_name,
                    // Catalog text escapes newlines as literal "\r\n" sequences;
                    // a bare literal "\n" can be real prose (e.g. "\named\"
                    // vertex attributes) and must stay untouched.
                    description: item.description.replace("\\r\\n", "\n"),
                    group: item.group_name,
                    alternate_names: item.alternate_names,
                    fallback_type: map_fallback_type(type_source),
                    hidden: item.hidden,
                    has_constraints: item.has_constraints,
                    min_driver: item.min_driver,
                    max_driver: item.max_driver,
                    override_default: parse_hex_u64(&item.override_default),
                    values: item
                        .setting_values
                        .values
                        .into_iter()
                        .filter_map(|value| {
                            let raw = parse_hex_u64(&value.hex_value)?;
                            Some((value.user_friendly_name, raw))
                        })
                        .collect(),
                    binary_fallback: type_source.trim().eq_ignore_ascii_case("BINARY"),
                },
            ))
        })
        .collect())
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

pub(crate) fn decode_xml_text(raw: &[u8]) -> Result<String, String> {
    if raw.starts_with(&[0xFF, 0xFE]) || raw.starts_with(&[0xFE, 0xFF]) {
        let little = raw.starts_with(&[0xFF, 0xFE]);
        let words = raw[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                if little {
                    u16::from_le_bytes([pair[0], pair[1]])
                } else {
                    u16::from_be_bytes([pair[0], pair[1]])
                }
            })
            .collect::<Vec<_>>();
        return String::from_utf16(&words).map_err(|e| e.to_string());
    }
    let text = String::from_utf8(raw.to_vec()).map_err(|e| e.to_string())?;
    Ok(strip_utf8_bom(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SettingType;

    fn custom_entry(name: &str, id: u32, values: &[(&str, u32)]) -> (u32, XmlEntry) {
        (
            id,
            XmlEntry {
                name: name.to_owned(),
                group: format!("{name} Group"),
                values: values
                    .iter()
                    .map(|(text, value)| (text.to_string(), *value as u64))
                    .collect(),
                ..Default::default()
            },
        )
    }

    fn service_for_test() -> DrsMetaService {
        let entries = HashMap::from([
            custom_entry("Antialiasing - Mode", 1, &[("Off", 0), ("On", 1)]),
            custom_entry("Scan Value Demo", 3, &[("Common entry", 7)]),
        ]);
        let custom = XmlMetaSource::from_entries(Source::Custom, entries.into_iter().collect());

        // Driver knows id 2 with two candidate values and one unknown-scanned id 3 value.
        let mut driver = DriverMetaSource::new(vec![2]);
        driver.install_entry(
            2,
            DriverMetaEntry {
                name: "Antialiasing - Mode".to_owned(),
                reported_type_raw: 0,
                reliable_type: true,
                default_value: Some(DriverRawValue::Dword(0)),
                values: vec![DriverRawValue::Dword(0), DriverRawValue::Dword(1)],
            },
        );

        let scanned = ScannedMetaSource::new(&[ScannedSettingCache {
            id: 3,
            setting_type: SettingType::Dword,
            profile_count: 5,
            values: vec![ScannedCachedValue {
                value: ScannedValue::Dword(7),
                profile_names: "GameA, GameB".to_owned(),
                profile_count: 2,
            }],
        }]);

        let sources = MetaSources {
            custom,
            driver,
            constants: ConstantMetaSource,
            reference: None,
            scanned: Some(scanned),
        };
        DrsMetaService::new(sources, ResolutionOptions::default())
    }

    #[test]
    fn prefers_custom_names_and_merges_values_by_priority() {
        let service = service_for_test();
        let meta = service.resolve(1);
        assert_eq!(meta.name.as_deref(), Some("Antialiasing - Mode"));
        assert_eq!(
            meta.group_name.as_deref(),
            Some("Antialiasing - Mode Group")
        );
        assert_eq!(meta.setting_type, SettingType::Dword);
        // Custom wins the merged labels (highest priority), so both raw
        // candidates collapse into the friendly CSN labels like upstream.
        assert_eq!(meta.dword_values.len(), 2);
        assert!(
            meta.dword_values
                .iter()
                .all(|value| value.source == Source::Custom)
        );
        assert!(meta.dword_values.iter().any(|value| value.name == "Off"));
        assert!(meta.dword_values.iter().any(|value| value.name == "On"));
    }

    /// Regression: numbers without a name were listed twice, with and without the profiles.
    #[test]
    fn a_number_is_listed_once_with_its_profiles() {
        let value = |source, pos, name: &str, value| SourcedValue {
            source,
            pos,
            name: name.into(),
            value: SourcedValueKind::Dword(value),
        };
        let list = || {
            vec![
                value(Source::Driver, 0, "0x00000001", 1),
                value(Source::Driver, 1, "0x00000002", 2),
                value(Source::Custom, 0, "Enabled", 3),
                value(Source::Scanned, 0, "0x00000002 (GameA, GameB)", 2),
                value(Source::Scanned, 1, "0x00000003 (GameC)", 3),
                value(Source::Scanned, 2, "0x00000004 (GameD)", 4),
            ]
        };
        let names = |service: &DrsMetaService| {
            let values = service.aggregate(list(), |_| None);
            let mut names: Vec<_> = values.into_iter().map(|value| value.name).collect();
            names.sort();
            names
        };
        let mut service = service_for_test();
        assert_eq!(
            names(&service),
            [
                "0x00000001",
                "0x00000002 (GameA, GameB)",
                "0x00000003 (GameC)",
                "0x00000004 (GameD)",
                "Enabled",
            ]
        );
        // Without merging, the user wants to see all.
        let options = ResolutionOptions {
            merge_distinct_values: false,
            ..service.options().clone()
        };
        service.set_options(options);
        assert_eq!(names(&service).len(), 6);
    }

    #[test]
    fn scan_only_value_falls_back_to_scan_entry_with_app_list() {
        let mut service = service_for_test();
        // Enable app-list merging so the scan entry participates fully.
        let options = ResolutionOptions {
            add_predefined_app_list_to_common: true,
            ..service.options().clone()
        };
        service.set_options(options);

        let meta = service.resolve(3);
        assert_eq!(
            meta.dword_values
                .iter()
                .find(|value| matches!(value.value, SourcedValueKind::Dword(7)))
                .unwrap()
                .name,
            "Common entry - (GameA, GameB)"
        );
    }

    #[test]
    fn constant_suffix_filters_apply_qword_style_rules() {
        let mut service = service_for_test();
        let options = ResolutionOptions {
            enabled_setting_sources: [Source::Constants].into_iter().collect(),
            enabled_value_sources: Source::all().into_iter().collect(),
            ..Default::default()
        };
        service.set_options(options);
        // AA_MODE_METHOD carries MASK/METHOD_MAX/COUNT style members.
        let meta = service.resolve(0x10D7_73D2);
        for value in &meta.dword_values {
            assert!(
                !value.name.ends_with("_MASK"),
                "{} leaked through",
                value.name
            );
        }
        assert!(!meta.dword_values.is_empty());
    }

    #[test]
    fn fallback_group_names_follow_id_ranges_and_text() {
        let service = service_for_test();
        let open_gl = service.resolve(0x2089_BF6C); // OGL_AA_LINE_GAMMA
        assert_eq!(open_gl.group_name.as_deref(), Some("10 - OpenGL"));
        let stereo = service.resolve(0x7089_BF6C); // 0x70 range
        assert_eq!(stereo.group_name.as_deref(), Some("09 - Stereo"));
        let unknown = service.resolve(0x1234_5678);
        assert_eq!(
            unknown.group_name.as_deref(),
            Some("11 - Unknown Driver Settings")
        );
    }

    /// The driver-range rules only run when a driver version is supplied. The
    /// app used to hardcode 0.0, which silently disabled all of this.
    #[test]
    fn hidden_setting_rules_need_the_running_driver_version() {
        let entries = HashMap::from([
            (
                0x1000_0001u32,
                XmlEntry {
                    min_driver: 600.0,
                    ..Default::default()
                },
            ),
            (
                0x1000_0002u32,
                XmlEntry {
                    max_driver: 400.0,
                    ..Default::default()
                },
            ),
        ]);
        let source = XmlMetaSource::from_entries(Source::Custom, entries);

        // Unknown driver version: nothing may be hidden by a range rule.
        assert!(!source.is_setting_hidden(0x1000_0001, 0.0));
        assert!(!source.is_setting_hidden(0x1000_0002, 0.0));
        assert!(!source.is_setting_hidden(0x7000_0001, 0.0));

        // 566.33, the shape SYS_GetDriverAndBranchVersion reports after scaling.
        // Needs a newer driver than the running one -> hidden.
        assert!(
            source.is_setting_hidden(0x1000_0001, 566.33),
            "min-version rule must apply"
        );
        // Removed before the running driver -> hidden.
        assert!(
            source.is_setting_hidden(0x1000_0002, 566.33),
            "max-version rule must apply"
        );
        assert!(
            source.is_setting_hidden(0x7000_0001, 566.33),
            "3D Vision ids go after 425.31"
        );
        // Once the driver is new enough the same setting becomes visible again.
        assert!(!source.is_setting_hidden(0x1000_0001, 610.0));
        assert!(
            !source.is_setting_hidden(0x7000_0001, 400.0),
            "still available on 400.x"
        );
    }

    #[test]
    fn parses_csn_documents_including_legacy_datatype_alias() {
        let xml = br#"<CustomSettingNames>
          <Settings>
            <CustomSetting>
              <UserfriendlyName>rBAR - Enable</UserfriendlyName>
              <HexSettingID>0x10F1DC81</HexSettingID>
              <GroupName>01</GroupName>
              <FallbackType>QWORD</FallbackType>
              <OverrideDefault>0x1</OverrideDefault>
            </CustomSetting>
            <CustomSetting>
              <UserfriendlyName>Legacy</UserfriendlyName>
              <HexSettingID>0x11</HexSettingID>
              <DataType>Binary</DataType>
              <SettingValues>
                <CustomSettingValue><UserfriendlyName>8 bytes</UserfriendlyName><HexValue>0xFFFFFFFFFFFFFFFF</HexValue></CustomSettingValue>
              </SettingValues>
            </CustomSetting>
          </Settings>
        </CustomSettingNames>"#;
        let entries = parse_csn_bytes(xml).expect("parse");
        assert_eq!(entries.len(), 2);
        let (_, rebar) = entries.iter().find(|(id, _)| *id == 0x10F1_DC81).unwrap();
        assert_eq!(rebar.fallback_type, Some(SettingType::Qword));
        assert_eq!(rebar.override_default, Some(1));
        let (_, legacy) = entries.iter().find(|(id, _)| *id == 0x11).unwrap();
        assert!(legacy.binary_fallback);
        assert_eq!(legacy.values.len(), 1);
    }

    #[test]
    fn parses_utf8_bom_csn_documents() {
        let mut raw = vec![0xEF, 0xBB, 0xBF];
        raw.extend_from_slice(
            br#"<CustomSettingNames><Settings><CustomSetting><UserfriendlyName>Bommed</UserfriendlyName><HexSettingID>0x11</HexSettingID></CustomSetting></Settings></CustomSettingNames>"#,
        );
        let entries = parse_csn_bytes(&raw).expect("UTF-8 BOM must be tolerated");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, 0x11);
        assert_eq!(entries[0].1.name, "Bommed");
    }

    #[test]
    fn keeps_literal_backslash_n_in_descriptions() {
        // Shipped Reference.xml prose contains sequences like "\named\"; only
        // the explicit "\r\n" escape must become a line break.
        let xml = br#"<CustomSettingNames><Settings><CustomSetting>
            <UserfriendlyName>Vertex</UserfriendlyName>
            <HexSettingID>0x12</HexSettingID>
            <Description>classic \named\ vertex attributes\r\nsecond line</Description>
        </CustomSetting></Settings></CustomSettingNames>"#;
        let entries = parse_csn_bytes(xml).expect("parse");
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].1.description,
            "classic \\named\\ vertex attributes\nsecond line"
        );
    }
}
