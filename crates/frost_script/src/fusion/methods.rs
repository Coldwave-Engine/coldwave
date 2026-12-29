//! Which method of which script each function of Fusion's module is, for the inspector
//! (`frost fusion inspect --functions`): the emitter names a function by its script's
//! place and its method (`sN.` and the name), and this says it by the script's file.

use std::collections::HashMap;

use super::tree::{Module, Stmt};

/// A function of Fusion's module that is a method: a script's, or the engine's library's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Method {
    /// The script's file, as the game names it; empty for a method of the engine's library.
    pub script: String,
    /// The method, as the trees name it (`class_method`).
    pub method: String,
    /// Its function's index in the module.
    pub function: u32,
    /// The first and last of the script's lines in it (0 for none: what the engine wrote).
    pub lines: (u32, u32),
    /// The copy of it that a `try` reaches (`copies.rs`), which gives its stop back.
    pub caught: bool,
}

/// Each of the module's own functions as the emitter wrote it (its name and its index), said
/// by the script's file and the method, for the `scripts` the game was compiled from, with
/// the lines `own` has for it; the engine's own functions that are no method are left out.
pub(super) fn named(
    functions: Vec<(String, u32)>,
    own: &HashMap<String, (u32, u32)>,
    scripts: &[(&str, &str)],
) -> Vec<Method> {
    // Each function by the script and method it is: `sN.` and its name, or the engine's own
    // (`#...`, no script); a copy a `try` reaches is said as its method's.
    functions
        .into_iter()
        .filter_map(|(name, function)| {
            let lines = own
                .get(name.strip_suffix(super::copies::CAUGHT).unwrap_or(&name))
                .copied()
                .unwrap_or_default();
            let (script, method) = name.strip_prefix('s').and_then(|rest| rest.split_once('.'))?;
            let file = script.parse::<usize>().ok().and_then(|at| scripts.get(at)).map(|(file, _)| *file)?;
            let caught = method.ends_with(super::copies::CAUGHT);
            let method = method.strip_suffix(super::copies::CAUGHT).unwrap_or(method);
            let script = if method.starts_with('#') { String::new() } else { file.to_owned() };
            Some(Method {
                script,
                method: method.trim_start_matches('#').to_owned(),
                function,
                lines,
                caught,
            })
        })
        .collect()
}

impl Stmt {
    /// The script's line it is on, and the blocks of statements in it.
    pub(super) fn parts(&self) -> (u32, Vec<&[Stmt]>) {
        match self {
            Self::Let(line, ..) | Self::Set(line, ..) | Self::Do(line, _) | Self::Return(line, _) => {
                (*line, vec![])
            }
            Self::Break(line) | Self::Continue(line) | Self::Stop(line) => (*line, vec![]),
            Self::If(line, _, yes, no) => (*line, vec![yes, no]),
            Self::While(line, _, body) | Self::For(line, _, _, _, body) | Self::Each(line, _, _, _, body) => {
                (*line, vec![body])
            }
            Self::Loop(line, before, _, after, body) => (*line, vec![before, after, body]),
        }
    }
}

/// The first and last line of each function's own statements, before any method is folded
/// into another: a method of the engine's library folded in is on its own file's lines,
/// which are not the script's (0 for a function of none).
pub(super) fn own_lines(module: &Module) -> HashMap<String, (u32, u32)> {
    fn each(body: &[Stmt], lines: &mut (u32, u32)) {
        for stmt in body {
            let (line, inner) = stmt.parts();
            if line != 0 {
                *lines = (if lines.0 == 0 { line } else { lines.0.min(line) }, lines.1.max(line));
            }
            inner.into_iter().for_each(|block| each(block, lines));
        }
    }
    let mut own = HashMap::new();
    for function in &module.functions {
        let mut lines = (0, 0);
        each(&function.body, &mut lines);
        own.insert(function.name.clone(), lines);
    }
    own
}

/// A reason with the names in it as the script wrote them: a method folded in marks its
/// locals `name~N`, and a script's methods are `sN.name` in a game's module.
pub(super) fn tidied(why: String) -> String {
    let mut out = String::with_capacity(why.len());
    let mut rest = why.as_str();
    while let Some(first) = rest.chars().next() {
        let digits = |text: &str| text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let after = &rest[first.len_utf8()..];
        // And a local the walk made of an expression is `name.N`.
        let marked = first == '~' || first == '.' && after[digits(after)..].starts_with('`');
        if marked && digits(after) > 0 {
            rest = &after[digits(after)..];
        } else if first == '`'
            && after.starts_with('s')
            && digits(&after[1..]) > 0
            && after[1 + digits(&after[1..])..].starts_with('.')
        {
            out.push('`');
            rest = &after[2 + digits(&after[1..])..];
        } else {
            out.push(first);
            rest = after;
        }
    }
    made(&out)
}

/// A reason with each name the compiler made (`name.N`, a value the walk worked out, or
/// one still marked `~N` or `#`) said in words: the author wrote no such name.
fn made(why: &str) -> String {
    let parts: Vec<&str> = why.split('`').collect();
    let mut out = String::with_capacity(why.len());
    for (at, part) in parts.iter().enumerate() {
        let quoted = at % 2 == 1 && at + 1 < parts.len();
        let walked = part
            .rsplit_once('.')
            .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if quoted && (walked || part.contains('~') || part.contains('#')) {
            out.push_str("a value it works out");
        } else if quoted {
            out.push('`');
            out.push_str(part);
            out.push('`');
        } else {
            out.push_str(part);
        }
    }
    out
}

/// Whose each function of the module is, for the C it is compiled from
/// (`csharp/units.rs`): a line `INDEX\tFILE\tMETHOD` for each method of each function, the
/// script's file as the game names it, or nothing for what the module has for every script
/// (a function of no script, as the emitter names it: `#collect`, the routines of two
/// lanes). A function folded from several scripts' twins has a line for each; a function
/// with no method (the door, the allocators, the beginning) has none.
pub(super) fn owners(functions: &[(String, u32)], scripts: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (name, function) in functions {
        let owned = name.strip_prefix('s').and_then(|rest| rest.split_once('.'));
        let file =
            owned.and_then(|(script, _)| scripts.get(script.parse::<usize>().ok()?)).map_or("", |s| s.0);
        let method =
            if file.is_empty() { name.as_str() } else { owned.map_or(name.as_str(), |(_, method)| method) };
        out.push_str(&format!("{function}\t{file}\t{method}\n"));
    }
    out
}
