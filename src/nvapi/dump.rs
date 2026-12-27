//! Reads what nvoxide needs from the driver's text export: the names of all profiles and
//! which settings are stored encrypted.

use crate::decrypt::InternalSettingMap;

#[derive(Default)]
pub struct Dump {
    /// All profile names in UTF-16, each followed by a zero.
    pub names: Vec<u16>,
    pub internal_settings: InternalSettingMap,
}

impl Dump {
    pub fn parse(raw: &[u8]) -> Self {
        let mut dump = Self::default();
        let mut profile = String::new();
        for_each_line(raw, |line| dump.add_line(line.trim(), &mut profile));
        dump
    }

    fn add_line(&mut self, line: &str, profile: &mut String) {
        // The driver writes names as they are, even with backslashes and quotes.
        if let Some((name, _)) = line
            .strip_prefix("Profile \"")
            .and_then(|rest| rest.rsplit_once('"'))
        {
            name.clone_into(profile);
            self.names
                .extend(profile.encode_utf16().filter(|unit| *unit != 0));
            self.names.push(0);
        } else if line.ends_with("InternalSettingFlag=V0")
            && let Some((_, rest)) = line.split_once("ID_0x")
            && let Some(id) = rest
                .get(..8)
                .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        {
            self.internal_settings.insert(profile, id);
        }
    }
}

/// Goes through the lines without converting the whole file, which has several megabytes.
fn for_each_line(raw: &[u8], mut visit: impl FnMut(&str)) {
    let Some(text) = raw.strip_prefix(&[0xFF, 0xFE]) else {
        // Not what the drivers known today write.
        return String::from_utf8_lossy(raw).lines().for_each(visit);
    };
    let mut line = String::new();
    for units in text.as_chunks::<2>().0.split(|unit| *unit == [b'\n', 0]) {
        line.clear();
        let units = units.iter().map(|unit| u16::from_le_bytes(*unit));
        line.extend(
            char::decode_utf16(units).map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER)),
        );
        visit(&line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str) -> Vec<u8> {
        [0xFEFF]
            .into_iter()
            .chain(text.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect()
    }

    const TEXT: &str = "BaseProfile \"Base Profile\"\r\n\r\n\
        Profile \"Grüße\"\r\n    ShowOn GeForce\r\n    ProfileType Application\r\n\
        \x20   Executable \"Profile \\\"x\\\".exe\"\r\n\
        \x20   Setting ID_0x1234abcd = 0x00000001 InternalSettingFlag=V0\r\n\
        \x20   Setting ID_0x00000001 = 0x00000001\r\nEndProfile\r\n\r\n\
        Profile \"d:\\games\\a \"b\".exe\" UserSpecified=true\r\nEndProfile\r\n";

    #[test]
    fn finds_names_and_encrypted_settings() {
        for raw in [utf16(TEXT), TEXT.as_bytes().to_vec()] {
            let dump = Dump::parse(&raw);
            let names = String::from_utf16(&dump.names).expect("names");
            assert_eq!(names, "Grüße\0d:\\games\\a \"b\".exe\0");
            assert!(dump.internal_settings.contains("Grüße", 0x1234_ABCD));
            assert!(!dump.internal_settings.contains("Grüße", 1));
            assert!(
                !dump
                    .internal_settings
                    .contains("d:\\games\\a \"b\".exe", 0x1234_ABCD)
            );
        }
    }

    #[test]
    fn damaged_text_is_no_problem() {
        for text in [
            "",
            "Profile \"",
            "Profile \"a\\",
            "ID_0x12 InternalSettingFlag=V0",
        ] {
            Dump::parse(&utf16(text));
        }
        Dump::parse(&[0xFF, 0xFE, 0x00, 0xD8, 0x0A]);
    }
}
