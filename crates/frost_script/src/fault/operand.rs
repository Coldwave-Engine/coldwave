//! The nil an operator was given, read from the line: for arithmetic, a comparison, a
//! concatenation and a length.
//!
//! Luau's message says the operator and the kinds of its sides, not their names:
//! "attempt to perform arithmetic (mul) on number and nil" (one kind alone when both are
//! the same), "attempt to compare nil < number" (`a > b` is compared as `b < a`),
//! "attempt to concatenate string with nil", "attempt to get length of a nil value". So
//! each such operator written on the line is a place the error can be, and the operand
//! written on its nil side is the name. An operand is what stands next to the operator:
//! a name with its dots, indexes and calls (`state.speed`, `t[i].hp`, `get(e, "Hp").now`)
//! or an expression in brackets. An operator is left out when a side cannot be of the
//! kind the message says: a number or a string written out, or a side that an operator
//! binding tighter makes first (in `a + b * c` the `+` is given `b * c`, never `b`). With
//! one place left the answer is sure; with more, the first is given and the rest listed.
//! A nil written out (`nil + 1`) has no name and is not answered.

use super::{is, text, Nil, Tok, Token, KEYWORDS};

/// How tightly an operator binds: Luau's order, the loosest first.
const OR: u8 = 1;
const COMPARE: u8 = 3;
const CONCAT: u8 = 4;
const ADD: u8 = 5;
const MULTIPLY: u8 = 6;
const UNARY: u8 = 7;
const POWER: u8 = 8;

/// What Luau's message says an operator was given.
struct Given<'a> {
    how: &'static str,
    /// Luau's word for an arithmetic operator; `None` for the others.
    word: Option<&'a str>,
    /// The kinds of its left and right sides, as the message orders them.
    kinds: (&'a str, &'a str),
}

/// A kind's name at the start of `text`: `nil`, `number`, `string`, `table`.
fn kind(text: &str) -> &str {
    let end = text.find(|letter: char| !letter.is_ascii_alphabetic()).unwrap_or(text.len());
    &text[..end]
}

fn given(message: &str) -> Option<Given<'_>> {
    if let Some(rest) = message.strip_prefix("attempt to perform arithmetic (") {
        let (word, rest) = rest.split_once(") on ")?;
        let left = kind(rest);
        // One kind alone: both sides are of it.
        let right = rest[left.len()..].strip_prefix(" and ").map_or(left, kind);
        return Some(Given { how: "arithmetic", word: Some(word), kinds: (left, right) });
    }
    if let Some(rest) = message.strip_prefix("attempt to compare ") {
        let left = kind(rest);
        let rest = rest[left.len()..].trim_start();
        let (_, right) = rest.split_once(' ')?;
        return Some(Given {
            how: "compare",
            word: Some(&rest[..rest.find(' ')?]),
            kinds: (left, kind(right)),
        });
    }
    if let Some(rest) = message.strip_prefix("attempt to concatenate ") {
        let left = kind(rest);
        let right = rest[left.len()..].strip_prefix(" with ").map(kind)?;
        return Some(Given { how: "concatenate", word: None, kinds: (left, right) });
    }
    message.starts_with("attempt to get length of a nil value").then_some(Given {
        how: "length",
        word: None,
        kinds: ("nil", "nil"),
    })
}

/// Whether a token can end a value: a name, something written out, a closing bracket.
fn ends_value(token: &Token) -> bool {
    match &token.tok {
        Tok::Name(name) => !KEYWORDS.contains(&name.as_str()) || written_out(token).is_some(),
        Tok::Text(_) => true,
        Tok::Other(other) => {
            other.starts_with(|c: char| c.is_ascii_digit()) || [")", "]", "}"].contains(&other.as_str())
        }
    }
}

/// The kind of a value written out as one token: a number, a string, `true`, `nil`.
fn written_out(token: &Token) -> Option<&'static str> {
    match &token.tok {
        Tok::Name(name) if name == "nil" => Some("nil"),
        Tok::Name(name) if name == "true" || name == "false" => Some("boolean"),
        Tok::Text(_) => Some("string"),
        Tok::Other(other) if other.starts_with(|c: char| c.is_ascii_digit()) => Some("number"),
        _ => None,
    }
}

/// How tightly the operator at token `at` binds as one between two values; `None` when
/// it is no such operator there.
fn binds(tokens: &[Token], at: usize) -> Option<u8> {
    let between = at > 0 && ends_value(&tokens[at - 1]);
    match &tokens[at].tok {
        Tok::Name(name) if name == "or" || name == "and" => Some(OR),
        Tok::Other(other) if between => match other.as_str() {
            "<" | "<=" | ">" | ">=" | "==" | "~=" => Some(COMPARE),
            ".." => Some(CONCAT),
            "+" | "-" => Some(ADD),
            "*" | "/" | "//" | "%" => Some(MULTIPLY),
            "^" => Some(POWER),
            _ => None,
        },
        _ => None,
    }
}

/// The token that opens the bracket closed at `close`, or that closes the one opened at
/// `open` (`forward`).
fn matching(tokens: &[Token], from: usize, forward: bool) -> Option<usize> {
    let (opens, closes) = (["(", "[", "{"], [")", "]", "}"]);
    let mut depth = 0_i32;
    let mut at = from;
    loop {
        if let Tok::Other(other) = &tokens.get(at)?.tok {
            let (deeper, shallower) = if forward { (opens, closes) } else { (closes, opens) };
            depth += i32::from(deeper.contains(&other.as_str()));
            depth -= i32::from(shallower.contains(&other.as_str()));
        }
        if depth == 0 {
            return Some(at);
        }
        at = if forward { at + 1 } else { at.checked_sub(1)? };
    }
}

/// The operand that ends before token `end`: where it begins.
fn before(tokens: &[Token], end: usize) -> Option<usize> {
    let mut at = end;
    loop {
        let last = tokens.get(at.checked_sub(1)?)?;
        match &last.tok {
            Tok::Other(close) if [")", "]", "}"].contains(&close.as_str()) => {
                let open = matching(tokens, at - 1, false)?;
                // What a name or a bracket before it is called or indexed with; else an
                // expression in brackets, or a table written out, of its own.
                let suffix = open > 0
                    && ends_value(&tokens[open - 1])
                    && written_out(&tokens[open - 1]).is_none_or(|kind| kind == "string" && open > 1);
                if !suffix {
                    return Some(open);
                }
                at = open;
            }
            Tok::Name(name) if !KEYWORDS.contains(&name.as_str()) => {
                at -= 1;
                match at.checked_sub(1).map(|dot| &tokens[dot]) {
                    Some(dot) if is(dot, ".") || is(dot, ":") => at -= 1,
                    _ => return Some(at),
                }
            }
            // A string a name is called with (`f "x"`), else one written out.
            Tok::Text(_)
                if at >= 2
                    && matches!(&tokens[at - 2].tok, Tok::Name(name) if !KEYWORDS.contains(&name.as_str())) =>
            {
                at -= 1;
            }
            _ if written_out(last).is_some() => return Some(at - 1),
            _ => return None,
        }
    }
}

/// The operand that begins at token `start`: where it ends (not included). `None` for
/// one that begins with an operator of its own (`-x`, `not x`, `#x`), whose value is
/// never nil.
fn after(tokens: &[Token], start: usize) -> Option<usize> {
    let first = tokens.get(start)?;
    let mut at = match &first.tok {
        _ if written_out(first).is_some() => return Some(start + 1),
        Tok::Name(name) if !KEYWORDS.contains(&name.as_str()) => start + 1,
        Tok::Other(open) if open == "(" => matching(tokens, start, true)? + 1,
        Tok::Other(open) if open == "{" => return Some(matching(tokens, start, true)? + 1),
        _ => return None,
    };
    loop {
        match tokens.get(at).map(|token| &token.tok) {
            Some(Tok::Other(dot))
                if (dot == "." || dot == ":")
                    && matches!(tokens.get(at + 1).map(|token| &token.tok), Some(Tok::Name(_))) =>
            {
                at += 2;
            }
            Some(Tok::Other(open)) if ["(", "[", "{"].contains(&open.as_str()) => {
                at = matching(tokens, at, true)? + 1;
            }
            Some(Tok::Text(_)) => at += 1,
            _ => return Some(at),
        }
    }
}

/// The kind of an operand written out, when it is: tokens `from` to `to`.
fn kind_written(tokens: &[Token], from: usize, to: usize) -> Option<&'static str> {
    match to - from {
        1 => written_out(&tokens[from]),
        _ if is(&tokens[from], "{") => Some("table"),
        _ => None,
    }
}

/// The nil an operator of `line` was given, by `message`, with its column: `None` when
/// the message is not of an operator given a nil, or the line has no such place.
pub(super) fn nil(line: &str, tokens: &[Token], message: &str) -> Option<(u32, Nil)> {
    let given = given(message)?;
    if given.kinds.0 != "nil" && given.kinds.1 != "nil" {
        return None;
    }
    // Each name that can be the nil, with its column and the operator as written.
    let mut found: Vec<(u32, String, String)> = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        let Tok::Other(written) = &token.tok else { continue };
        let between = binds(tokens, at);
        // The operator is this one, with the tightness it binds its sides with; a
        // comparison written `>` is made the other way round.
        let (tight, swapped) = match (given.how, given.word, written.as_str(), between) {
            ("arithmetic", Some("unm"), "-", None) | ("length", _, "#", _) => (UNARY, false),
            ("arithmetic", Some(word), op, Some(tight))
                if [
                    ("add", "+"),
                    ("sub", "-"),
                    ("mul", "*"),
                    ("div", "/"),
                    ("idiv", "//"),
                    ("mod", "%"),
                    ("pow", "^"),
                ]
                .contains(&(word, op)) =>
            {
                (tight, false)
            }
            ("compare", Some(word), op, Some(tight)) if word == op => (tight, false),
            ("compare", Some("<"), ">", Some(tight)) | ("compare", Some("<="), ">=", Some(tight)) => {
                (tight, true)
            }
            ("concatenate", _, "..", Some(tight)) => (tight, false),
            _ => continue,
        };
        // `a += b`: the right side is all that follows the `=`.
        let assigned = tight != UNARY && tokens.get(at + 1).is_some_and(|next| is(next, "="));
        let right = at + 1 + usize::from(assigned);
        let sides = [
            // The left side: not for an operator of one side.
            (tight != UNARY).then(|| before(tokens, at).map(|from| (from, at))).flatten().filter(
                |(from, _)| {
                    // Not when an operator before it takes it first: one binding tighter, or
                    // as tight where the first of two is made first; or one of one side.
                    let Some(prior) = from.checked_sub(1) else { return true };
                    let one_side = (is(&tokens[prior], "-") && binds(tokens, prior).is_none())
                        || is(&tokens[prior], "#")
                        || matches!(&tokens[prior].tok, Tok::Name(name) if name == "not");
                    let right_first = tight == CONCAT || tight == POWER;
                    match binds(tokens, prior) {
                        _ if one_side => tight == POWER,
                        Some(other) => other < tight || (other == tight && right_first),
                        None => true,
                    }
                },
            ),
            after(tokens, right).map(|to| (right, to)).filter(|(_, to)| {
                // Not when an operator after it takes it first.
                let right_first = tight == CONCAT || tight == POWER;
                match tokens.get(*to).and_then(|_| binds(tokens, *to)) {
                    _ if tight == UNARY => tokens.get(*to).and_then(|_| binds(tokens, *to)) != Some(POWER),
                    Some(_) if assigned => false,
                    Some(other) => other < tight || (other == tight && !right_first),
                    None => true,
                }
            }),
        ];
        let kinds = match (tight == UNARY, swapped) {
            (true, _) => [None, Some("nil")],
            (false, false) => [Some(given.kinds.0), Some(given.kinds.1)],
            (false, true) => [Some(given.kinds.1), Some(given.kinds.0)],
        };
        // Every side there must be able to be of its kind; a side that is not there (it
        // is another operator's) only cannot be the nil.
        let fits = sides.iter().zip(kinds).all(|(side, kind)| match (side, kind) {
            (Some((from, to)), Some(kind)) => {
                kind_written(tokens, *from, *to).is_none_or(|written| written == kind)
            }
            _ => true,
        });
        if !fits {
            continue;
        }
        let op = match given.how {
            "arithmetic" => given.word.unwrap_or_default().to_owned(),
            _ => written.clone(),
        };
        for (side, kind) in sides.iter().zip(kinds) {
            if let (Some((from, to)), Some("nil")) = (side, kind) {
                if kind_written(tokens, *from, *to).is_none() {
                    found.push((tokens[*from].column, text(line, tokens, *from, *to), op.clone()));
                }
            }
        }
    }
    let (column, name, op) = found.first()?.clone();
    let mut also: Vec<String> =
        found[1..].iter().map(|(_, other, _)| other.clone()).filter(|other| *other != name).collect();
    also.dedup();
    let nil = Nil { name, how: given.how, key: None, op: Some(op), also, since: None, last_written: None };
    Some((column, nil))
}
