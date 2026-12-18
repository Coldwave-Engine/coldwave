//! Where on its line a script failed, and for a nil that was indexed, called or given to
//! an operator (arithmetic, a comparison, `..`, `#`), the name that was nil, read from
//! the line's text and Luau's message.
//!
//! Luau keeps a line for each instruction and no column, and its message names no
//! variable: "attempt to index nil with 'hp'", "attempt to call a nil value". So the
//! line is read: each place on it that indexes with that key (`.hp`, `:hp`, `["hp"]`)
//! or calls something is a place the error can be, and the expression before it is the
//! name that was nil. When the line has one such place the answer is sure; with more,
//! the first is given and the rest are listed in `also`. A call whose callee is a
//! global the scripts have (`print`, `math.floor`, `get`) is not taken for the nil one.
//!
//! For an operator the message says the kinds of its two sides ("attempt to perform
//! arithmetic (mul) on number and nil", "attempt to compare nil < number", "attempt to
//! concatenate string with nil"), so which side was nil is known, and the operand
//! written on that side of each such operator of the line is a name it can be (`operand.rs`).
//! Columns count from 1 in UTF-16 code units, as `syntax` counts them.

mod operand;

/// Where on its line an error was raised, and what was nil when that is why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// The column (from 1, UTF-16 code units) where the failing expression begins: the
    /// name that was nil, the call to `error` or `assert`, else the line's first code.
    pub column: u32,
    /// What was nil, for an error that indexed or called a nil, or gave one to an operator.
    pub nil: Option<Nil>,
}

/// A nil that was indexed, called or given to an operator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nil {
    /// The expression that was nil, as written: `state.boss`, `t.go`, `t:go`.
    pub name: String,
    /// `"index"` or `"call"`; for an operator `"arithmetic"`, `"compare"`,
    /// `"concatenate"` or `"length"`.
    pub how: &'static str,
    /// The key it was indexed with, when the message names one.
    pub key: Option<String>,
    /// The operator it was given to: for arithmetic Luau's word for it (`add`, `sub`,
    /// `mul`, `div`, `idiv`, `mod`, `pow`, `unm`), for a comparison the operator as
    /// written (`<`, `<=`, `>`, `>=`), `..` or `#`. `None` for an index or a call.
    pub op: Option<String>,
    /// Other expressions on the line it may have been, when there are more than one.
    pub also: Vec<String>,
    /// The step from which it has been nil, when the program that runs the scripts can
    /// know it: for a field of `state`, which the world keeps each step, played again
    /// on the recording. `None` here: the host knows no steps.
    pub since: Option<u64>,
    /// The line that last wrote it, when that program can know it too: the line of the
    /// step `since` that left the field of `state` nil. `None` here.
    pub last_written: Option<Wrote>,
}

/// A line that wrote a value, and the step it ran in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrote {
    /// The file of the line: a script's name or a library's.
    pub file: String,
    /// The line, from 1.
    pub line: u32,
    /// The step it ran in.
    pub step: u64,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Name(String),
    Text(String),
    Other(String),
}

/// One token: what it is, where its bytes are, and its column.
struct Token {
    tok: Tok,
    start: usize,
    end: usize,
    column: u32,
}

const KEYWORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil",
    "not", "or", "repeat", "return", "then", "true", "until", "while", "continue",
];

fn tokens(line: &str) -> Vec<Token> {
    let mut found = Vec::new();
    let bytes = line.as_bytes();
    let column = |at: usize| line[..at].encode_utf16().count() as u32 + 1;
    let mut at = 0;
    while at < bytes.len() {
        let letter = bytes[at];
        let start = at;
        let tok = if letter.is_ascii_whitespace() {
            at += 1;
            continue;
        } else if line[at..].starts_with("--") {
            break;
        } else if letter.is_ascii_alphabetic() || letter == b'_' {
            while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                at += 1;
            }
            Tok::Name(line[start..at].to_owned())
        } else if letter.is_ascii_digit() {
            while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'.') {
                at += 1;
            }
            Tok::Other(line[start..at].to_owned())
        } else if letter == b'"' || letter == b'\'' || letter == b'`' {
            at += 1;
            while at < bytes.len() && bytes[at] != letter {
                at += if bytes[at] == b'\\' { 2 } else { 1 };
            }
            at = (at + 1).min(bytes.len());
            Tok::Text(line[start + 1..at.saturating_sub(1).max(start + 1)].to_owned())
        } else {
            // `..` is not two dots, nor `::` two colons.
            let long = ["...", "..", "::", "==", "~=", "<=", ">=", "//", "->"];
            let length = long.iter().find(|long| line[at..].starts_with(**long)).map(|long| long.len());
            at += length.unwrap_or_else(|| line[at..].chars().next().map_or(1, char::len_utf8));
            Tok::Other(line[start..at].to_owned())
        };
        found.push(Token { tok, start, end: at, column: column(start) });
    }
    found
}

fn is(token: &Token, text: &str) -> bool {
    matches!(&token.tok, Tok::Other(other) if other == text)
}

/// A place on the line where something is indexed or called: the expression before it
/// (from token `from` to token `to`, not included), and what is done there.
struct Place {
    from: usize,
    to: usize,
    how: &'static str,
    key: Option<String>,
}

/// Every place on the line where an expression is indexed or called.
fn places(tokens: &[Token]) -> Vec<Place> {
    let mut found = Vec::new();
    // The token where the expression that ends here begins, at each depth of brackets.
    let mut chains: Vec<Option<usize>> = vec![None];
    let mut opened: Vec<(Option<usize>, usize)> = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        let before = at.checked_sub(1).map(|before| &tokens[before]);
        let after_dot = before.is_some_and(|before| is(before, ".") || is(before, ":"));
        let chain = *chains.last().unwrap_or(&None);
        match &token.tok {
            Tok::Name(name) if after_dot => {
                if let (Some(from), Some(dot)) = (chain, before) {
                    let how = if is(dot, ":") { "call" } else { "index" };
                    found.push(Place { from, to: at - 1, how, key: Some(name.clone()) });
                }
            }
            Tok::Name(name) if !KEYWORDS.contains(&name.as_str()) => {
                *chains.last_mut().unwrap_or(&mut None) = Some(at);
            }
            Tok::Other(open) if open == "(" || open == "[" || open == "{" => {
                // A suffix of the expression before it, or the start of one.
                let ends = before.is_some_and(|before| {
                    matches!(&before.tok, Tok::Name(name) if !KEYWORDS.contains(&name.as_str()))
                        || is(before, ")")
                        || is(before, "]")
                        || (matches!(before.tok, Tok::Text(_)) && chain.is_some())
                });
                let owner = if ends { chain } else { None };
                if let Some(from) = owner {
                    let key = match (open.as_str(), tokens.get(at + 1)) {
                        ("[", Some(Token { tok: Tok::Text(key), .. })) => Some(key.clone()),
                        _ => None,
                    };
                    let how = if open == "[" { "index" } else { "call" };
                    found.push(Place { from, to: at, how, key });
                }
                opened.push((owner.or((open == "(").then_some(at)), at));
                chains.push(None);
            }
            Tok::Other(close) if close == ")" || close == "]" || close == "}" => {
                chains.pop();
                if chains.is_empty() {
                    chains.push(None);
                }
                let (owner, _) = opened.pop().unwrap_or((None, at));
                *chains.last_mut().unwrap_or(&mut None) = if close == "}" { None } else { owner };
            }
            Tok::Text(_)
                if chain.is_some() && before.is_some_and(|before| matches!(before.tok, Tok::Name(_))) =>
            {
                // `f "text"` is a call.
                if let Some(from) = chain {
                    found.push(Place { from, to: at, how: "call", key: None });
                }
            }
            Tok::Other(dot) if dot == "." || dot == ":" => {}
            _ => *chains.last_mut().unwrap_or(&mut None) = None,
        }
    }
    found
}

/// The text of tokens `from` to `to` (not included), with its spaces as written.
fn text(line: &str, tokens: &[Token], from: usize, to: usize) -> String {
    let start = tokens[from].start;
    let end = tokens[to.max(from + 1) - 1].end;
    line[start..end].trim().to_owned()
}

/// Where on `line` an error with `message` was raised. `known` says whether a callee
/// written as a dotted name (`math.floor`) is a value the scripts have, so not the nil.
pub fn fault(line: &str, message: &str, known: impl Fn(&str) -> bool) -> Fault {
    let tokens = tokens(line);
    let first = tokens.first().map_or(1, |token| token.column);
    let indexed =
        // Up to the key's closing quote: what the host adds after it (`said.rs`) is not Luau's.
        message.strip_prefix("attempt to index nil with '").and_then(|rest| rest.split_once('\'')).map(|(key, _)| key);
    let method =
        message.strip_prefix("attempt to call missing method '").and_then(|rest| rest.split_once('\''));
    let called = message.starts_with("attempt to call a nil value");
    let all = places(&tokens);
    let dotted = |place: &Place| {
        (place.from..place.to).all(|at| matches!(tokens[at].tok, Tok::Name(_)) || is(&tokens[at], "."))
    };
    let chosen: Vec<&Place> = match (indexed, method, called) {
        (Some(key), _, _) => {
            let keyed: Vec<&Place> = all
                .iter()
                .filter(|place| place.how == "index" && place.key.as_deref() == Some(key))
                .collect();
            match keyed.is_empty() {
                true => all.iter().filter(|place| place.how == "index" && place.key.is_none()).collect(),
                false => keyed,
            }
        }
        (_, Some((name, _)), _) => {
            all.iter().filter(|place| place.how == "call" && place.key.as_deref() == Some(name)).collect()
        }
        (_, _, true) => all
            .iter()
            .filter(|place| place.how == "call" && place.key.is_none())
            .filter(|place| !(dotted(place) && known(&text(line, &tokens, place.from, place.to))))
            .collect(),
        _ => Vec::new(),
    };
    // A method's name is part of what was nil: `t:go`.
    let named = |place: &Place| match (method, place.key.as_deref()) {
        (Some(_), Some(key)) => format!("{}:{key}", text(line, &tokens, place.from, place.to)),
        _ => text(line, &tokens, place.from, place.to),
    };
    let Some(place) = chosen.first() else {
        if let Some((column, nil)) = operand::nil(line, &tokens, message) {
            return Fault { column, nil: Some(nil) };
        }
        // Raised on purpose: where `error` or `assert` is called, else the line's start.
        let raised = tokens
            .iter()
            .find(|token| matches!(&token.tok, Tok::Name(name) if name == "error" || name == "assert"));
        return Fault { column: raised.map_or(first, |token| token.column), nil: None };
    };
    let mut also: Vec<String> = chosen[1..].iter().map(|place| named(place)).collect();
    also.dedup();
    let how = if indexed.is_some() { "index" } else { "call" };
    let key = indexed.map(str::to_owned).or(method.map(|(name, _)| name.to_owned()));
    Fault {
        column: tokens[place.from].column,
        nil: Some(Nil { name: named(place), how, key, op: None, also, since: None, last_written: None }),
    }
}

/// The column of a line's first code, from 1: where a stop on that line stands.
pub fn first_column(line: &str) -> u32 {
    tokens(line).first().map_or(1, |token| token.column)
}

#[cfg(test)]
mod tests {
    use super::*;

    type Said = (u32, Option<(String, &'static str, Vec<String>)>);

    fn nil(line: &str, message: &str) -> Said {
        let found = fault(line, message, |name| ["print", "math.floor", "get"].contains(&name));
        (found.column, found.nil.map(|nil| (nil.name, nil.how, nil.also)))
    }

    #[test]
    fn the_name_that_was_nil_is_read_from_the_line() {
        let index = "attempt to index nil with 'hp'";
        assert_eq!(
            nil("    print(state.boss.hp)", index),
            (11, Some(("state.boss".into(), "index", vec![])))
        );
        assert_eq!(nil("x = t[\"k\"].hp + 1", index), (5, Some(("t[\"k\"]".into(), "index", vec![]))));
        // Two places index with the key: the first, and the other said.
        assert_eq!(nil("a.hp = b.hp", index), (1, Some(("a".into(), "index", vec!["b".into()]))));
        let call = "attempt to call a nil value";
        assert_eq!(nil("    t.go()", call), (5, Some(("t.go".into(), "call", vec![]))));
        // The scripts' own globals are not the nil one.
        assert_eq!(
            nil("print(math.floor(missing(2)))", call),
            (18, Some(("missing".into(), "call", vec![])))
        );
        let method = "attempt to call missing method 'go' of table";
        assert_eq!(nil("  t:go()", method), (3, Some(("t:go".into(), "call", vec![]))));
        // Not a nil: where error is called, else the line's first code.
        assert_eq!(nil("  if x then error(\"boom\") end", "boom"), (13, None));
        assert_eq!(
            nil("\tlocal x = nil + 1", "attempt to perform arithmetic (add) on nil and number"),
            (2, None)
        );
        assert_eq!(nil("local s = \"a\" .. 1 < 2", "attempt to compare string < number"), (1, None));
        // Columns count UTF-16 code units.
        assert_eq!(nil("local s = \"é😀\" .. t.hp", index), (20, Some(("t".into(), "index", vec![]))));
        assert_eq!(first_column("    x = 1 -- a comment"), 5);
    }

    /// The name, how, the operator and the other names it may be.
    fn given(line: &str, message: &str) -> Option<(u32, String, &'static str, String, Vec<String>)> {
        let found = fault(line, message, |_| false);
        found.nil.map(|nil| (found.column, nil.name, nil.how, nil.op.unwrap_or_default(), nil.also))
    }

    #[test]
    fn the_nil_an_operator_was_given_is_the_operand_on_the_side_the_message_says() {
        let named =
            |column, name: &str, how, op: &str| Some((column, name.to_owned(), how, op.to_owned(), vec![]));
        let mul = "attempt to perform arithmetic (mul) on number and nil";
        assert_eq!(
            given("    local vx = move * state.speed", mul),
            named(23, "state.speed", "arithmetic", "mul")
        );
        // The other side when the message says the other side.
        let left = "attempt to perform arithmetic (mul) on nil and number";
        assert_eq!(
            given("local vx = state.speed * move", left),
            named(12, "state.speed", "arithmetic", "mul")
        );
        // An operand is a name with its indexes and calls, or what brackets hold.
        assert_eq!(
            given("x = get(e, \"Hp\").now * foes[i].hp + 1", mul),
            named(24, "foes[i].hp", "arithmetic", "mul")
        );
        assert_eq!(given("x = 2 * (a or b)", mul), named(9, "(a or b)", "arithmetic", "mul"));
        // A number written out is not the nil, so of two operators the other is the place.
        assert_eq!(given("x = a * 2 + 3 * b", mul), named(17, "b", "arithmetic", "mul"));
        // One kind alone: both sides were nil. One side alone: unary minus.
        let both = "attempt to perform arithmetic (add) on nil";
        assert_eq!(
            given("local v = state.a + state.b", both),
            Some((11, "state.a".into(), "arithmetic", "add".into(), vec!["state.b".into()]))
        );
        assert_eq!(
            given("local v = -state.speed", "attempt to perform arithmetic (unm) on nil"),
            named(12, "state.speed", "arithmetic", "unm")
        );
        // `a += 1` reads `a`.
        assert_eq!(
            given("state.n += 1", "attempt to perform arithmetic (add) on nil and number"),
            named(1, "state.n", "arithmetic", "add")
        );
        // An operator that binds tighter makes its side first: `+` is never given `b` here.
        let add = "attempt to perform arithmetic (add) on number and nil";
        assert_eq!(given("x = a + b * c + d", add), named(17, "d", "arithmetic", "add"));
        // A comparison written `>` is made the other way round.
        assert_eq!(
            given("if state.hp < 3 then", "attempt to compare nil < number"),
            named(4, "state.hp", "compare", "<")
        );
        assert_eq!(
            given("if state.hp > 3 then", "attempt to compare number < nil"),
            named(4, "state.hp", "compare", ">")
        );
        assert_eq!(
            given("if 3 >= state.hp then", "attempt to compare nil <= number"),
            named(9, "state.hp", "compare", ">=")
        );
        // Concatenation: the side the message says, and in a chain every place it can be.
        assert_eq!(
            given("local s = \"hp: \" .. state.hp", "attempt to concatenate string with nil"),
            named(21, "state.hp", "concatenate", "..")
        );
        assert_eq!(
            given("local s = a .. b .. \"!\"", "attempt to concatenate nil with string"),
            Some((11, "a".into(), "concatenate", "..".into(), vec!["b".into()]))
        );
        assert_eq!(
            given("local n = #state.list", "attempt to get length of a nil value"),
            named(12, "state.list", "length", "#")
        );
        // What the host adds after Luau's words is not read as a kind.
        assert_eq!(given("x = a * b", &format!("{mul}: `b` is nil.")), named(9, "b", "arithmetic", "mul"));
        // No nil in the message, no name; and the operand on another line is not guessed.
        assert_eq!(given("x = a * b", "attempt to perform arithmetic (mul) on string and table"), None);
        assert_eq!(given("    * state.speed", mul), None);
    }
}
