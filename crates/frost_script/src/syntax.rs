//! What a script names, read from its text: the parts, fields, things, events, input
//! actions and tuning keys it passes to the engine's functions as string literals, and,
//! at a place in it, what kind of name goes there. Asked for by `graph.uses` and
//! `script.complete`.
//!
//! This reads the text and nothing more. It is a lexer of Luau and a scanner of calls to
//! the engine's own functions (`get(e, "Body", "vx")`, `find("hero")`, `tuning.speed`),
//! not a parser: it knows no types and follows no value, so `local f = find; f("x")` is
//! not seen, and a local that shadows `get` is taken for the engine's. What it does see
//! it places exactly, by line and column, in a buffer that need not compile.
//!
//! Lines count from 1. Columns count from 1 in UTF-16 code units, as an editor's text
//! model (and the Language Server Protocol) counts them: a letter outside the Basic
//! Multilingual Plane is two.

/// What kind of name a use is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Named {
    /// A component, by its name: `"Body"`.
    Part,
    /// A field of a component.
    Field,
    /// An entity, by its scene name.
    Thing,
    /// An event.
    Event,
    /// An input action.
    Action,
    /// A key of the project's `[tuning]`.
    Tuning,
    /// A sound file, as `sound.play` and `music.play` name it.
    Sound,
    /// A scene file, as `scene.load` names it.
    Scene,
    /// A library, as `library` names it.
    Library,
    /// A clip of the project's `[clips]`, as a `Clip`'s `name` names it.
    Clip,
}

impl Named {
    /// As the protocol says it.
    pub fn name(self) -> &'static str {
        match self {
            Named::Part => "part",
            Named::Field => "field",
            Named::Thing => "thing",
            Named::Event => "event",
            Named::Action => "action",
            Named::Tuning => "tuning",
            Named::Sound => "sound",
            Named::Scene => "scene",
            Named::Library => "library",
            Named::Clip => "clip",
        }
    }
}

/// One name a script passes to the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    /// What kind of name it is.
    pub named: Named,
    /// The name, as written.
    pub name: String,
    /// For a field, the component it is of, when the call names it with a literal.
    pub part: Option<String>,
    /// The line (from 1) where the name's text begins.
    pub line: u32,
    /// The column (from 1, in UTF-16 code units) where it begins.
    pub column: u32,
    /// The engine function it is passed to: `get`, `input.held`, `tuning`.
    pub how: &'static str,
}

/// One token of Luau text.
#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Name(String),
    /// A string: its value when it has no escapes or interpolation the lexer cannot
    /// read, and whether it was closed.
    Str {
        value: Option<String>,
        closed: bool,
        interpolated: bool,
    },
    Number,
    Sym(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
struct Token {
    tok: Tok,
    line: u32,
    /// The column of the token's first character.
    column: u32,
    /// The line and column just past its last character.
    end: (u32, u32),
}

const SYMBOLS: [&str; 30] = [
    "...", "..=", "//=", "==", "~=", "<=", ">=", "..", "::", "->", "+=", "-=", "*=", "/=", "%=", "^=", "//",
    "(", ")", "{", "}", "[", "]", ",", ".", ":", ";", "=", "#", "+",
];
const MORE: [&str; 11] = ["-", "*", "/", "%", "^", "<", ">", "?", "|", "&", "@"];

/// What a character that is no Luau token becomes: a symbol of its own.
const UNREAD: &str = "\u{fffd}";

/// Splits Luau text into tokens, dropping comments. Never fails: what it cannot read
/// becomes a symbol of its own, so a half-written buffer is read as far as it goes.
fn tokens(source: &str) -> Vec<Token> {
    let chars: Vec<char> = source.chars().collect();
    let (mut at, mut line, mut column) = (0usize, 1u32, 1u32);
    let mut out = Vec::new();
    // How many `{` are open, the count when each interpolated string's expression began,
    // and the constant of the interpolated string being read.
    let (mut braces, mut interpolations) = (0u32, Vec::<(u32, String)>::new());
    // Moves on by one character, counting lines and columns.
    let step = |at: &mut usize, line: &mut u32, column: &mut u32| {
        if chars[*at] == '\n' {
            *line += 1;
            *column = 1;
        } else {
            *column += chars[*at].len_utf16() as u32;
        }
        *at += 1;
    };
    // The level of a long bracket opening at `from` (`[[` is 0, `[==[` 2), if one does.
    let long = |from: usize| -> Option<usize> {
        if chars.get(from) != Some(&'[') {
            return None;
        }
        let equals = chars[from + 1..].iter().take_while(|c| **c == '=').count();
        (chars.get(from + 1 + equals) == Some(&'[')).then_some(equals)
    };
    while at < chars.len() {
        let c = chars[at];
        if c.is_whitespace() {
            step(&mut at, &mut line, &mut column);
            continue;
        }
        let (start_line, start_column) = (line, column);
        // A comment: to the end of the line, or a long one.
        if c == '-' && chars.get(at + 1) == Some(&'-') {
            step(&mut at, &mut line, &mut column);
            step(&mut at, &mut line, &mut column);
            match long(at) {
                Some(level) => {
                    skip_long(&chars, &mut at, &mut line, &mut column, level, &step);
                }
                None => {
                    while at < chars.len() && chars[at] != '\n' {
                        step(&mut at, &mut line, &mut column);
                    }
                }
            }
            continue;
        }
        if let Some(level) = long(at) {
            let from = at + level + 2;
            let closed = skip_long(&chars, &mut at, &mut line, &mut column, level, &step);
            let to = if closed { at - level - 2 } else { at };
            let value: String = chars[from.min(to)..to].iter().collect();
            let value = Some(value.strip_prefix('\n').unwrap_or(&value).to_owned());
            let tok = Tok::Str { value, closed, interpolated: false };
            out.push(Token { tok, line: start_line, column: start_column, end: (line, column) });
            continue;
        }
        // A quoted string, or the rest of an interpolated one after a `}` closed the
        // expression inside it.
        let resuming = c == '}' && interpolations.last().is_some_and(|(at, _)| *at == braces);
        if c == '"' || c == '\'' || c == '`' || resuming {
            let quote = if resuming { '`' } else { c };
            // What an interpolated string's constant is so far.
            let mut format = match resuming {
                true => interpolations.pop().map(|(_, format)| format).unwrap_or_default(),
                false => String::new(),
            };
            step(&mut at, &mut line, &mut column);
            let mut value = String::new();
            let (mut plain, mut closed, mut opened) = (true, false, false);
            while at < chars.len() {
                let d = chars[at];
                if d == quote {
                    step(&mut at, &mut line, &mut column);
                    closed = true;
                    break;
                }
                if d == '\n' {
                    break;
                }
                if quote == '`' && d == '{' {
                    // An expression inside the string: lexed as code, up to its `}`.
                    step(&mut at, &mut line, &mut column);
                    opened = true;
                    break;
                }
                if d == '\\' {
                    step(&mut at, &mut line, &mut column);
                    match escape(&chars, &mut at, &mut line, &mut column, &step) {
                        Some(decoded) => value.push_str(&decoded),
                        None => plain = false,
                    }
                    continue;
                }
                value.push(d);
                step(&mut at, &mut line, &mut column);
            }
            // An interpolated string's constant is its text with `%*` for each
            // expression and `%%` for each `%`, as Luau compiles it.
            let interpolated = quote == '`' && (opened || resuming);
            if interpolated {
                format.push_str(&value.replace('%', "%%"));
                if opened {
                    format.push_str("%*");
                    interpolations.push((braces, std::mem::take(&mut format)));
                }
            }
            let value = match (interpolated, opened, plain) {
                (true, false, true) => Some(format),
                (true, _, _) | (false, _, false) => None,
                (false, _, true) => Some(value),
            };
            let tok = Tok::Str { value, closed: closed || opened, interpolated };
            out.push(Token { tok, line: start_line, column: start_column, end: (line, column) });
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let mut name = String::new();
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                name.push(chars[at]);
                step(&mut at, &mut line, &mut column);
            }
            out.push(Token {
                tok: Tok::Name(name),
                line: start_line,
                column: start_column,
                end: (line, column),
            });
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && chars.get(at + 1).is_some_and(char::is_ascii_digit)) {
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '.' || chars[at] == '_') {
                step(&mut at, &mut line, &mut column);
            }
            out.push(Token { tok: Tok::Number, line: start_line, column: start_column, end: (line, column) });
            continue;
        }
        let symbol = SYMBOLS
            .iter()
            .chain(MORE.iter())
            .find(|symbol| symbol.chars().enumerate().all(|(off, s)| chars.get(at + off) == Some(&s)));
        let symbol = symbol.copied().unwrap_or(UNREAD);
        match symbol {
            "{" => braces += 1,
            "}" => braces = braces.saturating_sub(1),
            _ => {}
        }
        for _ in 0..symbol.chars().count().max(1) {
            step(&mut at, &mut line, &mut column);
        }
        out.push(Token {
            tok: Tok::Sym(symbol),
            line: start_line,
            column: start_column,
            end: (line, column),
        });
    }
    out
}

/// Reads the escape after a `\\` in a quoted string, as Luau decodes it: `None` for one
/// it does not know, which leaves the string's value unread.
fn escape(
    chars: &[char],
    at: &mut usize,
    line: &mut u32,
    column: &mut u32,
    step: &impl Fn(&mut usize, &mut u32, &mut u32),
) -> Option<String> {
    let c = *chars.get(*at)?;
    let simple = match c {
        'n' => Some('\n'),
        't' => Some('\t'),
        'r' => Some('\r'),
        'a' => Some('\u{7}'),
        'b' => Some('\u{8}'),
        'f' => Some('\u{c}'),
        'v' => Some('\u{b}'),
        '\\' | '"' | '\'' | '`' | '{' | '\n' => Some(c),
        _ => None,
    };
    if let Some(decoded) = simple {
        step(at, line, column);
        return Some(decoded.to_string());
    }
    let mut taken = String::new();
    match c {
        // `\z` skips the white space after it.
        'z' => {
            step(at, line, column);
            while *at < chars.len() && chars[*at].is_whitespace() {
                step(at, line, column);
            }
            Some(String::new())
        }
        'x' => {
            step(at, line, column);
            for _ in 0..2 {
                taken.push(*chars.get(*at).filter(|c| c.is_ascii_hexdigit())?);
                step(at, line, column);
            }
            let byte = u8::from_str_radix(&taken, 16).ok()?;
            byte.is_ascii().then(|| char::from(byte).to_string())
        }
        'u' => {
            step(at, line, column);
            (chars.get(*at) == Some(&'{')).then_some(())?;
            step(at, line, column);
            while chars.get(*at).is_some_and(char::is_ascii_hexdigit) {
                taken.push(chars[*at]);
                step(at, line, column);
            }
            (chars.get(*at) == Some(&'}')).then_some(())?;
            step(at, line, column);
            char::from_u32(u32::from_str_radix(&taken, 16).ok()?).map(String::from)
        }
        digit if digit.is_ascii_digit() => {
            while taken.len() < 3 && chars.get(*at).is_some_and(char::is_ascii_digit) {
                taken.push(chars[*at]);
                step(at, line, column);
            }
            let byte: u8 = taken.parse().ok()?;
            byte.is_ascii().then(|| char::from(byte).to_string())
        }
        _ => None,
    }
}

/// Skips a long bracket of `level` opening at `at`, to just past its close. Returns
/// whether it was closed.
fn skip_long(
    chars: &[char],
    at: &mut usize,
    line: &mut u32,
    column: &mut u32,
    level: usize,
    step: &impl Fn(&mut usize, &mut u32, &mut u32),
) -> bool {
    for _ in 0..level + 2 {
        step(at, line, column);
    }
    while *at < chars.len() {
        if chars[*at] == ']'
            && chars[*at + 1..].iter().take(level).all(|c| *c == '=')
            && chars.get(*at + 1 + level) == Some(&']')
        {
            for _ in 0..level + 2 {
                step(at, line, column);
            }
            return true;
        }
        step(at, line, column);
    }
    false
}

/// What each argument of an engine function names, by its place: `None` for one that is
/// no name (an entity, a value).
fn arguments(how: &str) -> Option<&'static [Option<Named>]> {
    use Named::*;
    Some(match how {
        "find" => &[Some(Thing)],
        "get" | "set" | "tween" => &[None, Some(Part), Some(Field)],
        "has" => &[None, Some(Part)],
        "send" | "events" => &[Some(Event)],
        // The action first (`input.get("jump", 1)`); a script written before names it second
        // (`input.get("jump")`). Only a written string is a name, so each finds it.
        "input.get" | "input.held" => &[Some(Action), Some(Action)],
        "sound.play" | "sound.loop" | "music.play" => &[Some(Sound)],
        "scene.load" => &[Some(Scene)],
        "library" | "require" => &[Some(Library)],
        // A data file's name: no name of the game's own, but a file (`files_named`).
        "data" => &[None],
        // Every argument of these names a part: see `call`.
        "each" | "spawn" => &[],
        _ => return None,
    })
}

/// The engine functions a call can be to, by how it is written.
const CALLED: [&str; 18] = [
    "find",
    "get",
    "set",
    "tween",
    "has",
    "send",
    "events",
    "each",
    "spawn",
    "input.get",
    "input.held",
    "sound.play",
    "sound.loop",
    "music.play",
    "scene.load",
    "library",
    "require",
    "data",
];

/// Where a call to an engine function is: the function, the index of its `(` token, and
/// for each argument the range of tokens it is.
struct Call {
    how: &'static str,
    arguments: Vec<std::ops::Range<usize>>,
}

/// The engine call whose `(` is at `open`, preceded by its name, if it is one.
fn call(tokens: &[Token], open: usize) -> Option<Call> {
    let name_at = |at: usize| match &tokens.get(at)?.tok {
        Tok::Name(name) => Some(name.as_str()),
        _ => None,
    };
    let before = |at: usize| at.checked_sub(1).and_then(|at| tokens.get(at)).map(|token| &token.tok);
    let last = name_at(open.checked_sub(1)?)?;
    // `input.held(`, or a bare `get(` that is not a field of something else.
    let (how, first) = match before(open - 1) {
        Some(Tok::Sym(".")) => {
            let table = name_at(open.checked_sub(3)?)?;
            let qualified = format!("{table}.{last}");
            let how = CALLED.iter().find(|how| **how == qualified)?;
            (*how, open - 3)
        }
        Some(Tok::Sym(":")) => return None,
        _ => (*CALLED.iter().find(|how| **how == last)?, open - 1),
    };
    if matches!(before(first), Some(Tok::Sym(".") | Tok::Sym(":"))) {
        return None;
    }
    let (mut depth, mut from, mut arguments) = (0usize, open + 1, Vec::new());
    for (at, token) in tokens.iter().enumerate().skip(open + 1) {
        match token.tok {
            Tok::Sym("(" | "{" | "[") => depth += 1,
            Tok::Sym(")" | "}" | "]") if depth > 0 => depth -= 1,
            Tok::Sym(")") => {
                if at > from || !arguments.is_empty() {
                    arguments.push(from..at);
                }
                return Some(Call { how, arguments });
            }
            Tok::Sym(",") if depth == 0 => {
                arguments.push(from..at);
                from = at + 1;
            }
            _ => {}
        }
    }
    arguments.push(from..tokens.len());
    Some(Call { how, arguments })
}

/// The value of a string token that is a whole argument.
fn literal<'a>(tokens: &'a [Token], range: &std::ops::Range<usize>) -> Option<(&'a str, &'a Token)> {
    if range.len() != 1 {
        return None;
    }
    let token = &tokens[range.start];
    match &token.tok {
        Tok::Str { value: Some(value), interpolated: false, .. } => Some((value.as_str(), token)),
        _ => None,
    }
}

/// A file a script names by a call that takes one (`library`, `data`, `scene.load`,
/// `sound.play`, `music.play`): what `project.refs` follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileNamed {
    /// The file's name as a literal string gives it; `None` when the argument is made as
    /// the script runs, which cannot be followed without running it.
    pub name: Option<String>,
    /// The line (from 1) where the argument begins.
    pub line: u32,
    /// The column (from 1, in UTF-16 code units) where the name's text begins, inside its
    /// quote; where the argument begins when it is no literal.
    pub column: u32,
    /// The function it is passed to.
    pub how: &'static str,
}

/// Every file the script at `source` names by a call that takes a file, in the order
/// they are written.
pub fn files_named(source: &str) -> Vec<FileNamed> {
    const TAKE_A_FILE: [&str; 7] =
        ["library", "require", "data", "scene.load", "sound.play", "sound.loop", "music.play"];
    let tokens = tokens(source);
    let mut found = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        if token.tok != Tok::Sym("(") {
            continue;
        }
        let Some(call) = call(&tokens, at).filter(|call| TAKE_A_FILE.contains(&call.how)) else { continue };
        let Some(first) = call.arguments.first().filter(|first| !first.is_empty()) else { continue };
        let (name, at) = match literal(&tokens, first) {
            Some((name, token)) => (Some(name.to_owned()), (token.line, token.column + 1)),
            None => (None, (tokens[first.start].line, tokens[first.start].column)),
        };
        found.push(FileNamed { name, line: at.0, column: at.1, how: call.how });
    }
    found
}

/// Every plain string the script at `source` writes, in the order they are written: one
/// with no escape and nothing interpolated, as [`FileNamed`] with `how` "text". A file of
/// the game written as such a string anywhere (a `Sprite`'s `image` in a `spawn`) is a
/// name of it that `project.refs` lists beside the calls that take a file.
pub fn texts(source: &str) -> Vec<FileNamed> {
    let written = |token: &Token| match &token.tok {
        Tok::Str { value: Some(value), interpolated: false, closed: true } => Some(FileNamed {
            name: Some(value.clone()),
            line: token.line,
            column: token.column + 1,
            how: "text",
        }),
        _ => None,
    };
    tokens(source).iter().filter_map(written).collect()
}

/// Every name the script at `source` passes to the engine, in the order they are written.
pub fn uses(source: &str) -> Vec<Use> {
    let tokens = tokens(source);
    let mut found = Vec::new();
    let mut add = |named, name: &str, part: Option<&str>, token: &Token, how, quoted: bool| {
        found.push(Use {
            named,
            name: name.to_owned(),
            part: part.map(str::to_owned),
            line: token.line,
            column: token.column + u32::from(quoted),
            how,
        });
    };
    for (at, token) in tokens.iter().enumerate() {
        match &token.tok {
            Tok::Sym("(") => {
                let Some(call) = call(&tokens, at) else { continue };
                let Some(kinds) = arguments(call.how) else { continue };
                if call.how == "each" || call.how == "spawn" {
                    for argument in &call.arguments {
                        if let Some((name, token)) = literal(&tokens, argument) {
                            add(Named::Part, name, None, token, call.how, true);
                        } else if call.how == "spawn" {
                            table_parts(&tokens, argument, &mut add);
                        } else if tokens.get(argument.start).is_some_and(|t| t.tok == Tok::Sym("{")) {
                            for at in argument.start + 1..argument.end.saturating_sub(1) {
                                if !matches!(tokens[at - 1].tok, Tok::Sym("{" | ","))
                                    || !matches!(tokens[at + 1].tok, Tok::Sym("}" | ","))
                                {
                                    continue;
                                }
                                if let Some((path, token)) = literal(&tokens, &(at..at + 1)) {
                                    if let Some((part, field)) = path.split_once('.') {
                                        add(Named::Part, part, None, token, "each", true);
                                        let mut field_token = token.clone();
                                        field_token.column += part.encode_utf16().count() as u32 + 1;
                                        add(Named::Field, field, Some(part), &field_token, "each", true);
                                    }
                                }
                            }
                        }
                    }
                    continue;
                }
                let part = kinds
                    .iter()
                    .position(|kind| *kind == Some(Named::Part))
                    .and_then(|place| call.arguments.get(place))
                    .and_then(|argument| literal(&tokens, argument))
                    .map(|(name, _)| name);
                for (kind, argument) in kinds.iter().zip(&call.arguments) {
                    let (Some(kind), Some((name, token))) = (kind, literal(&tokens, argument)) else {
                        continue;
                    };
                    let of = (*kind == Named::Field).then_some(part).flatten();
                    add(*kind, name, of, token, call.how, true);
                }
                // set(thing, "Clip", "name", "run"): the clip a thing is told to play.
                let said = |at: usize| call.arguments.get(at).and_then(|argument| literal(&tokens, argument));
                if let ("set", Some(("Clip", _)), Some(("name", _)), Some((clip, token))) =
                    (call.how, said(1), said(2), said(3))
                {
                    add(Named::Clip, clip, None, token, "set", true);
                }
            }
            Tok::Name(name) if name == "tuning" => {
                // `tuning.speed`, not `x.tuning.speed`.
                let qualified =
                    at.checked_sub(1).is_some_and(|before| matches!(tokens[before].tok, Tok::Sym("." | ":")));
                if let (false, Some(Tok::Sym(".")), Some(Token { tok: Tok::Name(key), .. })) =
                    (qualified, tokens.get(at + 1).map(|token| &token.tok), tokens.get(at + 2))
                {
                    add(Named::Tuning, key, None, &tokens[at + 2], "tuning", false);
                }
            }
            _ => {}
        }
    }
    found
}

/// The parts, fields and name in a table given to `spawn`: `{ name = "boss", Body = { vx = 1 } }`.
fn table_parts(
    tokens: &[Token],
    argument: &std::ops::Range<usize>,
    add: &mut impl FnMut(Named, &str, Option<&str>, &Token, &'static str, bool),
) {
    if argument.is_empty() || tokens[argument.start].tok != Tok::Sym("{") {
        return;
    }
    let mut depth = 0usize;
    let mut part: Option<String> = None;
    let mut at = argument.start;
    while at < argument.end {
        match &tokens[at].tok {
            Tok::Sym("{") => depth += 1,
            Tok::Sym("}") => {
                depth = depth.saturating_sub(1);
                if depth == 1 {
                    part = None;
                }
            }
            Tok::Name(key) if tokens.get(at + 1).map(|token| &token.tok) == Some(&Tok::Sym("=")) => {
                let after_open = matches!(tokens[at - 1].tok, Tok::Sym("{" | ",") | Tok::Sym(";"));
                if depth == 1 && after_open {
                    if key == "name" {
                        if let Some(Token {
                            tok: Tok::Str { value: Some(name), interpolated: false, .. },
                            ..
                        }) = tokens.get(at + 2)
                        {
                            add(Named::Thing, name, None, &tokens[at + 2], "spawn", true);
                        }
                    } else {
                        add(Named::Part, key, None, &tokens[at], "spawn", false);
                        part = Some(key.clone());
                    }
                } else if depth == 2 && after_open {
                    add(Named::Field, key, part.as_deref(), &tokens[at], "spawn", false);
                    // Clip = { name = "run" }: the clip the thing starts with.
                    if let (Some("Clip"), "name", Some((clip, token))) =
                        (part.as_deref(), key.as_str(), literal(tokens, &(at + 2..at + 3)))
                    {
                        add(Named::Clip, clip, None, token, "spawn", true);
                    }
                }
            }
            _ => {}
        }
        at += 1;
    }
}

/// What kind of name goes at a place in a script, and what is written of it already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// What kind of name goes there.
    pub named: Named,
    /// For a field, the component it is of, when the call names it with a literal.
    pub part: Option<String>,
    /// The column (from 1) where the name being written begins: what a completion
    /// replaces, from there to the place.
    pub from: u32,
    /// What is written of it before the place.
    pub typed: String,
    /// Whether the name is inside quotes (a completion then needs none).
    pub quoted: bool,
}

/// What kind of name goes at `line` and `column` (both from 1, the column in UTF-16 code
/// units; the place is before the character at that column), when it is one the engine knows: inside the quotes of a
/// name argument, or after `tuning.`.
pub fn place(source: &str, line: u32, column: u32) -> Option<Place> {
    let tokens = tokens(source);
    let at_or_before = |token: &Token| (token.line, token.column) < (line, column);
    let last = tokens.iter().rposition(at_or_before)?;
    let token = &tokens[last];
    let inside = (line, column) <= token.end;
    // After `tuning.`, or within the key written after it.
    let tuning = |dot: usize| {
        let before = dot.checked_sub(1)?;
        let qualified = before.checked_sub(1).is_some_and(|b| matches!(tokens[b].tok, Tok::Sym("." | ":")));
        (tokens[dot].tok == Tok::Sym(".") && tokens[before].tok == Tok::Name("tuning".into()) && !qualified)
            .then_some(())
    };
    match &token.tok {
        Tok::Sym(".") if tuning(last).is_some() => {
            return Some(Place {
                named: Named::Tuning,
                part: None,
                from: column,
                typed: String::new(),
                quoted: false,
            });
        }
        Tok::Name(name) if inside && last > 0 && tuning(last - 1).is_some() => {
            let typed = prefix(name, column - token.column);
            return Some(Place {
                named: Named::Tuning,
                part: None,
                from: token.column,
                typed,
                quoted: false,
            });
        }
        Tok::Str { value, closed, interpolated: false }
            if inside && (!closed || (line, column) < token.end) =>
        {
            let typed = prefix(value.as_deref().unwrap_or_default(), column - token.column - 1);
            // The call this string is an argument of, and which.
            let open = (0..last).rev().find_map(|at| {
                let call = matches!(tokens[at].tok, Tok::Sym("(")).then(|| call(&tokens, at)).flatten()?;
                let place = call.arguments.iter().position(|argument| argument.contains(&last))?;
                Some((call, place))
            })?;
            let (call, place) = open;
            if call.how == "each" && tokens[call.arguments[place].start].tok == Tok::Sym("{") {
                if let Some((part, field)) = typed.split_once('.') {
                    return Some(Place {
                        named: Named::Field,
                        part: Some(part.to_owned()),
                        from: token.column + part.encode_utf16().count() as u32 + 2,
                        typed: field.to_owned(),
                        quoted: true,
                    });
                }
            }
            let named = match call.how {
                "each" | "spawn" => Named::Part,
                how => (*arguments(how)?.get(place)?)?,
            };
            let part = (named == Named::Field)
                .then(|| {
                    call.arguments
                        .get(1)
                        .and_then(|argument| literal(&tokens, argument))
                        .map(|(name, _)| name.to_owned())
                })
                .flatten();
            return Some(Place { named, part, from: token.column + 1, typed, quoted: true });
        }
        _ => {}
    }
    None
}

/// The start of `text` that is `units` UTF-16 code units long, or all of it.
fn prefix(text: &str, units: u32) -> String {
    let mut taken = 0;
    text.chars()
        .take_while(|c| {
            taken += c.len_utf16() as u32;
            taken <= units
        })
        .collect()
}

/// What the lexer made of a whole script, for a check against Luau's own compiler: the
/// value of every plain string literal, every name, and what it could not read (a string
/// or long bracket left open, a character that is no Luau token).
#[doc(hidden)]
pub fn lexed(source: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let (mut literals, mut names, mut problems) = (Vec::new(), Vec::new(), Vec::new());
    for token in tokens(source) {
        match token.tok {
            Tok::Str { value, closed, .. } => {
                if !closed {
                    problems.push(format!("{}:{}: a string is not closed", token.line, token.column));
                }
                literals.extend(value);
            }
            Tok::Name(name) => names.push(name),
            Tok::Sym(UNREAD) => {
                problems.push(format!("{}:{}: a character that is no token", token.line, token.column))
            }
            _ => {}
        }
    }
    (literals, names, problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A use as the tests write it: kind, name, part, line, column and how.
    type Said = (Named, String, Option<String>, u32, u32, &'static str);

    fn said(source: &str) -> Vec<Said> {
        uses(source)
            .into_iter()
            .map(|one| (one.named, one.name, one.part, one.line, one.column, one.how))
            .collect()
    }

    #[test]
    fn every_plain_string_is_told_where_its_text_begins() {
        let source = "local a = \"art/hero.png\" -- \"not this\"\nspawn({ Sprite = { image = 'art/coin.png' } })\nlocal b = `art/{a}` .. \"x\\ny\" .. [[long]]\n";
        let told: Vec<(String, u32, u32)> =
            texts(source).into_iter().map(|one| (one.name.unwrap(), one.line, one.column)).collect();
        let plain = |name: &str, line, column| (name.to_owned(), line, column);
        assert_eq!(told[..2], [plain("art/hero.png", 1, 12), plain("art/coin.png", 2, 29)]);
        // A string in a comment and an interpolated one are not names; the rest are told.
        assert!(told.iter().all(|(name, ..)| name != "not this" && !name.starts_with("art/{")), "{told:?}");
        assert!(texts(source).iter().all(|one| one.how == "text"));
    }

    #[test]
    fn query_columns_name_both_the_component_and_its_field() {
        use Named::*;
        assert_eq!(
            said("each(\"P\", {\"Transform.x\", \"P.vx\"})"),
            [
                (Part, "P".into(), None, 1, 7, "each"),
                (Part, "Transform".into(), None, 1, 13, "each"),
                (Field, "x".into(), Some("Transform".into()), 1, 23, "each"),
                (Part, "P".into(), None, 1, 28, "each"),
                (Field, "vx".into(), Some("P".into()), 1, 30, "each"),
            ]
        );
        let at = place("each(\"P\", {\"P.v\"})", 1, 16).unwrap();
        assert_eq!((at.named, at.part.as_deref(), at.from, at.typed.as_str()), (Field, Some("P"), 15, "v"));
    }

    #[test]
    fn the_names_a_script_gives_the_engine_are_found_where_they_are_written() {
        let source = r#"local hero = find("hero")
function step(dt)
    -- get(hero, "Ghost", "x") is a comment
    local vx = get(hero, "Body", "vx") * tuning.speed
    set(hero, 'Body', "vx", vx)
    for _, coin in each("Coin", "Transform") do send("picked", coin) end
    if input.held("jump") then spawn("Dust", { name = "puff", Transform = { x = 1, y = 2 } }) end
    sound.play("hit.wav") scene.load("two.toml") library("kit.luau")
    local s = [[get(e, "Long", "x")]]
    other.get(hero, "Not", "this")
end
"#;
        use Named::*;
        let found = said(source);
        assert_eq!(
            found,
            [
                (Thing, "hero".into(), None, 1, 20, "find"),
                (Part, "Body".into(), None, 4, 27, "get"),
                (Field, "vx".into(), Some("Body".into()), 4, 35, "get"),
                (Tuning, "speed".into(), None, 4, 49, "tuning"),
                (Part, "Body".into(), None, 5, 16, "set"),
                (Field, "vx".into(), Some("Body".into()), 5, 24, "set"),
                (Part, "Coin".into(), None, 6, 26, "each"),
                (Part, "Transform".into(), None, 6, 34, "each"),
                (Event, "picked".into(), None, 6, 55, "send"),
                (Action, "jump".into(), None, 7, 20, "input.held"),
                (Part, "Dust".into(), None, 7, 39, "spawn"),
                (Thing, "puff".into(), None, 7, 56, "spawn"),
                (Part, "Transform".into(), None, 7, 63, "spawn"),
                (Field, "x".into(), Some("Transform".into()), 7, 77, "spawn"),
                (Field, "y".into(), Some("Transform".into()), 7, 84, "spawn"),
                (Sound, "hit.wav".into(), None, 8, 17, "sound.play"),
                (Scene, "two.toml".into(), None, 8, 39, "scene.load"),
                (Library, "kit.luau".into(), None, 8, 59, "library"),
            ]
        );
    }

    #[test]
    fn a_place_says_what_kind_of_name_goes_there_and_what_is_written_of_it() {
        let source = "local x = get(hero, \"Bo\nlocal y = get(hero, \"Body\", \"v\")\nlocal z = tuning.sp\nfind(\"\")\nlocal w = tuning.\n";
        let at = place(source, 1, 24).unwrap();
        assert_eq!((at.named, at.from, at.typed.as_str(), at.quoted), (Named::Part, 22, "Bo", true));
        let at = place(source, 2, 31).unwrap();
        assert_eq!(
            (at.named, at.part.as_deref(), at.from, at.typed.as_str()),
            (Named::Field, Some("Body"), 30, "v")
        );
        let at = place(source, 3, 20).unwrap();
        assert_eq!((at.named, at.from, at.typed.as_str(), at.quoted), (Named::Tuning, 18, "sp", false));
        let at = place(source, 4, 7).unwrap();
        assert_eq!((at.named, at.from, at.typed.as_str()), (Named::Thing, 7, ""));
        let at = place(source, 5, 18).unwrap();
        assert_eq!((at.named, at.from, at.typed.as_str()), (Named::Tuning, 18, ""));
        assert_eq!(place(source, 2, 5), None, "a name the engine does not complete");
    }
}
