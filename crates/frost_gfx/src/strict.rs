//! Operators that WGSL gives no order between, which a browser refuses side by side and naga,
//! our native compiler, takes: a game's shader that has them draws natively and is nothing in a
//! browser. [`refused`] finds the first two in a module, for `frost check` and every native load
//! to refuse them at the maker's own line (`naga_says` in `checked.rs`).
//!
//! The rules are the grammar's of <https://www.w3.org/TR/WGSL/#operator-precedence-associativity>.
//! In one expression, brackets counted as one value:
//! - `&`, `|` and `^` stand with nothing but themselves;
//! - `&&` and `||` do not stand together;
//! - a side of `<<` or `>>` holds no other operator;
//! - `<`, `<=`, `>`, `>=`, `==` and `!=` do not follow one another.
//!
//! It reads words, not expressions: naga has parsed the module before it. `strict/cases.tsv` is
//! what it must say, and `web/refused.rs` in `frost_cli`'s tests holds Chrome to the same table.

use crate::words::{words, Word};

/// Which of `words` are the `<` and `>` round a template's list (`vec3<f32>`), by the
/// specification's own way of telling them from comparisons (its section 3.9).
fn templates(words: &[Word<'_>]) -> Vec<bool> {
    let mut marked = vec![false; words.len()];
    // The `<` that may open a list, and how many brackets each stands in.
    let mut pending: Vec<(usize, usize)> = Vec::new();
    let (mut depth, mut at) = (0usize, 0);
    let beside = |at: usize, sign: &str| {
        words.get(at + 1).is_some_and(|next| next.text == sign && next.at == words[at].at + 1)
    };
    while at < words.len() {
        let text = words[at].text;
        let close = |pending: &mut Vec<(usize, usize)>, depth: usize| {
            while pending.pop_if(|(_, open)| *open >= depth).is_some() {}
        };
        match text {
            ">" => match pending.pop_if(|(_, open)| *open == depth) {
                Some((open, _)) => (marked[open], marked[at]) = (true, true),
                None => at += usize::from(beside(at, "=")),
            },
            "(" | "[" => depth += 1,
            ")" | "]" => {
                close(&mut pending, depth);
                depth = depth.saturating_sub(1);
            }
            "!" => at += usize::from(beside(at, "=")),
            "=" if beside(at, "=") => at += 1,
            "=" | ";" | "{" | ":" => {
                pending.clear();
                depth = 0;
            }
            "&" | "|" if beside(at, text) => {
                close(&mut pending, depth);
                at += 1;
            }
            _ if a_name(text) && words.get(at + 1).is_some_and(|next| next.text == "<") => {
                at += 1;
                if beside(at, "<") || beside(at, "=") {
                    at += 1;
                } else {
                    pending.push((at, depth));
                }
            }
            _ => {}
        }
        at += 1;
    }
    marked
}

fn a_name(text: &str) -> bool {
    text.starts_with(|first: char| first == '_' || first.is_alphabetic())
}

/// The signs of more than one letter, the longest first: those that end an expression, then
/// those that stand in one.
const LONG: [&str; 21] = [
    "<<=", ">>=", "->", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<", ">>", "<=", ">=",
    "==", "!=", "&&", "||",
];

/// How tightly naga has an operator hold its sides, from the loosest; `None` for what is none.
fn holds(sign: &str) -> Option<u8> {
    Some(match sign {
        "||" => 0,
        "&&" => 1,
        "|" => 2,
        "^" => 3,
        "&" => 4,
        "==" | "!=" => 5,
        "<" | ">" | "<=" | ">=" => 6,
        "<<" | ">>" => 7,
        "+" | "-" => 8,
        "*" | "/" | "%" => 9,
        _ => return None,
    })
}

/// Whether WGSL lets `first` and `then` stand in one expression without brackets.
fn stand((first, a): (&str, u8), (then, b): (&str, u8)) -> bool {
    let among = |from: u8, to: u8| [a, b].map(|n| (from..=to).contains(&n));
    match (among(0, 1), among(2, 4), among(5, 6), among(7, 7)) {
        (_, [true, _] | [_, true], ..) | ([true, true], ..) => first == then,
        (.., [true, true], _) => false,
        (.., shift) => !(shift[0] && b >= 7 || shift[1] && a >= 7),
    }
}

/// The first two operators of `signs`, one expression's in their order, that may not stand
/// together: what is wrong and how to write it, and where the first of the two is.
fn mixed(signs: &[(&str, u8, usize)]) -> Option<(String, usize)> {
    for (at, &(then, b, _)) in signs.iter().enumerate() {
        // Back over what holds tighter than both: it is within one of their sides.
        let mut least = u8::MAX;
        for &(first, a, place) in signs[..at].iter().rev() {
            if least > a.max(b) && !stand((first, a), (then, b)) {
                let write = match a >= b {
                    true => format!("(a {first} b) {then} c"),
                    false => format!("a {first} (b {then} c)"),
                };
                let said = format!(
                    "WGSL gives `{first}` and `{then}` no order, and a browser refuses the shader: \
                     put brackets round one of them (it is read here as `{write}`)"
                );
                return Some((said, place));
            }
            least = least.min(a);
        }
    }
    None
}

/// The first two operators of the module `wgsl` that WGSL does not let stand together
/// without brackets: what is wrong and how to write it, and the byte the first is at.
pub(crate) fn refused(wgsl: &str) -> Option<(String, usize)> {
    let words = words(wgsl);
    let marked = templates(&words);
    // The operators so far of each expression open: one a bracket or a template's list.
    let mut open: Vec<Vec<(&str, u8, usize)>> = vec![Vec::new()];
    // Whether the last word ended a value: the sign after it stands between two, and one
    // after anything else (`-a`, `*p`, `&v`) belongs to the value it begins.
    let (mut value, mut at) = (false, 0);
    while at < words.len() {
        let Word { text, at: place } = words[at];
        let mut sign = text;
        if !marked[at] {
            let long = LONG.iter().find(|long| wgsl[place..].starts_with(**long));
            // Not over a template's `>`: `vec2<f32>=` is two signs.
            let long = long.filter(|long| !marked[at..words.len().min(at + long.len())].contains(&true));
            sign = long.copied().unwrap_or(sign);
        }
        at += if sign.len() > text.len() { sign.len() } else { 1 };
        match sign {
            "(" | "[" => {
                open.push(Vec::new());
                value = false;
            }
            "<" if marked[at - 1] => {
                open.push(Vec::new());
                value = false;
            }
            ")" | "]" | ">" if sign != ">" || marked[at - 1] => {
                let signs = open.pop().unwrap_or_default();
                if let Some(found) = mixed(&signs) {
                    return Some(found);
                }
                if open.is_empty() {
                    open.push(Vec::new());
                }
                value = true;
            }
            "." | "++" | "--" => {}
            "!" | "~" => value = false,
            _ => match holds(sign) {
                Some(tight) => {
                    if value {
                        open.last_mut()?.push((sign, tight, place));
                    }
                    value = false;
                }
                None if a_name(sign)
                    || sign.starts_with(|first: char| first.is_ascii_digit() || first == '.') =>
                {
                    value = !matches!(sign, "return" | "if" | "while" | "switch" | "case" | "else");
                }
                // `,`, `;`, `{`, `=` and their like: the expression before it is whole.
                None => {
                    if let Some(found) = mixed(&std::mem::take(open.last_mut()?)) {
                        return Some(found);
                    }
                    value = false;
                }
            },
        }
    }
    None
}

/// What WGSL has and WebGL2 has not, each refused by Chrome's WebGL2 in a material that its
/// WebGPU draws. Not all there is (`unpack4xU8` is another): the rest is found when a pipeline is built
/// (`gfx/modules.rs`), and this only says it earlier, with its line.
const NOT_IN_WEBGL2: [&str; 13] = [
    "countOneBits",
    "countTrailingZeros",
    "extractBits",
    "firstLeadingBit",
    "firstTrailingBit",
    "insertBits",
    "ldexp",
    "pack4x8unorm",
    "reverseBits",
    "texture_cube_array",
    "textureGather",
    "textureNumLevels",
    "texture_depth_cube_array",
];

/// The first word of `wgsl`, a game's own text, that WebGL2 has not, and its line there.
pub(crate) fn not_in_webgl2(wgsl: &str) -> Option<(&'static str, usize)> {
    // The page asks this of each pipeline's text: the words are read when one may be there.
    if !NOT_IN_WEBGL2.iter().any(|lacked| wgsl.contains(lacked)) {
        return None;
    }
    words(wgsl).into_iter().find_map(|word| {
        let lacked = NOT_IN_WEBGL2.into_iter().find(|lacked| *lacked == word.text)?;
        Some((lacked, wgsl[..word.at].matches('\n').count() + 1))
    })
}

#[cfg(test)]
#[path = "strict/tests.rs"]
mod tests;
