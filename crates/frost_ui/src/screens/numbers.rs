//! Numbers and text as JavaScript makes them (the guide's "Numbers and text"): `String`,
//! `toFixed`, `Math.round`, `Number`, `parseFloat` and `parseInt` (the screens' `R.str`,
//! `R.fixed`, `R.round`, `R.num`, `R.float`, `R.int`), each a correctly rounded or exact
//! operation, with one rule of the screens' own: a text that is no number reads as 0, never
//! NaN. `frost_remote`'s `tests/screens_numbers.rs` holds them to what node answers
//! (`tests/screens_numbers/table.tsv`).

/// `String(n)`: JavaScript's text of a number.
pub fn text(value: f64) -> String {
    let mut out = String::new();
    text_into(&mut out, value);
    out
}

/// `String(n)`, written at the end of `out`, with nothing else made: the shortest digits
/// that read back as the number, the nearest of them to it, as JavaScript chooses them.
/// `{:e}` with no precision is that choice (the least double, 5e-324, is "5e-324" in both),
/// written where the text goes, read back and written again in JavaScript's form.
pub fn text_into(out: &mut String, value: f64) {
    use std::fmt::Write as _;
    if value.is_nan() {
        return out.push_str("NaN");
    }
    if value.is_infinite() {
        return out.push_str(if value > 0.0 { "Infinity" } else { "-Infinity" });
    }
    if value == 0.0 {
        return out.push('0');
    }
    if value < 0.0 {
        out.push('-');
    }
    let start = out.len();
    let _ = write!(out, "{:e}", value.abs());
    let (mut digits, mut n) = ([0u8; 24], 0);
    let (mantissa, exponent) = out[start..].split_once('e').expect("an exponent");
    for b in mantissa.bytes().filter(u8::is_ascii_digit) {
        digits[n] = b;
        n += 1;
    }
    let e: i32 = exponent.parse().expect("a whole exponent");
    out.truncate(start);
    while n > 1 && digits[n - 1] == b'0' {
        n -= 1;
    }
    let put = |out: &mut String, part: &[u8]| part.iter().for_each(|b| out.push(char::from(*b)));
    let zeros = |out: &mut String, k: i32| (0..k).for_each(|_| out.push('0'));
    let (m, n) = (&digits[..n], n as i32);
    if e >= 21 || e <= -7 {
        put(out, &m[..1]);
        if n > 1 {
            out.push('.');
            put(out, &m[1..]);
        }
        let _ = write!(out, "e{}{}", if e >= 0 { "+" } else { "-" }, e.abs());
    } else if e >= n - 1 {
        put(out, m);
        zeros(out, e - n + 1);
    } else if e >= 0 {
        let at = (e + 1) as usize;
        put(out, &m[..at]);
        out.push('.');
        put(out, &m[at..]);
    } else {
        out.push_str("0.");
        zeros(out, -e - 1);
        put(out, m);
    }
}

/// `Math.round`: the nearest whole number, a half up.
pub fn round(value: f64) -> f64 {
    let down = value.floor();
    if value - down >= 0.5 {
        down + 1.0
    } else {
        down
    }
}

/// `10 ^ -places`: exact text read back, never `pow`, which a C library may round its own way.
fn step(places: usize) -> f64 {
    format!("1e-{places}").parse().unwrap_or(0.0)
}

/// `n.toFixed(places)`: the nearest, a tie away from zero, -0 as 0, from 1e21 as `String`.
pub fn fixed(value: f64, places: usize) -> String {
    let value = if value == 0.0 { 0.0 } else { value };
    if value.abs() >= 1e21 || value.is_nan() {
        return text(value);
    }
    let exact = format!("{:.*}", places + 40, value.abs());
    let cut = exact.find('.').map_or(exact.len(), |dot| dot + 1 + places);
    let after = &exact[cut.min(exact.len())..];
    let tie = after.starts_with('5') && after[1..].bytes().all(|b| b == b'0');
    if tie {
        let up = value.abs() + step(places) / 2.0;
        let sign = if value < 0.0 { "-" } else { "" };
        return format!("{sign}{up:.places$}");
    }
    format!("{value:.places$}")
}

/// Lua's `%s`: what C's `isspace` takes in the C locale.
fn space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

fn trimmed(text: &str) -> &str {
    text.trim_matches(space)
}

/// The sign written first (`-`, `+` or none) and the rest.
fn signed(text: &str) -> (&str, &str) {
    match text.as_bytes().first() {
        Some(b'-' | b'+') => text.split_at(1),
        _ => ("", text),
    }
}

/// How many ASCII digits `bytes` starts with.
fn run(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|b| b.is_ascii_digit()).count()
}

/// The longest decimal number at the start of `text` (four patterns, in
/// their order), or none.
fn decimal(text: &str) -> Option<&str> {
    let b = text.as_bytes();
    let sign = usize::from(matches!(b.first(), Some(b'-' | b'+')));
    let exponent = |at: usize| -> Option<usize> {
        if !matches!(b.get(at), Some(b'e' | b'E')) {
            return None;
        }
        let at = at + 1 + usize::from(matches!(b.get(at + 1), Some(b'-' | b'+')));
        let n = run(&b[at.min(b.len())..]);
        (n > 0).then_some(at + n)
    };
    // `[-+]?%d+%.?%d*`, then `[eE][-+]?%d+` after it or not.
    let whole = run(&b[sign..]);
    if whole > 0 {
        let mut at = sign + whole;
        if b.get(at) == Some(&b'.') {
            at += 1;
        }
        at += run(&b[at..]);
        return Some(&text[..exponent(at).unwrap_or(at)]);
    }
    // `[-+]?%.%d+`, then `[eE][-+]?%d+` after it or not.
    if b.get(sign) == Some(&b'.') {
        let n = run(&b[sign + 1..]);
        if n > 0 {
            let at = sign + 1 + n;
            return Some(&text[..exponent(at).unwrap_or(at)]);
        }
    }
    None
}

/// A decimal as `decimal` finds it, correctly rounded.
fn read(text: &str) -> f64 {
    text.parse().unwrap_or(0.0)
}

/// The whole number `digits` writes in base 2 to the power `bits` (2, 8 or 16) after a
/// prefix, as JavaScript's `Number` reads it: digits of the base and nothing else (else
/// none), rounded to the nearest double, a tie to the even one, past the largest to
/// Infinity.
fn whole(digits: &str, bits: u32) -> Option<f64> {
    let base = 1 << bits;
    let mut ones = Vec::new();
    for c in digits.chars() {
        let d = c.to_digit(base)?;
        for at in (0..bits).rev() {
            ones.push(d >> at & 1 == 1);
        }
    }
    if ones.is_empty() {
        return None;
    }
    let first = ones.iter().position(|one| *one).unwrap_or(ones.len());
    let ones = &ones[first..];
    // The first 53 bits, then the rounding: up past a half, or at a half to the even one.
    let kept = ones.len().min(53);
    let mut n: u64 = ones[..kept].iter().fold(0, |n, one| n << 1 | u64::from(*one));
    let rest = &ones[kept..];
    let half = rest.first().copied().unwrap_or(false);
    let past = rest.iter().skip(1).any(|one| *one);
    if half && (past || n & 1 == 1) {
        n += 1;
    }
    let shift = i32::try_from(rest.len()).unwrap_or(i32::MAX);
    Some(if shift > 1100 { f64::INFINITY } else { n as f64 * 2f64.powi(shift) })
}

/// `Number(text)`: spaces trimmed, empty 0, a whole decimal (or `0x`, `0o`, `0b`) number
/// as written, `Infinity` with a sign; anything else 0.
pub fn num(text: &str) -> f64 {
    let text = trimmed(text);
    if text.is_empty() {
        return 0.0;
    }
    let (sign, bare) = signed(text);
    if bare == "Infinity" {
        return if sign == "-" { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    if sign.is_empty() {
        for (prefix, bits) in [("0x", 4), ("0X", 4), ("0o", 3), ("0O", 3), ("0b", 1), ("0B", 1)] {
            if let Some(rest) = text.strip_prefix(prefix) {
                return whole(rest, bits).unwrap_or(0.0);
            }
        }
    }
    match decimal(text) {
        Some(found) if found == text => read(found),
        _ => 0.0,
    }
}

/// `parseFloat(text)`: the decimal the text starts with after spaces, `Infinity` with a
/// sign; none 0.
pub fn float(text: &str) -> f64 {
    let text = trimmed(text);
    let (sign, bare) = signed(text);
    if bare.starts_with("Infinity") {
        return if sign == "-" { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    decimal(text).map_or(0.0, read)
}

/// `parseInt(text, radix)`: the whole number the text starts with in the radix (10, or 16
/// after `0x` when none is given), cut at the first other character; none 0.
pub fn int(text: &str, radix: Option<u32>) -> f64 {
    let text = trimmed(text);
    let (sign, mut bare) = signed(text);
    let mut radix = radix.unwrap_or(0);
    if (radix == 0 || radix == 16) && (bare.starts_with("0x") || bare.starts_with("0X")) {
        bare = &bare[2..];
        radix = 16;
    }
    if radix == 0 {
        radix = 10;
    }
    let (mut n, mut any) = (0.0f64, false);
    for c in bare.chars() {
        let Some(d) = c.to_ascii_lowercase().to_digit(36).filter(|d| *d < radix) else { break };
        n = n * f64::from(radix) + f64::from(d);
        any = true;
    }
    if !any {
        return 0.0;
    }
    if sign == "-" {
        -n
    } else {
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_text_as_the_guide_says() {
        for (got, want) in [
            (text(num("")), "0"),
            (text(num(" 12 ")), "12"),
            (text(num("0x1f")), "31"),
            (text(num("1e3")), "1000"),
            (text(num("-Infinity")), "-Infinity"),
            (text(num("3") - 1.0), "2"),
            (text(float("3.5kg")), "3.5"),
            (text(float("  .5")), "0.5"),
            (text(float("x")), "0"),
            (text(int("42.9", None)), "42"),
            (text(int("-0x1A", None)), "-26"),
            (text(int("ff", Some(16))), "255"),
            (text(int("12", Some(2))), "1"),
            (text(int("", None)), "0"),
            (text(1e21), "1e+21"),
            (text(1e-7), "1e-7"),
            (text(0.000001), "0.000001"),
            (text(123.456), "123.456"),
            (text(-0.0), "0"),
            (text(0.1 + 0.2), "0.30000000000000004"),
            (text(1.5e300), "1.5e+300"),
            (text(-7.0 % 3.0), "-1"),
            (fixed(2.5, 0), "3"),
            (fixed(0.125, 2), "0.13"),
            (fixed(1.005, 2), "1.00"),
            (fixed(-2.5, 0), "-3"),
            (fixed(-0.0, 2), "0.00"),
            (text(round(-2.5)), "-2"),
            (text(round(0.49999999999999994)), "0"),
        ] {
            assert_eq!(got, want);
        }
    }
}
