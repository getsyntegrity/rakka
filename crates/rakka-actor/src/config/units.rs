// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/util/Helpers.scala and actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala (Apache-2.0).
//! Durations (`5 s`, `10ms`) and memory sizes (`128 KiB`, `1 MB`).

use super::exact_decimal;
use super::model::NumRepr;
use crate::actor::jstring::decimal_digit_value;
use crate::util::TimeUnit;

/// Splits `"<number> <unit>"`: the unit is the trailing run of ASCII letters.
fn split_unit(input: &str) -> (&str, &str) {
    let trimmed = input.trim();
    let unit_len = trimmed
        .chars()
        .rev()
        .take_while(char::is_ascii_alphabetic)
        .count();
    let (num, unit) = trimmed.split_at(trimmed.len() - unit_len);
    (num.trim(), unit)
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

/// The number of a duration: `[+-]?[0-9]+` is a `long` (`Long.parseLong`), anything else must be a Java double literal.
enum DurationNumber {
    Whole(i64),
    Fractional(f64),
}

fn duration_number(text: &str) -> Option<DurationNumber> {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if !unsigned.is_empty() && unsigned.bytes().all(|b| b.is_ascii_digit()) {
        return text.parse().ok().map(DurationNumber::Whole);
    }
    java_double(text).map(DurationNumber::Fractional)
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

/// A size given as a number: it cannot be negative.
pub(crate) fn non_negative_size(bytes: i64) -> Result<i64, String> {
    if bytes < 0 {
        return Err(negative_size(&bytes.unsigned_abs().to_string()));
    }
    Ok(bytes)
}

fn negative_size(magnitude: &str) -> String {
    format!("Attempt to construct memory size with negative number: -{magnitude}")
}

/// `config.getBytes(path)` on the text of a value that is not a number by itself; `Err` is the message after `Invalid value at '<path>': `.
pub(crate) fn parse_size(input: &str) -> Result<i64, String> {
    let (num, unit_text) = split_unit(input);
    if num.is_empty() {
        return Err(format!("No number in size-in-bytes value '{input}'"));
    }
    let mult = size_multiplier(unit_text).ok_or_else(|| {
        format!("Could not parse size-in-bytes unit '{unit_text}' ({SIZE_UNITS_HINT})")
    })?;
    let (negative, bytes) = exact_decimal::scaled_product(&with_ascii_digits(num), mult)
        .ok_or_else(|| format!("Could not parse size-in-bytes number '{num}'"))?;
    let exact = bytes.to_decimal_string();
    if negative && !bytes.is_zero() {
        return Err(negative_size(&exact));
    }
    exact
        .parse::<i64>()
        .map_err(|_| format!("size-in-bytes value is out of range for a 64-bit long: '{exact}'"))
}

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
