use std::{collections::HashMap, fs, io::Write, path::Path};

use quick_xml::{
    Reader, XmlVersion,
    de::from_str,
    events::{BytesStart, Event},
    se::to_string,
};
use serde::{Deserialize, Serialize};

use crate::{
    model::{ProfileData, SettingType, SettingValue},
    programs::{self, Conflict},
};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename = "ArrayOfProfile")]
pub struct NipProfiles {
    #[serde(rename = "Profile", default)]
    pub profiles: Vec<NipProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NipProfile {
    #[serde(rename = "ProfileName")]
    pub profile_name: String,
    #[serde(rename = "Executeables", default)]
    pub executables: NipExecutables,
    #[serde(rename = "Settings", default)]
    pub settings: NipSettings,
    #[serde(
        rename = "ExecutableFindFiles",
        default,
        skip_serializing_if = "NipFindFiles::is_empty"
    )]
    pub executable_find_files: NipFindFiles,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NipExecutables {
    #[serde(rename = "string", default)]
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NipSettings {
    #[serde(rename = "ProfileSetting", default)]
    pub items: Vec<NipSetting>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NipFindFiles {
    #[serde(rename = "ExecutableFindFile", default)]
    pub items: Vec<NipFindFile>,
}

impl NipFindFiles {
    fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NipFindFile {
    #[serde(rename = "@Executable")]
    pub executable: String,
    #[serde(rename = "@FindFile")]
    pub find_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NipSetting {
    #[serde(rename = "SettingNameInfo", default)]
    pub setting_name_info: String,
    #[serde(rename = "SettingID")]
    pub setting_id: u32,
    #[serde(rename = "SettingValue", default)]
    pub setting_value: String,
    #[serde(rename = "ValueType", default)]
    pub value_type: NipValueType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NipImportMode {
    #[default]
    Replace,
    Merge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NipValueType {
    #[default]
    Dword,
    AnsiString,
    String,
    /// Some third-party tools write this spelling for UTF-16 strings; accepted like upstream.
    #[serde(alias = "WideString")]
    WideString,
    Binary,
    Qword,
}

impl From<SettingType> for NipValueType {
    fn from(value: SettingType) -> Self {
        match value {
            SettingType::Dword => Self::Dword,
            SettingType::Binary => Self::Binary,
            SettingType::AnsiString => Self::AnsiString,
            SettingType::WideString => Self::String,
            SettingType::Qword => Self::Qword,
        }
    }
}

impl From<NipValueType> for SettingType {
    fn from(value: NipValueType) -> Self {
        match value {
            NipValueType::Dword => Self::Dword,
            NipValueType::Binary => Self::Binary,
            NipValueType::AnsiString => Self::AnsiString,
            NipValueType::String | NipValueType::WideString => Self::WideString,
            NipValueType::Qword => Self::Qword,
        }
    }
}

impl NipProfiles {
    pub fn read(path: &Path) -> Result<Self, String> {
        Self::read_path(path).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn read_path(path: &Path) -> Result<Self, String> {
        let raw = fs::read(path).map_err(|e| e.to_string())?;
        let xml = normalize_xml_to_utf8(&raw)?;
        check_document(&xml)?;
        let profiles: Self = from_str(&xml).map_err(|e| e.to_string())?;
        profiles.validate()?;
        Ok(profiles)
    }

    /// Finds what would end an import in the middle. Call it before the first change.
    pub fn validate(&self) -> Result<(), String> {
        for profile in &self.profiles {
            if profile.profile_name.is_empty() {
                return Err("a profile in the file has no name".into());
            }
            for setting in &profile.settings.items {
                nip_setting_value(setting).map_err(|error| {
                    format!(
                        "profile '{}', setting 0x{:08X} ({}): {error}",
                        profile.profile_name, setting.setting_id, setting.setting_name_info
                    )
                })?;
            }
        }
        Ok(())
    }

    pub fn write_utf16(&self, path: &Path) -> Result<(), String> {
        let body = to_string(self).map_err(|e| e.to_string())?;
        let xml = format!("<?xml version=\"1.0\" encoding=\"utf-16\"?>\r\n{body}");
        let mut bytes = Vec::with_capacity(xml.len() * 2 + 2);
        bytes.extend_from_slice(&[0xFF, 0xFE]);
        for word in xml.encode_utf16() {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        write_atomic(path, &bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn merge_files(paths: &[std::path::PathBuf]) -> Result<Self, String> {
        let mut output = Vec::<NipProfile>::new();
        let mut profile_index = HashMap::<String, usize>::new();
        for path in paths {
            let parsed = Self::read(path)?;
            for profile in parsed.profiles {
                // The driver has profiles whose names differ only in upper and lower case.
                let key = profile.profile_name.clone();
                if let Some(index) = profile_index.get(&key).copied() {
                    merge_profile(&mut output[index], profile);
                } else {
                    profile_index.insert(key, output.len());
                    output.push(profile);
                }
            }
        }
        Ok(Self { profiles: output })
    }
}

pub fn profile_to_nip(profile: &ProfileData, include_predefined: bool) -> NipProfile {
    let executables = profile
        .applications
        .iter()
        .map(|app| app.name.clone())
        .collect();
    let executable_find_files = profile
        .applications
        .iter()
        .filter(|app| !app.name.is_empty() && !app.file_in_folder.is_empty())
        .map(|app| NipFindFile {
            executable: app.name.clone(),
            find_file: app.file_in_folder.clone(),
        })
        .collect();
    let mut settings = profile
        .settings
        .values()
        .filter(|setting| {
            matches!(
                setting.location,
                crate::model::SettingLocation::CurrentProfile
            ) && (include_predefined || !setting.current_is_predefined)
        })
        .map(|setting| {
            let value = setting.effective_value();
            NipSetting {
                setting_name_info: setting.driver_name.clone(),
                setting_id: setting.id,
                setting_value: value.export_string(),
                value_type: setting.setting_type.into(),
            }
        })
        .collect::<Vec<_>>();
    settings.sort_by_key(|setting| setting.setting_id);

    NipProfile {
        profile_name: profile.summary.name.clone(),
        executables: NipExecutables { items: executables },
        settings: NipSettings { items: settings },
        executable_find_files: NipFindFiles {
            items: executable_find_files,
        },
    }
}

/// What an import could not do. Everything else was imported.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// One text for each program that belongs to another profile.
    pub conflicts: Vec<String>,
    /// New profiles that were left out, because none of their programs could be added.
    pub refused_profiles: usize,
    /// Settings that this driver does not have.
    pub unknown_settings: usize,
    /// Settings that need administrator rights.
    pub restricted_settings: usize,
}

impl ImportReport {
    /// Without a program, a new profile would have no effect; then `refused` is true.
    pub fn add_conflicts(&mut self, profile: &str, conflicts: &[Conflict], refused: bool) {
        let what = if refused { " was not imported" } else { "" };
        self.refused_profiles += usize::from(refused);
        let texts = conflicts
            .iter()
            .map(|conflict| format!("{profile}{what}: {conflict}"));
        self.conflicts.extend(texts);
    }

    pub fn summary(&self, profiles: usize) -> String {
        let imported = profiles - self.refused_profiles;
        let mut text = format!("Imported {imported} profile(s)");
        for (count, reason) in [
            (self.unknown_settings, "this driver does not have them"),
            (self.restricted_settings, "they need administrator rights"),
        ] {
            if count > 0 {
                text.push_str(&format!(", skipped {count} setting(s): {reason}"));
            }
        }
        text
    }
}

pub fn nip_setting_value(setting: &NipSetting) -> Result<SettingValue, String> {
    SettingValue::from_export(setting.value_type.into(), &setting.setting_value)
}

fn merge_profile(target: &mut NipProfile, source: NipProfile) {
    programs::merge(target, &source);

    let mut setting_index = target
        .settings
        .items
        .iter()
        .enumerate()
        .map(|(index, setting)| (setting.setting_id, index))
        .collect::<HashMap<_, _>>();
    for setting in source.settings.items {
        if let Some(index) = setting_index.get(&setting.setting_id).copied() {
            target.settings.items[index] = setting;
        } else {
            setting_index.insert(setting.setting_id, target.settings.items.len());
            target.settings.items.push(setting);
        }
    }
}

/// Serde stops after the first root and ignores unknown content. Check the entire document
/// and allow only the elements of a .nip file before a missing list can mean "remove all".
fn check_document(xml: &str) -> Result<(), String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_comments = true;
    let mut stack = Vec::new();
    let mut root_seen = false;
    let mut at_start = true;
    loop {
        let position = reader.buffer_position();
        let parent = stack.last().copied();
        let event = reader
            .read_event()
            .map_err(|e| format!("XML at byte {position}: {e}"))?;
        let result = match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                let name = check_element(element, parent, root_seen)
                    .map_err(|e| format!("XML at byte {position}: {e}"))?;
                root_seen = true;
                if matches!(event, Event::Start(_)) {
                    stack.push(name);
                }
                Ok(())
            }
            Event::End(_) => {
                stack.pop();
                Ok(())
            }
            Event::Text(text) if text.as_ref().bytes().all(is_xml_space) => Ok(()),
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_)
                if parent.is_some_and(text_element) =>
            {
                Ok(())
            }
            Event::Comment(_) | Event::PI(_) => Ok(()),
            Event::Decl(decl) if at_start => decl.version().map(|_| ()).map_err(|e| e.to_string()),
            Event::Eof if stack.is_empty() && root_seen => return Ok(()),
            Event::Eof => Err("incomplete profile document".into()),
            _ => Err("unexpected content in profile document".into()),
        };
        result.map_err(|e| format!("XML at byte {position}: {e}"))?;
        at_start = false;
    }
}

fn check_element(
    element: &BytesStart<'_>,
    parent: Option<&str>,
    root_seen: bool,
) -> Result<&'static str, String> {
    let name = element.local_name().into_inner();
    let expected: &[&str] = match parent {
        None if !root_seen => &["ArrayOfProfile"],
        Some("ArrayOfProfile") => &["Profile"],
        Some("Profile") => &[
            "ProfileName",
            "Executeables",
            "Settings",
            "ExecutableFindFiles",
        ],
        Some("Executeables") => &["string"],
        Some("Settings") => &["ProfileSetting"],
        Some("ProfileSetting") => &["SettingID", "SettingNameInfo", "SettingValue", "ValueType"],
        Some("ExecutableFindFiles") => &["ExecutableFindFile"],
        _ => &[],
    };
    let Some(name) = expected.iter().copied().find(|&element| element == name) else {
        return Err(format!("unexpected element <{name}>"));
    };
    for attribute in element.attributes() {
        attribute
            .map_err(|e| e.to_string())?
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|e| e.to_string())?;
    }
    Ok(name)
}

fn text_element(name: &str) -> bool {
    matches!(
        name,
        "ProfileName" | "string" | "SettingID" | "SettingNameInfo" | "SettingValue" | "ValueType"
    )
}

fn is_xml_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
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

/// Writes `bytes` so a crash mid-write can never leave a truncated target
/// behind: the payload first goes to a sibling `.tmp` file (same file stem,
/// e.g. `<name>.nip.tmp`), is flushed to disk, and is then renamed over the
/// target (atomic on NTFS). Same pattern as the settings.xml writer.
fn write_atomic(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut name = target
        .file_name()
        .unwrap_or_else(|| std::ffi::OsStr::new(""))
        .to_os_string();
    name.push(std::ffi::OsStr::new(".tmp"));
    let temp = target.with_file_name(name);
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

fn normalize_xml_to_utf8(raw: &[u8]) -> Result<String, String> {
    let text = if raw.starts_with(&[0xFF, 0xFE]) || raw.starts_with(&[0xFE, 0xFF]) {
        let (words, remainder) = raw[2..].as_chunks::<2>();
        if !remainder.is_empty() {
            return Err("incomplete UTF-16 code unit".into());
        }
        let decode = if raw[0] == 0xFF {
            u16::from_le_bytes
        } else {
            u16::from_be_bytes
        };
        let words: Vec<_> = words.iter().copied().map(decode).collect();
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
    fn parses_typical_nip() {
        let xml = r#"<ArrayOfProfile><Profile><ProfileName>Example</ProfileName><Executeables><string>game.exe</string></Executeables><Settings><ProfileSetting><SettingNameInfo></SettingNameInfo><SettingID>5390931</SettingID><SettingValue>4</SettingValue><ValueType>Dword</ValueType></ProfileSetting></Settings></Profile></ArrayOfProfile>"#;
        let profiles: NipProfiles = from_str(xml).unwrap();
        assert_eq!(profiles.profiles[0].profile_name, "Example");
        assert_eq!(profiles.profiles[0].settings.items[0].setting_id, 5_390_931);
    }

    #[test]
    fn accepts_wide_string_value_type_alias() {
        let xml = r#"<ArrayOfProfile><Profile><ProfileName>Example</ProfileName><Settings><ProfileSetting><SettingNameInfo>Name</SettingNameInfo><SettingID>283672577</SettingID><SettingValue>C:\nvngx.dll</SettingValue><ValueType>WideString</ValueType></ProfileSetting></Settings></Profile></ArrayOfProfile>"#;
        let profiles: NipProfiles = from_str(xml).unwrap();
        let setting = &profiles.profiles[0].settings.items[0];
        assert_eq!(
            SettingType::from(setting.value_type),
            SettingType::WideString
        );
        assert!(matches!(
            nip_setting_value(setting),
            Ok(SettingValue::WideString(_))
        ));
    }

    #[test]
    fn round_trips_utf16_nip_document() {
        let profiles = NipProfiles {
            profiles: vec![NipProfile {
                profile_name: "Round Trip".into(),
                executables: NipExecutables {
                    items: vec!["game.exe".into()],
                },
                settings: NipSettings {
                    items: vec![NipSetting {
                        setting_name_info: "rBAR - Feature".into(),
                        setting_id: 0x10F1_DC81,
                        setting_value: "1".into(),
                        value_type: NipValueType::Dword,
                    }],
                },
                executable_find_files: NipFindFiles { items: Vec::new() },
            }],
        };
        let path = std::env::temp_dir().join(format!("npi-roundtrip-{}.nip", std::process::id()));
        profiles.write_utf16(&path).unwrap();
        let parsed = NipProfiles::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(parsed.profiles.len(), 1);
        assert_eq!(parsed.profiles[0].profile_name, "Round Trip");
        assert_eq!(parsed.profiles[0].settings.items[0].setting_id, 0x10F1_DC81);
        assert_eq!(parsed.profiles[0].executables.items, vec!["game.exe"]);
    }

    #[test]
    fn parses_utf8_bom_nip_files() {
        let xml = "\u{FEFF}<ArrayOfProfile><Profile><ProfileName>Bommed</ProfileName></Profile></ArrayOfProfile>";
        let path = std::env::temp_dir().join(format!("npi-bom-{}.nip", std::process::id()));
        fs::write(&path, xml.as_bytes()).expect("write BOM-prefixed file");
        let parsed = NipProfiles::read(&path);
        let _ = fs::remove_file(&path);
        let parsed = parsed.expect("UTF-8 BOM must be tolerated");
        assert_eq!(parsed.profiles[0].profile_name, "Bommed");
    }

    #[test]
    fn nip_write_replaces_existing_file_without_temp_leftovers() {
        let dir = std::env::temp_dir().join(format!("npi-nip-replace-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("target.nip");
        fs::write(&path, b"stale bytes").expect("seed stale file");

        let profiles = NipProfiles {
            profiles: vec![NipProfile {
                profile_name: "Replaced".into(),
                ..NipProfile::default()
            }],
        };
        profiles
            .write_utf16(&path)
            .expect("overwrite existing target");
        assert!(!dir.join("target.nip.tmp").exists(), "no temp leftovers");
        let parsed = NipProfiles::read(&path).expect("read back");
        assert_eq!(parsed.profiles[0].profile_name, "Replaced");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_nip_write_leaves_no_temp_file() {
        let dir = std::env::temp_dir().join(format!("npi-nip-fail-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("temp dir");
        // The target itself is a directory, so the final rename can never succeed.
        let target = dir.join("blocked.nip");
        fs::create_dir_all(&target).expect("blocked target");

        let profiles = NipProfiles::default();
        assert!(profiles.write_utf16(&target).is_err());
        assert!(
            !dir.join("blocked.nip.tmp").exists(),
            "temp file must be cleaned up"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    fn read_bytes(name: &str, bytes: &[u8]) -> Result<NipProfiles, String> {
        let path = std::env::temp_dir().join(format!("npi-{name}-{}.nip", std::process::id()));
        fs::write(&path, bytes).expect("write");
        let read = NipProfiles::read(&path);
        fs::remove_file(&path).expect("remove");
        read
    }

    /// The layout that the original writes.
    const ORIGINAL: &str = "<?xml version=\"1.0\" encoding=\"utf-16\"?>\r\n<ArrayOfProfile>\r\n  <Profile>\r\n    <ProfileName>Game</ProfileName>\r\n    <Executeables>\r\n      <string>a.exe</string>\r\n    </Executeables>\r\n    <Settings>\r\n      <ProfileSetting>\r\n        <SettingNameInfo />\r\n        <SettingID>1</SettingID>\r\n        <SettingValue>2</SettingValue>\r\n        <ValueType>Dword</ValueType>\r\n      </ProfileSetting>\r\n    </Settings>\r\n    <ExecutableFindFiles />\r\n  </Profile>\r\n</ArrayOfProfile>";

    #[test]
    fn damaged_files_are_refused_as_a_whole() {
        assert!(read_bytes("whole", ORIGINAL.as_bytes()).is_ok());
        let content = ORIGINAL.find("<ArrayOfProfile>").expect("root");
        for length in content..ORIGINAL.len() {
            let cut = read_bytes("cut", &ORIGINAL.as_bytes()[..length]);
            assert!(cut.is_err(), "cut at {length}: {cut:?}");
        }
        for (name, text) in [
            ("empty", ""),
            ("text", "hello"),
            ("page", "<!DOCTYPE html><html><body>404</body></html>"),
            (
                "catalog",
                "<CustomSettingNames><Settings/></CustomSettingNames>",
            ),
            // Regression: a "replace" import of these emptied the profile.
            (
                "other",
                "<Backup><Profile><ProfileName>Game</ProfileName></Profile></Backup>",
            ),
            (
                "comment",
                "<Backup><!-- <ArrayOfProfile> --><Profile><ProfileName>Game</ProfileName></Profile></Backup>",
            ),
            (
                "entity",
                "<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///C:/Windows/win.ini\">]><ArrayOfProfile><Profile><ProfileName>&x;</ProfileName></Profile></ArrayOfProfile>",
            ),
            ("second-root", "<ArrayOfProfile/><ArrayOfProfile/>"),
            ("trailing-truncation", "<ArrayOfProfile/><ArrayOfProfile"),
            ("trailing-text", "<ArrayOfProfile/>extra"),
            ("leading-text", "extra<ArrayOfProfile/>"),
            (
                "misplaced-declaration",
                "<ArrayOfProfile/><?xml version=\"1.0\"?>",
            ),
            (
                "missing-name",
                "<ArrayOfProfile><Profile/></ArrayOfProfile>",
            ),
            (
                "unexpected-profile",
                "<ArrayOfProfile><Profiles/></ArrayOfProfile>",
            ),
            (
                "misspelled-apps",
                "<ArrayOfProfile><Profile><ProfileName>Game</ProfileName><Executeables><String>a.exe</String></Executeables></Profile></ArrayOfProfile>",
            ),
            (
                "misspelled-app-list",
                "<ArrayOfProfile><Profile><ProfileName>Game</ProfileName><Executables/></Profile></ArrayOfProfile>",
            ),
            (
                "misspelled-settings",
                "<ArrayOfProfile><Profile><ProfileName>Game</ProfileName><Settings><ProfileSettings/></Settings></Profile></ArrayOfProfile>",
            ),
            (
                "missing-id",
                "<ArrayOfProfile><Profile><ProfileName>Game</ProfileName><Settings><ProfileSetting><SettingValue>1</SettingValue></ProfileSetting></Settings></Profile></ArrayOfProfile>",
            ),
            (
                "missing-condition",
                "<ArrayOfProfile><Profile><ProfileName>Game</ProfileName><ExecutableFindFiles><ExecutableFindFile Executable=\"game.exe\"/></ExecutableFindFiles></Profile></ArrayOfProfile>",
            ),
            (
                "nested-text",
                "<ArrayOfProfile><Profile><ProfileName>Game</ProfileName><Executeables><string>a.exe<string/></string></Executeables></Profile></ArrayOfProfile>",
            ),
        ] {
            let read = read_bytes(name, text.as_bytes());
            assert!(read.is_err(), "{name}: {read:?}");
        }
        assert!(read_bytes("nothing", b"<ArrayOfProfile/>").is_ok());
        let with_schema = b"<!-- x --><ArrayOfProfile xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"></ArrayOfProfile>";
        assert!(read_bytes("schema", with_schema).is_ok());
        let sparse = b"<nip:ArrayOfProfile xmlns:nip=\"urn:test\"><nip:Profile><nip:ProfileName>Game</nip:ProfileName><nip:Settings/><nip:Executeables/></nip:Profile></nip:ArrayOfProfile><!-- valid epilogue -->";
        assert_eq!(
            read_bytes("sparse", sparse).unwrap().profiles[0].profile_name,
            "Game"
        );
        assert!(read_bytes("partial-unit", &[0xFF, 0xFE, b'<']).is_err());
    }

    #[test]
    fn unusual_text_survives_a_file() {
        for text in [
            " a  b ",
            "a\r\nb",
            "\t",
            "]]>",
            "&amp;<>\"'",
            "ä 漢 \u{1F3AE}",
        ] {
            let profiles = NipProfiles {
                profiles: vec![NipProfile {
                    profile_name: text.into(),
                    executables: NipExecutables {
                        items: vec![text.into()],
                    },
                    settings: NipSettings {
                        items: vec![NipSetting {
                            setting_value: text.into(),
                            value_type: NipValueType::String,
                            ..NipSetting::default()
                        }],
                    },
                    executable_find_files: NipFindFiles {
                        items: vec![NipFindFile {
                            executable: text.into(),
                            find_file: text.into(),
                        }],
                    },
                }],
            };
            let path = std::env::temp_dir().join(format!("npi-odd-{}.nip", std::process::id()));
            profiles.write_utf16(&path).expect("write");
            let read = NipProfiles::read(&path).expect("read");
            fs::remove_file(&path).expect("remove");
            assert_eq!(format!("{read:?}"), format!("{profiles:?}"));
        }
    }

    /// Regression: they were merged into one, so the first got the settings of the last.
    #[test]
    fn names_that_differ_in_case_are_different_profiles() {
        let path = std::env::temp_dir().join(format!("npi-case-{}.nip", std::process::id()));
        let named = |name: &str| NipProfile {
            profile_name: name.into(),
            ..NipProfile::default()
        };
        let profiles = vec![named("Kenshi"), named("kenshi"), named("Kenshi")];
        NipProfiles { profiles }.write_utf16(&path).expect("write");
        let merged = NipProfiles::merge_files(std::slice::from_ref(&path)).expect("read");
        fs::remove_file(&path).expect("remove");
        let names: Vec<_> = merged.profiles.iter().map(|p| &p.profile_name).collect();
        assert_eq!(names, ["Kenshi", "kenshi"]);
    }

    #[test]
    fn a_profile_without_a_name_is_refused_before_any_change() {
        let profiles = NipProfiles {
            profiles: vec![NipProfile::default()],
        };
        assert!(profiles.validate().is_err());
    }
}
