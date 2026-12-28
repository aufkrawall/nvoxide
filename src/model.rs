use std::collections::{BTreeMap, HashMap};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum SettingType {
    #[default]
    Dword,
    Binary,
    AnsiString,
    WideString,
    Qword,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettingValue {
    Dword(u32),
    Binary(Vec<u8>),
    AnsiString(String),
    WideString(String),
    Qword(u64),
}

impl SettingValue {
    pub fn setting_type(&self) -> SettingType {
        match self {
            Self::Dword(_) => SettingType::Dword,
            Self::Binary(_) => SettingType::Binary,
            Self::AnsiString(_) => SettingType::AnsiString,
            Self::WideString(_) => SettingType::WideString,
            Self::Qword(_) => SettingType::Qword,
        }
    }

    pub fn compact(&self) -> String {
        match self {
            Self::Dword(v) => format!("0x{v:08X}"),
            Self::Qword(v) => format!("0x{v:016X}"),
            Self::Binary(v) => {
                if v.len() <= 12 {
                    v.iter()
                        .map(|b| format!("{b:02X}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                } else {
                    format!("{} bytes", v.len())
                }
            }
            Self::AnsiString(v) | Self::WideString(v) => v.clone(),
        }
    }

    pub fn export_string(&self) -> String {
        match self {
            Self::Dword(v) => v.to_string(),
            Self::Qword(v) => v.to_string(),
            Self::Binary(v) => BASE64.encode(v),
            Self::AnsiString(v) | Self::WideString(v) => v.clone(),
        }
    }

    pub fn parse_for_type(setting_type: SettingType, input: &str) -> Result<Self, String> {
        let trimmed = input.trim();
        match setting_type {
            SettingType::Dword => parse_u32(trimmed).map(Self::Dword),
            SettingType::Qword => parse_u64(trimmed).map(Self::Qword),
            SettingType::Binary => {
                let compact: String = trimmed
                    .chars()
                    .filter(|c| !c.is_ascii_whitespace() && *c != '-')
                    .collect();
                if compact.is_empty() {
                    return Ok(Self::Binary(Vec::new()));
                }
                if compact.chars().all(|c| c.is_ascii_hexdigit()) && compact.len().is_multiple_of(2)
                {
                    let mut bytes = Vec::with_capacity(compact.len() / 2);
                    let raw = compact.as_bytes();
                    for i in (0..raw.len()).step_by(2) {
                        let pair =
                            std::str::from_utf8(&raw[i..i + 2]).map_err(|e| e.to_string())?;
                        bytes.push(u8::from_str_radix(pair, 16).map_err(|e| e.to_string())?);
                    }
                    Ok(Self::Binary(bytes))
                } else {
                    BASE64
                        .decode(trimmed)
                        .map(Self::Binary)
                        .map_err(|e| e.to_string())
                }
            }
            SettingType::AnsiString => Ok(Self::AnsiString(input.to_owned())),
            SettingType::WideString => Ok(Self::WideString(input.to_owned())),
        }
    }

    pub fn from_export(setting_type: SettingType, input: &str) -> Result<Self, String> {
        match setting_type {
            SettingType::Binary => {
                // Upstream .nip exports carry binary values as Base64, so try that
                // first to keep round trips exact. Hand-edited or third-party files
                // may also use the hex spellings the manual-entry parser accepts
                // (plain hex, `0x…`, `AA-BB-CC` byte groups).
                match BASE64.decode(input.trim()) {
                    Ok(bytes) => Ok(Self::Binary(bytes)),
                    Err(_) => Self::parse_binary_hex_fallback(input),
                }
            }
            _ => Self::parse_for_type(setting_type, input),
        }
    }

    /// Hex fallback for binary imports: like `parse_for_type`, but additionally
    /// accepts a `0x…` prefix on the whole value.
    fn parse_binary_hex_fallback(input: &str) -> Result<Self, String> {
        let trimmed = input.trim();
        let hex = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
            .unwrap_or(trimmed);
        Self::parse_for_type(SettingType::Binary, hex)
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Self::Dword(v) => Some(u64::from(*v)),
            Self::Qword(v) => Some(*v),
            _ => None,
        }
    }
}

fn parse_u32(input: &str) -> Result<u32, String> {
    // `DrsUtil.TryParseDwordSettingValue` parity: accepts `0x…`, `0x… trailing
    // comment` and plain decimal.
    crate::drs_util::try_parse_dword(input)
        .ok_or_else(|| format!("'{input}' is not a valid DWORD value"))
}

fn parse_u64(input: &str) -> Result<u64, String> {
    crate::drs_util::try_parse_qword(input)
        .ok_or_else(|| format!("'{input}' is not a valid QWORD value"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SettingLocation {
    CurrentProfile,
    GlobalProfile,
    BaseProfile,
    DefaultProfile,
    Unknown(i32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingState {
    pub id: u32,
    pub driver_name: String,
    pub setting_type: SettingType,
    pub location: SettingLocation,
    pub current_is_predefined: bool,
    pub predefined_valid: bool,
    pub predefined_value: SettingValue,
    pub current_value: SettingValue,
}

impl SettingState {
    pub fn effective_value(&self) -> &SettingValue {
        if self.current_is_predefined {
            &self.predefined_value
        } else {
            &self.current_value
        }
    }

    pub fn customized(&self) -> bool {
        self.location == SettingLocation::CurrentProfile && !self.current_is_predefined
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Application {
    pub name: String,
    pub friendly_name: String,
    pub launcher: String,
    pub file_in_folder: String,
    pub command_line: String,
    pub predefined: bool,
    pub metro: bool,
    pub command_line_app: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileSummary {
    pub name: String,
    pub predefined: bool,
    pub application_count: u32,
    pub setting_count: u32,
    pub gpu_support: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileData {
    pub summary: ProfileSummary,
    pub applications: Vec<Application>,
    pub settings: HashMap<u32, SettingState>,
    /// What applies instead of the user's values for which NVIDIA has none in this profile.
    pub inherited: HashMap<u32, SettingValue>,
}

impl ProfileData {
    /// Whether the user created or changed the profile, as far as the driver tells: it does not
    /// record that a program of NVIDIA was removed.
    pub fn customized(&self) -> bool {
        !self.summary.predefined
            || self.settings.values().any(SettingState::customized)
            || self.applications.iter().any(|program| !program.predefined)
    }

    /// The value that a reset of the setting gives, if it is known.
    pub fn value_after_reset(&self, id: u32) -> Option<&SettingValue> {
        let state = self.settings.get(&id)?;
        if !state.customized() {
            Some(state.effective_value())
        } else if state.predefined_valid {
            Some(&state.predefined_value)
        } else {
            self.inherited.get(&id)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingEdit {
    Set {
        setting_type: SettingType,
        value: SettingValue,
    },
    Reset,
}

#[derive(Debug, Clone, Default)]
pub struct ProfileEdits {
    pub settings: BTreeMap<u32, SettingEdit>,
}

impl ProfileEdits {
    pub fn is_empty(&self) -> bool {
        self.settings.is_empty()
    }

    pub fn clear(&mut self) {
        self.settings.clear();
    }

    pub fn len(&self) -> usize {
        self.settings.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_import_prefers_base64() {
        // Base64 of [0x00, 0x01, 0xFF]; "AAH/" must round-trip byte-exactly.
        let exported = SettingValue::Binary(vec![0x00, 0x01, 0xFF]).export_string();
        assert_eq!(exported, "AAH/");
        assert_eq!(
            SettingValue::from_export(SettingType::Binary, &exported),
            Ok(SettingValue::Binary(vec![0x00, 0x01, 0xFF]))
        );
        // "AAAA" is both valid Base64 and even-length hex — Base64 must win.
        assert_eq!(
            SettingValue::from_export(SettingType::Binary, "AAAA"),
            Ok(SettingValue::Binary(vec![0, 0, 0]))
        );
    }

    #[test]
    fn binary_import_accepts_hex_spellings() {
        assert_eq!(
            SettingValue::from_export(SettingType::Binary, "0x00000001"),
            Ok(SettingValue::Binary(vec![0x00, 0x00, 0x00, 0x01]))
        );
        assert_eq!(
            SettingValue::from_export(SettingType::Binary, "AA-BB-CC"),
            Ok(SettingValue::Binary(vec![0xAA, 0xBB, 0xCC]))
        );
        // "AABBCC" is not decodable Base64 (length not a multiple of 4), so the
        // hex spelling applies. Pure "AABB" would decode as Base64 by design.
        assert_eq!(
            SettingValue::from_export(SettingType::Binary, "AABBCC"),
            Ok(SettingValue::Binary(vec![0xAA, 0xBB, 0xCC]))
        );
    }

    #[test]
    fn binary_import_rejects_garbage() {
        assert!(SettingValue::from_export(SettingType::Binary, "!!!").is_err());
        // Odd-length hex is neither Base64 nor a complete byte sequence.
        assert!(SettingValue::from_export(SettingType::Binary, "ABC").is_err());
    }

    #[test]
    fn non_binary_import_unchanged() {
        assert_eq!(
            SettingValue::from_export(SettingType::Dword, "0x10"),
            Ok(SettingValue::Dword(16))
        );
        assert_eq!(
            SettingValue::from_export(SettingType::WideString, "C:\\nvngx.dll"),
            Ok(SettingValue::WideString("C:\\nvngx.dll".into()))
        );
    }
}
