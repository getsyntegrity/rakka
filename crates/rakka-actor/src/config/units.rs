// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/util/Helpers.scala and actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala (Apache-2.0).
//! Durations (`5 s`, `10ms`) and memory sizes (`128 KiB`, `1 MB`).

use super::exact_decimal;
use super::model::NumRepr;
use crate::actor::jstring::decimal_digit_value;
use crate::util::TimeUnit;

/// Splits `"<number> <unit>"`: the unit is the trailing run of letters, and white space around both is dropped.
fn split_unit(input: &str) -> (&str, &str) {
    let trimmed = input.trim_matches(is_trimmed);
    let unit_len: usize = trimmed
        .chars()
        .rev()
        .take_while(|&c| is_letter(c))
        .map(char::len_utf8)
        .sum();
    let (num, unit) = trimmed.split_at(trimmed.len() - unit_len);
    (num.trim_matches(is_trimmed), unit)
}

/// The white space Typesafe Config trims, as measured through the oracle over the Basic Multilingual Plane.
fn is_trimmed(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || matches!(c, '\u{1c}'..='\u{1f}' | '\u{feff}')
}

fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
        || NON_ASCII_LETTERS
            .binary_search_by(|&(first, last)| {
                if u32::from(last) < u32::from(c) {
                    std::cmp::Ordering::Less
                } else if u32::from(first) > u32::from(c) {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .is_ok()
}

fn duration_unit(unit: &str) -> Option<TimeUnit> {
    Some(match unit {
        "ns" | "nano" | "nanos" | "nanosecond" | "nanoseconds" => TimeUnit::Nanoseconds,
        "us" | "micro" | "micros" | "microsecond" | "microseconds" => TimeUnit::Microseconds,
        "" | "ms" | "milli" | "millis" | "millisecond" | "milliseconds" => TimeUnit::Milliseconds,
        "s" | "second" | "seconds" => TimeUnit::Seconds,
        "m" | "minute" | "minutes" => TimeUnit::Minutes,
        "h" | "hour" | "hours" => TimeUnit::Hours,
        "d" | "day" | "days" => TimeUnit::Days,
        _ => return None,
    })
}

/// `config.getDuration(path, target)` on the text of the value; `Err` is the message after `Invalid value at '<path>': `.
pub(crate) fn parse_duration(input: &str, target: TimeUnit) -> Result<i64, String> {
    let (num, unit_text) = split_unit(input);
    if num.is_empty() {
        return Err(format!("No number in duration value '{input}'"));
    }
    let unit = duration_unit(unit_text).ok_or_else(|| {
        format!("Could not parse time unit '{unit_text}' (try ns, us, ms, s, m, h, d)")
    })?;
    let number =
        duration_number(num).ok_or_else(|| format!("Could not parse duration number '{num}'"))?;
    let unit_ns = unit.nanos();
    // Typesafe Config first turns the value into a `long` count of nanoseconds, saturating at `Long.MAX_VALUE` and
    // `Long.MIN_VALUE`, and only then converts it to the requested unit (so `106752 d` in ms is `9223372036854`).
    let total_ns = match number {
        DurationNumber::Whole(n) => clamp(i128::from(n) * i128::from(unit_ns)),
        DurationNumber::Fractional(f) => (f * unit_ns as f64) as i64, // saturating, NaN is 0, like Java's `(long)`
    };
    Ok(total_ns / target.nanos())
}

/// The number of a duration: `[+-]?[0-9]+` is a `long` (`Long.parseLong`), anything else is read by `Double.valueOf`.
enum DurationNumber {
    Whole(i64),
    Fractional(f64),
}

fn duration_number(text: &str) -> Option<DurationNumber> {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if !unsigned.is_empty() && unsigned.bytes().all(|b| b.is_ascii_digit()) {
        return text.parse().ok().map(DurationNumber::Whole);
    }
    double_value(text).map(DurationNumber::Fractional)
}

/// `Double.parseDouble` for the characters that can reach it here: an optional sign, `NaN`, `Infinity`, or
/// `digits[.digits][e[+-]digits]` (`5.`, `.5` and `1e3` included).
fn java_double(text: &str) -> Option<f64> {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    match unsigned {
        "NaN" => return Some(f64::NAN),
        "Infinity" => {
            return Some(if text.starts_with('-') {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            });
        }
        _ => {}
    }
    let bytes = unsigned.as_bytes();
    let digits = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let mut i = digits(0);
    let mut mantissa_digits = i;
    if bytes.get(i) == Some(&b'.') {
        let fraction = digits(i + 1);
        mantissa_digits += fraction;
        i += 1 + fraction;
    }
    if mantissa_digits == 0 {
        return None;
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let exponent = digits(i);
        if exponent == 0 {
            return None;
        }
        i += exponent;
    }
    if i != bytes.len() {
        return None;
    }
    text.parse().ok()
}

/// The number a getter reads from a string: `Long.parseLong`, else `Double.valueOf`.
pub(crate) fn number_from_text(text: &str) -> Option<NumRepr> {
    if let Ok(whole) = with_ascii_digits(text).parse::<i64>() {
        return Some(NumRepr::Int(whole));
    }
    double_value(text).map(NumRepr::Float)
}

/// Every decimal digit of the Basic Multilingual Plane as its ASCII digit: `Long.parseLong` and
/// `new BigDecimal` read the digits of any script (`Character.digit`).
fn with_ascii_digits(text: &str) -> String {
    let ascii = |c: char| {
        let unit = u16::try_from(u32::from(c)).ok()?;
        let value = u32::try_from(decimal_digit_value(unit)?).ok()?;
        char::from_digit(value, 10)
    };
    text.chars().map(|c| ascii(c).unwrap_or(c)).collect()
}

/// The grammar of the Javadoc of `Double.valueOf(String)`: surrounding white space, a type suffix and
/// hexadecimal included; ASCII digits only.
fn double_value(text: &str) -> Option<f64> {
    let trimmed = text.trim_matches(|c: char| c <= ' ');
    let unsigned = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    if matches!(unsigned, "NaN" | "Infinity") {
        return java_double(trimmed);
    }
    let numeral = trimmed
        .strip_suffix(['d', 'D', 'f', 'F'])
        .unwrap_or(trimmed);
    match unsigned.get(..2) {
        Some("0x" | "0X") => {
            let sign = if trimmed.starts_with('-') { -1.0 } else { 1.0 };
            // the digits follow the optional sign and the two characters of the prefix
            let digits_from = trimmed.len() - unsigned.len() + 2;
            Some(sign * hexadecimal(numeral.get(digits_from..)?)?)
        }
        // `NaN` and `Infinity` take no suffix
        _ if numeral.ends_with(|c: char| c.is_ascii_digit() || c == '.') => java_double(numeral),
        _ => None,
    }
}

/// `[+-]?digits`, saturating at the limits of an `i64`.
fn saturated_integer(text: &str) -> Option<i64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let limit = if text.starts_with('-') {
        i64::MIN
    } else {
        i64::MAX
    };
    Some(text.parse().unwrap_or(limit))
}

/// The magnitude of `digits[.digits]p[+-]digits`, hexadecimal before the binary exponent.
fn hexadecimal(text: &str) -> Option<f64> {
    let (significand, exponent) = text.split_once(['p', 'P'])?;
    let mut scale = saturated_integer(exponent)?;
    let (whole, fraction) = significand.split_once('.').unwrap_or((significand, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    // the value is `bits * 2^scale`, plus less than one unit of `bits` when `inexact`
    let (mut bits, mut inexact) = (0u64, false);
    for (position, digit) in whole.chars().chain(fraction.chars()).enumerate() {
        let digit = u64::from(digit.to_digit(16)?);
        let after_point = position >= whole.len();
        if bits >> 60 == 0 {
            bits = bits * 16 + digit;
            if after_point {
                scale = scale.saturating_sub(4);
            }
        } else {
            inexact |= digit != 0;
            if !after_point {
                scale = scale.saturating_add(4);
            }
        }
    }
    Some(nearest_double(bits, scale, inexact))
}

/// The double nearest to `bits * 2^scale` (a little more when `inexact`), ties to even, rounded once.
fn nearest_double(bits: u64, scale: i64, inexact: bool) -> f64 {
    if bits == 0 {
        return 0.0;
    }
    // the exponent of the leading bit
    let top = scale.saturating_add(i64::from(63 - bits.leading_zeros()));
    if top > 1023 {
        return f64::INFINITY;
    }
    if top < -1075 {
        return 0.0;
    }
    // a double keeps 53 bits, fewer below the normal range, where the last one is worth 2^-1074
    let last = (top - 52).max(-1074);
    let wide = u128::from(bits);
    let kept = if last <= scale {
        wide << (scale - last)
    } else {
        let dropped = last - scale;
        let (kept, rest) = (wide >> dropped, wide & ((1 << dropped) - 1));
        let half = 1 << (dropped - 1);
        let up = rest > half || (rest == half && (inexact || kept & 1 == 1));
        kept + u128::from(up)
    };
    // the layout of IEEE 754: adding the 53-bit significand to the exponent field below it also gives
    // the subnormals, and the next exponent (or infinity) when rounding went up to 2^53
    let field = u64::try_from(last + 1074).unwrap_or_default();
    f64::from_bits((field << 52) + u64::try_from(kept).unwrap_or_default())
}

fn clamp(v: i128) -> i64 {
    i64::try_from(v).unwrap_or(if v < 0 { i64::MIN } else { i64::MAX })
}

const SIZE_UNITS_HINT: &str = "try k, K, kB, KiB, kilobytes, kibibytes";

/// Multiplier of a size unit, as a power of 1000 or 1024.
fn size_multiplier(unit: &str) -> Option<u128> {
    let bin = |n: u32| 1024u128.pow(n);
    let dec = |n: u32| 1000u128.pow(n);
    let table: [(u32, &[&str], &[&str]); 8] = [
        (
            1,
            &["k", "K", "Ki", "KiB", "kibibyte", "kibibytes"],
            &["kB", "kilobyte", "kilobytes"],
        ),
        (
            2,
            &["m", "M", "Mi", "MiB", "mebibyte", "mebibytes"],
            &["MB", "megabyte", "megabytes"],
        ),
        (
            3,
            &["g", "G", "Gi", "GiB", "gibibyte", "gibibytes"],
            &["GB", "gigabyte", "gigabytes"],
        ),
        (
            4,
            &["t", "T", "Ti", "TiB", "tebibyte", "tebibytes"],
            &["TB", "terabyte", "terabytes"],
        ),
        (
            5,
            &["p", "P", "Pi", "PiB", "pebibyte", "pebibytes"],
            &["PB", "petabyte", "petabytes"],
        ),
        (
            6,
            &["e", "E", "Ei", "EiB", "exbibyte", "exbibytes"],
            &["EB", "exabyte", "exabytes"],
        ),
        (
            7,
            &["z", "Z", "Zi", "ZiB", "zebibyte", "zebibytes"],
            &["ZB", "zettabyte", "zettabytes"],
        ),
        (
            8,
            &["y", "Y", "Yi", "YiB", "yobibyte", "yobibytes"],
            &["YB", "yottabyte", "yottabytes"],
        ),
    ];
    if matches!(unit, "" | "b" | "B" | "byte" | "bytes") {
        return Some(1);
    }
    table.iter().find_map(|(n, binary, decimal)| {
        if binary.contains(&unit) {
            Some(bin(*n))
        } else if decimal.contains(&unit) {
            Some(dec(*n))
        } else {
            None
        }
    })
}

/// Why a text is not a size.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SizeError {
    /// Not a size, or a negative one.
    BadValue(String),
    /// A number with a unit beyond a `long`: `getMemorySize` reports it as an `IllegalArgumentException`.
    BeyondLong(String),
}

impl SizeError {
    pub(crate) fn into_message(self) -> String {
        match self {
            SizeError::BadValue(message) | SizeError::BeyondLong(message) => message,
        }
    }
}

/// A size given as a number: it cannot be negative.
pub(crate) fn non_negative_size(bytes: i64) -> Result<i64, SizeError> {
    if bytes < 0 {
        let magnitude = bytes.unsigned_abs().to_string();
        return Err(SizeError::BadValue(negative_size(&magnitude)));
    }
    Ok(bytes)
}

fn negative_size(magnitude: &str) -> String {
    format!("Attempt to construct memory size with negative number: -{magnitude}")
}

/// `config.getBytes(path)` on the text of a value that is not a number by itself; `Err` is the message after `Invalid value at '<path>': `.
pub(crate) fn parse_size(input: &str) -> Result<i64, SizeError> {
    let (num, unit_text) = split_unit(input);
    let refused = |message: String| SizeError::BadValue(message);
    if num.is_empty() {
        return Err(refused(format!(
            "No number in size-in-bytes value '{input}'"
        )));
    }
    let mult = size_multiplier(unit_text).ok_or_else(|| {
        refused(format!(
            "Could not parse size-in-bytes unit '{unit_text}' ({SIZE_UNITS_HINT})"
        ))
    })?;
    let (negative, exact) = exact_decimal::scaled_product(&with_ascii_digits(num), mult)
        .ok_or_else(|| refused(format!("Could not parse size-in-bytes number '{num}'")))?;
    if negative && exact != "0" {
        return Err(refused(negative_size(&exact)));
    }
    exact.parse::<i64>().map_err(|_| {
        SizeError::BeyondLong(format!(
            "size-in-bytes value is out of range for a 64-bit long: '{exact}'"
        ))
    })
}

/// The letters above ASCII (`Character.isLetter` of one UTF-16 unit), as ranges. Measured through the oracle (JDK 17):
/// the characters a unit is made of, over the whole Basic Multilingual Plane.
#[rustfmt::skip]
const NON_ASCII_LETTERS: &[(u16, u16)] = &[
    (0x00AA, 0x00AA), (0x00B5, 0x00B5), (0x00BA, 0x00BA), (0x00C0, 0x00D6), (0x00D8, 0x00F6), (0x00F8, 0x02C1), (0x02C6, 0x02D1),
    (0x02E0, 0x02E4), (0x02EC, 0x02EC), (0x02EE, 0x02EE), (0x0370, 0x0374), (0x0376, 0x0377), (0x037A, 0x037D), (0x037F, 0x037F),
    (0x0386, 0x0386), (0x0388, 0x038A), (0x038C, 0x038C), (0x038E, 0x03A1), (0x03A3, 0x03F5), (0x03F7, 0x0481), (0x048A, 0x052F),
    (0x0531, 0x0556), (0x0559, 0x0559), (0x0560, 0x0588), (0x05D0, 0x05EA), (0x05EF, 0x05F2), (0x0620, 0x064A), (0x066E, 0x066F),
    (0x0671, 0x06D3), (0x06D5, 0x06D5), (0x06E5, 0x06E6), (0x06EE, 0x06EF), (0x06FA, 0x06FC), (0x06FF, 0x06FF), (0x0710, 0x0710),
    (0x0712, 0x072F), (0x074D, 0x07A5), (0x07B1, 0x07B1), (0x07CA, 0x07EA), (0x07F4, 0x07F5), (0x07FA, 0x07FA), (0x0800, 0x0815),
    (0x081A, 0x081A), (0x0824, 0x0824), (0x0828, 0x0828), (0x0840, 0x0858), (0x0860, 0x086A), (0x08A0, 0x08B4), (0x08B6, 0x08C7),
    (0x0904, 0x0939), (0x093D, 0x093D), (0x0950, 0x0950), (0x0958, 0x0961), (0x0971, 0x0980), (0x0985, 0x098C), (0x098F, 0x0990),
    (0x0993, 0x09A8), (0x09AA, 0x09B0), (0x09B2, 0x09B2), (0x09B6, 0x09B9), (0x09BD, 0x09BD), (0x09CE, 0x09CE), (0x09DC, 0x09DD),
    (0x09DF, 0x09E1), (0x09F0, 0x09F1), (0x09FC, 0x09FC), (0x0A05, 0x0A0A), (0x0A0F, 0x0A10), (0x0A13, 0x0A28), (0x0A2A, 0x0A30),
    (0x0A32, 0x0A33), (0x0A35, 0x0A36), (0x0A38, 0x0A39), (0x0A59, 0x0A5C), (0x0A5E, 0x0A5E), (0x0A72, 0x0A74), (0x0A85, 0x0A8D),
    (0x0A8F, 0x0A91), (0x0A93, 0x0AA8), (0x0AAA, 0x0AB0), (0x0AB2, 0x0AB3), (0x0AB5, 0x0AB9), (0x0ABD, 0x0ABD), (0x0AD0, 0x0AD0),
    (0x0AE0, 0x0AE1), (0x0AF9, 0x0AF9), (0x0B05, 0x0B0C), (0x0B0F, 0x0B10), (0x0B13, 0x0B28), (0x0B2A, 0x0B30), (0x0B32, 0x0B33),
    (0x0B35, 0x0B39), (0x0B3D, 0x0B3D), (0x0B5C, 0x0B5D), (0x0B5F, 0x0B61), (0x0B71, 0x0B71), (0x0B83, 0x0B83), (0x0B85, 0x0B8A),
    (0x0B8E, 0x0B90), (0x0B92, 0x0B95), (0x0B99, 0x0B9A), (0x0B9C, 0x0B9C), (0x0B9E, 0x0B9F), (0x0BA3, 0x0BA4), (0x0BA8, 0x0BAA),
    (0x0BAE, 0x0BB9), (0x0BD0, 0x0BD0), (0x0C05, 0x0C0C), (0x0C0E, 0x0C10), (0x0C12, 0x0C28), (0x0C2A, 0x0C39), (0x0C3D, 0x0C3D),
    (0x0C58, 0x0C5A), (0x0C60, 0x0C61), (0x0C80, 0x0C80), (0x0C85, 0x0C8C), (0x0C8E, 0x0C90), (0x0C92, 0x0CA8), (0x0CAA, 0x0CB3),
    (0x0CB5, 0x0CB9), (0x0CBD, 0x0CBD), (0x0CDE, 0x0CDE), (0x0CE0, 0x0CE1), (0x0CF1, 0x0CF2), (0x0D04, 0x0D0C), (0x0D0E, 0x0D10),
    (0x0D12, 0x0D3A), (0x0D3D, 0x0D3D), (0x0D4E, 0x0D4E), (0x0D54, 0x0D56), (0x0D5F, 0x0D61), (0x0D7A, 0x0D7F), (0x0D85, 0x0D96),
    (0x0D9A, 0x0DB1), (0x0DB3, 0x0DBB), (0x0DBD, 0x0DBD), (0x0DC0, 0x0DC6), (0x0E01, 0x0E30), (0x0E32, 0x0E33), (0x0E40, 0x0E46),
    (0x0E81, 0x0E82), (0x0E84, 0x0E84), (0x0E86, 0x0E8A), (0x0E8C, 0x0EA3), (0x0EA5, 0x0EA5), (0x0EA7, 0x0EB0), (0x0EB2, 0x0EB3),
    (0x0EBD, 0x0EBD), (0x0EC0, 0x0EC4), (0x0EC6, 0x0EC6), (0x0EDC, 0x0EDF), (0x0F00, 0x0F00), (0x0F40, 0x0F47), (0x0F49, 0x0F6C),
    (0x0F88, 0x0F8C), (0x1000, 0x102A), (0x103F, 0x103F), (0x1050, 0x1055), (0x105A, 0x105D), (0x1061, 0x1061), (0x1065, 0x1066),
    (0x106E, 0x1070), (0x1075, 0x1081), (0x108E, 0x108E), (0x10A0, 0x10C5), (0x10C7, 0x10C7), (0x10CD, 0x10CD), (0x10D0, 0x10FA),
    (0x10FC, 0x1248), (0x124A, 0x124D), (0x1250, 0x1256), (0x1258, 0x1258), (0x125A, 0x125D), (0x1260, 0x1288), (0x128A, 0x128D),
    (0x1290, 0x12B0), (0x12B2, 0x12B5), (0x12B8, 0x12BE), (0x12C0, 0x12C0), (0x12C2, 0x12C5), (0x12C8, 0x12D6), (0x12D8, 0x1310),
    (0x1312, 0x1315), (0x1318, 0x135A), (0x1380, 0x138F), (0x13A0, 0x13F5), (0x13F8, 0x13FD), (0x1401, 0x166C), (0x166F, 0x167F),
    (0x1681, 0x169A), (0x16A0, 0x16EA), (0x16F1, 0x16F8), (0x1700, 0x170C), (0x170E, 0x1711), (0x1720, 0x1731), (0x1740, 0x1751),
    (0x1760, 0x176C), (0x176E, 0x1770), (0x1780, 0x17B3), (0x17D7, 0x17D7), (0x17DC, 0x17DC), (0x1820, 0x1878), (0x1880, 0x1884),
    (0x1887, 0x18A8), (0x18AA, 0x18AA), (0x18B0, 0x18F5), (0x1900, 0x191E), (0x1950, 0x196D), (0x1970, 0x1974), (0x1980, 0x19AB),
    (0x19B0, 0x19C9), (0x1A00, 0x1A16), (0x1A20, 0x1A54), (0x1AA7, 0x1AA7), (0x1B05, 0x1B33), (0x1B45, 0x1B4B), (0x1B83, 0x1BA0),
    (0x1BAE, 0x1BAF), (0x1BBA, 0x1BE5), (0x1C00, 0x1C23), (0x1C4D, 0x1C4F), (0x1C5A, 0x1C7D), (0x1C80, 0x1C88), (0x1C90, 0x1CBA),
    (0x1CBD, 0x1CBF), (0x1CE9, 0x1CEC), (0x1CEE, 0x1CF3), (0x1CF5, 0x1CF6), (0x1CFA, 0x1CFA), (0x1D00, 0x1DBF), (0x1E00, 0x1F15),
    (0x1F18, 0x1F1D), (0x1F20, 0x1F45), (0x1F48, 0x1F4D), (0x1F50, 0x1F57), (0x1F59, 0x1F59), (0x1F5B, 0x1F5B), (0x1F5D, 0x1F5D),
    (0x1F5F, 0x1F7D), (0x1F80, 0x1FB4), (0x1FB6, 0x1FBC), (0x1FBE, 0x1FBE), (0x1FC2, 0x1FC4), (0x1FC6, 0x1FCC), (0x1FD0, 0x1FD3),
    (0x1FD6, 0x1FDB), (0x1FE0, 0x1FEC), (0x1FF2, 0x1FF4), (0x1FF6, 0x1FFC), (0x2071, 0x2071), (0x207F, 0x207F), (0x2090, 0x209C),
    (0x2102, 0x2102), (0x2107, 0x2107), (0x210A, 0x2113), (0x2115, 0x2115), (0x2119, 0x211D), (0x2124, 0x2124), (0x2126, 0x2126),
    (0x2128, 0x2128), (0x212A, 0x212D), (0x212F, 0x2139), (0x213C, 0x213F), (0x2145, 0x2149), (0x214E, 0x214E), (0x2183, 0x2184),
    (0x2C00, 0x2C2E), (0x2C30, 0x2C5E), (0x2C60, 0x2CE4), (0x2CEB, 0x2CEE), (0x2CF2, 0x2CF3), (0x2D00, 0x2D25), (0x2D27, 0x2D27),
    (0x2D2D, 0x2D2D), (0x2D30, 0x2D67), (0x2D6F, 0x2D6F), (0x2D80, 0x2D96), (0x2DA0, 0x2DA6), (0x2DA8, 0x2DAE), (0x2DB0, 0x2DB6),
    (0x2DB8, 0x2DBE), (0x2DC0, 0x2DC6), (0x2DC8, 0x2DCE), (0x2DD0, 0x2DD6), (0x2DD8, 0x2DDE), (0x2E2F, 0x2E2F), (0x3005, 0x3006),
    (0x3031, 0x3035), (0x303B, 0x303C), (0x3041, 0x3096), (0x309D, 0x309F), (0x30A1, 0x30FA), (0x30FC, 0x30FF), (0x3105, 0x312F),
    (0x3131, 0x318E), (0x31A0, 0x31BF), (0x31F0, 0x31FF), (0x3400, 0x4DBF), (0x4E00, 0x9FFC), (0xA000, 0xA48C), (0xA4D0, 0xA4FD),
    (0xA500, 0xA60C), (0xA610, 0xA61F), (0xA62A, 0xA62B), (0xA640, 0xA66E), (0xA67F, 0xA69D), (0xA6A0, 0xA6E5), (0xA717, 0xA71F),
    (0xA722, 0xA788), (0xA78B, 0xA7BF), (0xA7C2, 0xA7CA), (0xA7F5, 0xA801), (0xA803, 0xA805), (0xA807, 0xA80A), (0xA80C, 0xA822),
    (0xA840, 0xA873), (0xA882, 0xA8B3), (0xA8F2, 0xA8F7), (0xA8FB, 0xA8FB), (0xA8FD, 0xA8FE), (0xA90A, 0xA925), (0xA930, 0xA946),
    (0xA960, 0xA97C), (0xA984, 0xA9B2), (0xA9CF, 0xA9CF), (0xA9E0, 0xA9E4), (0xA9E6, 0xA9EF), (0xA9FA, 0xA9FE), (0xAA00, 0xAA28),
    (0xAA40, 0xAA42), (0xAA44, 0xAA4B), (0xAA60, 0xAA76), (0xAA7A, 0xAA7A), (0xAA7E, 0xAAAF), (0xAAB1, 0xAAB1), (0xAAB5, 0xAAB6),
    (0xAAB9, 0xAABD), (0xAAC0, 0xAAC0), (0xAAC2, 0xAAC2), (0xAADB, 0xAADD), (0xAAE0, 0xAAEA), (0xAAF2, 0xAAF4), (0xAB01, 0xAB06),
    (0xAB09, 0xAB0E), (0xAB11, 0xAB16), (0xAB20, 0xAB26), (0xAB28, 0xAB2E), (0xAB30, 0xAB5A), (0xAB5C, 0xAB69), (0xAB70, 0xABE2),
    (0xAC00, 0xD7A3), (0xD7B0, 0xD7C6), (0xD7CB, 0xD7FB), (0xF900, 0xFA6D), (0xFA70, 0xFAD9), (0xFB00, 0xFB06), (0xFB13, 0xFB17),
    (0xFB1D, 0xFB1D), (0xFB1F, 0xFB28), (0xFB2A, 0xFB36), (0xFB38, 0xFB3C), (0xFB3E, 0xFB3E), (0xFB40, 0xFB41), (0xFB43, 0xFB44),
    (0xFB46, 0xFBB1), (0xFBD3, 0xFD3D), (0xFD50, 0xFD8F), (0xFD92, 0xFDC7), (0xFDF0, 0xFDFB), (0xFE70, 0xFE74), (0xFE76, 0xFEFC),
    (0xFF21, 0xFF3A), (0xFF41, 0xFF5A), (0xFF66, 0xFFBE), (0xFFC2, 0xFFC7), (0xFFCA, 0xFFCF), (0xFFD2, 0xFFD7), (0xFFDA, 0xFFDC),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The grammar of the Javadoc of `Double.valueOf(String)`, the branches the recorded cases do not reach.
    #[test]
    fn a_numeric_string_is_read_as_double_value_of_documents_it() {
        let read = |text| match number_from_text(text) {
            Some(NumRepr::Float(value)) => Some(value),
            _ => None,
        };
        assert_eq!(read("-Infinity"), Some(f64::NEG_INFINITY));
        assert_eq!(read("-0x1.8p1f"), Some(-3.0));
        assert_eq!(read("0X00p4"), Some(0.0));
        assert_eq!(read("2.f"), Some(2.0));
        assert_eq!(read("0x1p-99999999999999999999"), Some(0.0));
        // one rounding, also below the normal range
        assert_eq!(
            read("0xc5c484ddcee511p-1079").map(f64::to_bits),
            Some(0x0006_2e24_26ee_7729)
        );
        assert_eq!(read("0x1p-1074").map(f64::to_bits), Some(1));
        assert_eq!(read("0x1p-1075"), Some(0.0));
        assert_eq!(read("0x1.8p-1075").map(f64::to_bits), Some(1));
        assert_eq!(read("0x0.fffffffffffff8p-1022"), Some(f64::MIN_POSITIVE));
        for refused in ["NaNd", "0x10", "0xp1", "0x1pz", "0x1p+", "1_0", "d", "abc"] {
            assert!(number_from_text(refused).is_none(), "{refused}");
        }
    }
}
