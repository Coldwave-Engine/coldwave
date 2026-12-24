//! A shader's text as its words: what `strict.rs` holds to the grammar, and `impostor.rs` looks
//! through for what a far place has not.

/// A word of WGSL (a name, a number, or one sign), and where it begins.
pub(crate) struct Word<'a> {
    pub(crate) text: &'a str,
    pub(crate) at: usize,
}

/// The words of `wgsl`, its comments (`/* */` nest) and spaces left out.
pub(crate) fn words(wgsl: &str) -> Vec<Word<'_>> {
    let bytes = wgsl.as_bytes();
    let named = |byte: u8| byte == b'_' || byte.is_ascii_alphanumeric() || !byte.is_ascii();
    let (mut found, mut at) = (Vec::new(), 0);
    while at < bytes.len() {
        let (from, next) = (at, bytes.get(at + 1).copied().unwrap_or(0));
        let number = bytes[at].is_ascii_digit() || bytes[at] == b'.' && next.is_ascii_digit();
        at += 1;
        if bytes[from].is_ascii_whitespace() {
            continue;
        } else if bytes[from] == b'/' && next == b'/' {
            at = wgsl[from..].find('\n').map_or(bytes.len(), |end| from + end);
            continue;
        } else if bytes[from] == b'/' && next == b'*' {
            let mut depth = 0;
            at = from;
            while at < bytes.len() {
                let step = match &bytes[at..bytes.len().min(at + 2)] {
                    b"/*" => 1,
                    b"*/" => -1,
                    _ => 0,
                };
                depth += step;
                at += if step == 0 { 1 } else { 2 };
                if depth == 0 {
                    break;
                }
            }
            continue;
        } else if number {
            // `1.5e-3`, `0x1p+4`: the sign after an exponent is the number's.
            let hex = bytes[from] == b'0' && next | 32 == b'x';
            while bytes.get(at).is_some_and(|byte| {
                let after = bytes[at - 1] | 32 == if hex { b'p' } else { b'e' };
                named(*byte) || *byte == b'.' || after && matches!(byte, b'+' | b'-')
            }) {
                at += 1;
            }
        } else if named(bytes[from]) {
            while bytes.get(at).is_some_and(|byte| named(*byte)) {
                at += 1;
            }
        }
        found.push(Word { text: &wgsl[from..at], at: from });
    }
    found
}
