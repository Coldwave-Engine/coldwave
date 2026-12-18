//! The script API as Luau types, and a check that such a text is well formed.

use mlua::{Lua, Value as LuaValue};

use crate::error::ScriptError;

/// One thing in the table a library returns, as [`ScriptHost::library_members`] found
/// it: seen in the table the library made, not guessed from its text.
///
/// [`ScriptHost::library_members`]: crate::ScriptHost::library_members
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Member {
    /// A function.
    Function {
        /// Its parameters' names, in order, without the `...` of a variadic one. They
        /// are read from the line the function is defined on, and only when that line
        /// has as many as the function takes; otherwise they are `a1`, `a2` and so on.
        params: Vec<String>,
        /// Whether it takes any number of further values (`...`).
        variadic: bool,
        /// The comment lines written directly above its definition, without their
        /// dashes: what the library's author says of it.
        about: Vec<String>,
    },
    /// A number.
    Number,
    /// A string.
    Text,
    /// True or false.
    Bool,
    /// A table whose keys are all names: its members, by name.
    Table(Vec<(String, Member)>),
    /// Anything else, or a table that is not such a table.
    Other,
}

/// How deep tables in a library's table are followed.
const DEPTH: usize = 4;

/// The members of `returned`, when it is a plain table whose keys are all text, sorted
/// by name. `sources` are the libraries' names and texts, to read parameter names and
/// comments from.
pub(crate) fn members(
    returned: &LuaValue,
    sources: &[(String, String)],
    depth: usize,
) -> Option<Vec<(String, Member)>> {
    let LuaValue::Table(table) = returned else { return None };
    if table.metatable().is_some() || depth > DEPTH {
        return None;
    }
    let mut found = Vec::new();
    for pair in table.pairs::<LuaValue, LuaValue>() {
        let (LuaValue::String(key), value) = pair.ok()? else { return None };
        let member = match &value {
            LuaValue::Function(function) => described(&function.info(), sources),
            LuaValue::Integer(_) | LuaValue::Number(_) => Member::Number,
            LuaValue::String(_) => Member::Text,
            LuaValue::Boolean(_) => Member::Bool,
            LuaValue::Table(_) => members(&value, sources, depth + 1).map_or(Member::Other, Member::Table),
            _ => Member::Other,
        };
        found.push((key.to_str().ok()?.to_owned(), member));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Some(found)
}

/// A function as a [`Member`]: how many values it takes is the machine's own count; the
/// names and the comment are read from its definition's line when the two agree.
fn described(info: &mlua::prelude::LuaFunctionInfo, sources: &[(String, String)]) -> Member {
    let (count, variadic) = (usize::from(info.num_params), info.is_vararg);
    let unnamed = || (1..=count).map(|at| format!("a{at}")).collect();
    let text = sources.iter().find(|(name, _)| info.short_src.as_deref() == Some(name)).map(|(_, text)| text);
    let lines: Vec<&str> = text.map(|text| text.lines().collect()).unwrap_or_default();
    let Some(at) = info.line_defined.filter(|line| (1..=lines.len()).contains(line)).map(|line| line - 1)
    else {
        return Member::Function { params: unnamed(), variadic, about: Vec::new() };
    };
    let params = named(lines[at]).filter(|(names, rest)| names.len() == count && *rest == variadic);
    let above = lines[..at].iter().rev().map(|line| line.trim()).take_while(|line| line.starts_with("--"));
    let mut about: Vec<String> = above
        .map(|line| line.trim_start_matches('-').trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect();
    about.reverse();
    Member::Function { params: params.map_or_else(unnamed, |(names, _)| names), variadic, about }
}

/// The parameter names written on a line that defines exactly one function, and whether
/// the list ends in `...`. A method (`function a:b(c)`) takes `self` first.
fn named(line: &str) -> Option<(Vec<String>, bool)> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut starts = line
        .match_indices("function")
        .filter(|(at, _)| !line[..*at].ends_with(word) && !line[at + "function".len()..].starts_with(word));
    let (start, _) = starts.next().filter(|_| starts.next().is_none())?;
    let (head, rest) = line[start + "function".len()..].split_once('(')?;
    let (list, _) = rest.split_once(')')?;
    if list.contains('(') {
        return None;
    }
    let mut names: Vec<String> = if head.contains(':') { vec!["self".to_owned()] } else { Vec::new() };
    let mut variadic = false;
    for written in list.split(',').map(str::trim).filter(|written| !written.is_empty()) {
        let name = written.split(':').next().unwrap_or_default().trim();
        if variadic
            || (name != "..." && !(name.chars().all(word) && !name.starts_with(|c: char| c.is_ascii_digit())))
        {
            return None;
        }
        match name {
            "..." => variadic = true,
            name => names.push(name.to_owned()),
        }
    }
    Some((names, variadic))
}

/// The script API as a Luau definitions file, the kind an editor's language server reads
/// (luau-lsp): every global but `get`, `set`, `each` and `spawn`, whose types depend on a
/// game's components, and `library`, whose type depends on a game's libraries; those are
/// written by `frost reference --types` after this text. A test holds it to the
/// reference's table.
pub const TYPES: &str = include_str!("../types.d.luau");

/// Checks that `definitions`, a Luau definitions file, is well formed: every type in it
/// is read by Luau's own parser. A definitions file is not a script (`declare` is the
/// language server's word), so each declaration is checked as the type it gives:
/// `declare function f(a: A): R` as `(a: A) -> R`, and `declare name: T` as `T`.
pub fn check_definitions(definitions: &str) -> Result<(), ScriptError> {
    let mut script = String::with_capacity(definitions.len() + 256);
    for (at, line) in definitions.lines().enumerate() {
        if let Some(function) = line.strip_prefix("declare function ") {
            let (name, rest) = function.split_once('(').unwrap_or((function, ""));
            // In a function's type a rest argument is `...T`, and a missing result `()`.
            let rest = rest.replace("...: ", "...");
            let result =
                if rest.contains("): ") { rest.replacen("): ", ") -> ", 1) } else { format!("{rest} -> ()") };
            script.push_str(&format!("type __{name}_{at} = ({result}\n"));
        } else if let Some(value) = line.strip_prefix("declare ") {
            let (name, kind) = value.split_once(':').unwrap_or((value, ""));
            script.push_str(&format!("type __{name}_{at} ={kind}\n"));
        } else {
            script.push_str(line);
            script.push('\n');
        }
    }
    let name = "types.d.luau";
    let compiled = Lua::new().load(script).set_name(format!("={name}")).into_function();
    compiled.map(drop).map_err(|error| ScriptError::from_lua(name, &error, usize::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_types_are_well_formed_and_a_broken_definition_is_refused_with_its_line() {
        check_definitions(TYPES).unwrap();
        let broken = "export type Entity = number\ndeclare function find(name: string: Entity?\n";
        let error = check_definitions(broken).unwrap_err();
        assert_eq!((error.code(), error.line()), ("E0301", Some(2)), "{error}");
        let broken = "declare input: {\n    get: (player: number -> number,\n}\n";
        assert_eq!(check_definitions(broken).unwrap_err().line(), Some(2));
    }

    /// Each declaration is said in a `---` comment directly above it, which is what a
    /// language server shows; a plain `--` one it passes over.
    #[test]
    fn every_declaration_has_a_doc_comment_directly_above_it() {
        let lines: Vec<&str> = TYPES.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let member = line.starts_with("    ") && line.contains(": (");
            if line.starts_with("declare ") || line.starts_with("export type ") || member {
                assert!(
                    at > 0 && lines[at - 1].trim_start().starts_with("--- "),
                    "no doc comment above `{line}`"
                );
            }
        }
    }

    #[test]
    fn parameter_names_are_read_only_from_a_line_that_defines_one_function() {
        let names = |line| named(line).map(|(names, rest)| (names.join(" "), rest));
        assert_eq!(names("function kit.clamp(value, low, high)"), Some(("value low high".into(), false)));
        assert_eq!(names("local function sum(first: number, ...)"), Some(("first".into(), true)));
        assert_eq!(names("function box:grow(by)"), Some(("self by".into(), false)));
        assert_eq!(names("kit.zero = function() return 0 end"), Some((String::new(), false)));
        assert_eq!(names("kit.a = function(x) return function(y) end end"), None, "two on a line");
        assert_eq!(names("function f(g: (number) -> number)"), None, "a type with brackets of its own");
        assert_eq!(names("local functional = 1"), None);
    }

    /// Every global the reference's table lists has a type, but for the five whose types
    /// come from a game's components or libraries and `math.random`, which the language
    /// has typed.
    #[test]
    fn every_global_of_the_reference_has_a_type() {
        let table = crate::REFERENCE.lines().filter(|line| line.starts_with("| `"));
        let mut missing = Vec::new();
        for call in table.flat_map(|line| line.split('|').nth(1).unwrap().split('`').skip(1).step_by(2)) {
            let name = call.split('(').next().unwrap();
            let made = ["get", "set", "each", "spawn", "library", "require", "math.random"];
            if name.starts_with("function ") || made.contains(&name) {
                continue;
            }
            let declared = match name.split_once('.') {
                Some((table, member)) => {
                    let from = TYPES.find(&format!("declare {table}: {{")).map(|at| &TYPES[at..]);
                    from.and_then(|rest| rest.split("\n}").next())
                        .is_some_and(|body| body.contains(&format!("    {member}: (")))
                }
                None => {
                    TYPES.contains(&format!("declare function {name}("))
                        || TYPES.contains(&format!("declare {name}: "))
                }
            };
            if !declared {
                missing.push(name);
            }
        }
        assert_eq!(missing, [] as [&str; 0], "these are in the reference and have no type");
    }
}
