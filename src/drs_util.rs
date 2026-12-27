//! Value formatting/parsing helpers (port of `Common/DrsUtil.cs`).

/// `0x00000000`-style fixed-width dword rendering.
pub fn dword_string(dword: u32) -> String {
    format!("0x{dword:08X}")
}

/// `0x0000000000000000`-style fixed-width qword rendering.
pub fn qword_string(qword: u64) -> String {
    format!("0x{qword:016X}")
}

/// 8-byte binaries render as hex qword, anything else as `AA-BB-CC`.
pub fn binary_string(binary: &[u8]) -> String {
    if binary.is_empty() {
        return String::new();
    }
    if binary.len() == 8 {
        let mut raw = [0u8; 8];
        raw.copy_from_slice(binary);
        return format!("0x{:016X}", u64::from_le_bytes(raw));
    }
    binary
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join("-")
}

fn hex_token(input: &str) -> Option<&str> {
    // "0xABC 123 comment" style inputs parse only the token before the first blank.
    let without_prefix = input
        .strip_prefix("0x")
        .or_else(|| input.strip_prefix("0X"))?;
    let blank = without_prefix.find(' ');
    let len = match blank {
        Some(pos) if pos > 0 => pos,
        _ => without_prefix.len(),
    };
    without_prefix.get(..len)
}

pub fn parse_dword_by_input_safe(input: &str) -> u32 {
    try_parse_dword(input).unwrap_or(0)
}

/// `DrsUtil.TryParseDwordByInputSafe` parity: `0x…` (token before the first
/// blank) or plain decimal; `None` when the text is not a number.
pub fn try_parse_dword(input: &str) -> Option<u32> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    if input.starts_with("0x") || input.starts_with("0X") {
        return hex_token(input).and_then(|token| u32::from_str_radix(token, 16).ok());
    }
    input.parse::<u32>().ok()
}

/// `DrsUtil.TryParseQwordByInputSafe` parity.
pub fn try_parse_qword(input: &str) -> Option<u64> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    if input.starts_with("0x") || input.starts_with("0X") {
        return hex_token(input).and_then(|token| u64::from_str_radix(token, 16).ok());
    }
    input.parse::<u64>().ok()
}

/// Parses user binary input: `0x…` (up to a qword), or `AA-BB-CC` byte lists.
/// Mirrors the C# behavior of returning null for unparseable text.
pub fn parse_binary_by_input_safe(input: &str) -> Option<Vec<u8>> {
    if input.trim().is_empty() {
        return None;
    }

    if (input.starts_with("0x") || input.starts_with("0X"))
        && let Some(token) = hex_token(input)
        && let Ok(qword) = u64::from_str_radix(token, 16)
    {
        return Some(qword.to_le_bytes().to_vec());
    }

    if input.contains('-') {
        return input
            .split('-')
            .map(|part| u8::from_str_radix(part, 16).map_err(|_| part.to_owned()))
            .collect::<Result<Vec<u8>, String>>()
            .ok();
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_fixed_width() {
        assert_eq!(dword_string(1), "0x00000001");
        assert_eq!(qword_string(1), "0x0000000000000001");
        assert_eq!(binary_string(&[0x11, 0x22]), "11-22");
        assert_eq!(binary_string(&1u64.to_le_bytes()), "0x0000000000000001");
        assert_eq!(binary_string(&[]), "");
    }

    #[test]
    fn parses_user_input_like_upstream() {
        assert_eq!(parse_dword_by_input_safe("0x00000004 ON"), 4);
        assert_eq!(parse_dword_by_input_safe("42"), 42);
        assert_eq!(parse_dword_by_input_safe("junk"), 0);
        assert_eq!(
            parse_binary_by_input_safe("0xFFFFFFFFFFFFFFFF"),
            Some(vec![0xFF; 8])
        );
        assert_eq!(
            parse_binary_by_input_safe("01-AA-FF"),
            Some(vec![0x01, 0xAA, 0xFF])
        );
        assert_eq!(parse_binary_by_input_safe(""), None);
    }

    #[test]
    fn strict_parsers_reject_non_numbers() {
        assert_eq!(try_parse_dword("0x00000001"), Some(1));
        assert_eq!(try_parse_dword("0x00000004 ON"), Some(4));
        assert_eq!(try_parse_dword(" 42 "), Some(42));
        assert_eq!(try_parse_dword("junk"), None);
        assert_eq!(try_parse_dword(""), None);
        assert_eq!(try_parse_qword("0xFFFFFFFFFFFFFFFF"), Some(u64::MAX));
        assert_eq!(try_parse_qword("nope"), None);
    }
}
