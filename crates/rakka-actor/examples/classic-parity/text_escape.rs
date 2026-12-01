//! The oracle's textual escaping, shared by every case family.

/// Every UTF-16 unit outside printable ASCII becomes `\uXXXX` (upper-case hex), like the oracle's `esc`.
pub fn escape_non_ascii_units(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for unit in text.encode_utf16() {
        match u8::try_from(unit) {
            Ok(ascii) if (0x20..=0x7e).contains(&ascii) => escaped.push(char::from(ascii)),
            _ => escaped.push_str(&format!("\\u{unit:04X}")),
        }
    }
    escaped
}

/// The oracle's `unesc`: every `\uXXXX` (upper-case hex) back to its UTF-16 unit.
pub fn unescape_units(text: &str) -> String {
    let mut units = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let escaped = rest.strip_prefix("\\u").and_then(|tail| tail.get(..4));
        let unit = escaped
            .filter(|hex| hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F')))
            .and_then(|hex| u16::from_str_radix(hex, 16).ok());
        if let Some(unit) = unit {
            units.push(unit);
            rest = &rest[6..];
        } else {
            units.extend_from_slice(first.encode_utf16(&mut [0; 2]));
            rest = &rest[first.len_utf8()..];
        }
    }
    String::from_utf16_lossy(&units)
}
