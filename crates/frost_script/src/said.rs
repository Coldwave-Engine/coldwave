//! Luau's runtime messages said in a script author's words. Luau names no variable
//! ("attempt to call a nil value") and the binding names Rust types ("error converting
//! Lua nil to Either<f64, Table>"); here the name that was nil, read from the line
//! (`fault.rs`), is said, with what it most likely meant: a name of the scripts' own
//! (`sound.paly`: "sound.play"). What another engine's name is called here is
//! [`crate::guesses`]' to say, from its one table.

use crate::fault::Nil;

/// What to add to a runtime `message` about `nil`, the name that was nil on its line:
/// a sentence that names it, and what it most likely meant. `known` lists the names a
/// table holds (`None` for the scripts' globals), so `sound.paly` is matched against
/// the members of `sound`; `local` says whether the script declares the name as a
/// local, so a nil there is not an undefined global; such a nil is only named. Empty
/// when there is nothing sure to say.
pub(crate) fn nil_said(
    message: &str,
    nil: &Nil,
    known: impl Fn(Option<&str>) -> Vec<String>,
    local: bool,
    meant: bool,
) -> String {
    let name = nil.name.as_str();
    let plain = !name.is_empty() && name.chars().all(|letter| letter.is_alphanumeric() || letter == '_');
    let (owner, last) = match name.rsplit_once('.') {
        Some((owner, last)) => (Some(owner), last),
        None => (None, name),
    };
    // Another engine's name is `guesses`' to answer, with a line that works; this says a
    // name mistyped of the scripts' own, and nothing when told not to (`meant`).
    let meant = || -> String {
        if !meant {
            return String::new();
        }
        let names = known(owner);
        let nearest = frost_core::meant::nearest(last, names.iter().map(String::as_str));
        match (nearest, owner) {
            (Some(meant), Some(owner)) => format!(" Did you mean `{owner}.{meant}`?"),
            (Some(meant), None) => format!(" Did you mean `{meant}`?"),
            (None, _) => String::new(),
        }
    };
    if message.starts_with("attempt to call a nil value") && nil.how == "call" && !name.contains(':') {
        return format!(": `{name}` is not a function (it is nil).{}", meant());
    }
    let indexed = message.starts_with("attempt to index nil with");
    if indexed && nil.how == "index" && plain && !local && known(None).iter().all(|global| global != name) {
        return format!(": `{name}` is an undefined global.{}", meant());
    }
    if indexed && nil.how == "index" && !name.is_empty() {
        return format!(": `{name}` is nil.");
    }
    // An operator's side: named when the line has one name it can be.
    if nil.op.is_some() && nil.also.is_empty() && !name.is_empty() {
        return format!(": `{name}` is nil.");
    }
    String::new()
}

/// A message of the binding that names Rust types, said with Luau's: a call given the
/// wrong kind of value. `called` is the function, when the line says which. `None` when
/// the message is not one of those.
pub(crate) fn plain_conversion(message: &str, called: Option<&str>) -> Option<String> {
    // "bad argument #2 to `set`: error converting Lua nil to Either<f64, Table>"
    let (argument, rest) = message.strip_prefix("bad argument ")?.split_once(": ")?;
    let (from, to) = rest.strip_prefix("error converting Lua ")?.split_once(" to ")?;
    let to = to.split(" (").next().unwrap_or(to);
    let (place, named) = match argument.split_once(" to `") {
        Some((place, named)) => (place, Some(named.trim_end_matches('`'))),
        None => (argument, None),
    };
    let which = match place.strip_prefix('#') {
        Some(number) => format!("argument {number}"),
        None => format!("`{}`", place.trim_matches('`')),
    };
    let function = named.or(called);
    let who = function.map_or_else(|| "A call".to_owned(), |function| format!("`{function}`"));
    let page = function.map_or_else(String::new, |function| format!(" See `frost reference {function}`."));
    let given = if from == "nil" { "nil".to_owned() } else { format!("a {from}") };
    Some(format!("{who} was given {given} as {which}, where it takes {}.{page}", kind(to)))
}

/// Luau's own message for a library function given the wrong kind of value, said as
/// [`plain_conversion`] says the engine's: "invalid argument #1 to 'floor' (number
/// expected, got string)" is "`floor` was given a string as argument 1, where it takes a
/// number". `None` for any other message.
pub(crate) fn plain_argument(message: &str) -> Option<String> {
    let rest = message.strip_prefix("invalid argument #")?;
    let (number, rest) = rest.split_once(" to '")?;
    let (function, rest) = rest.split_once("' (")?;
    let (wanted, got) = rest.strip_suffix(')')?.split_once(" expected, got ")?;
    let a = |kind: &str| match kind {
        "nil" => "nil".to_owned(),
        kind => format!("a {kind}"),
    };
    Some(format!("`{function}` was given {} as argument {number}, where it takes {}.", a(got), a(wanted)))
}

/// A Rust type of the binding in Luau's words: `Either<f64, Table>` is "a number or a
/// table".
fn kind(rust: &str) -> String {
    let rust = rust.trim();
    if let Some(inner) = rust.strip_prefix("Option<").and_then(|inner| inner.strip_suffix('>')) {
        return format!("{} or nil", kind(inner));
    }
    if let Some(inner) = rust.strip_prefix("Either<").and_then(|inner| inner.strip_suffix('>')) {
        // The two sides, split at the comma outside any brackets.
        let mut depth = 0;
        for (at, letter) in inner.char_indices() {
            match letter {
                '<' => depth += 1,
                '>' => depth -= 1,
                ',' if depth == 0 => {
                    return format!("{} or {}", kind(&inner[..at]), kind(&inner[at + 1..]));
                }
                _ => {}
            }
        }
    }
    let last = rust.rsplit("::").next().unwrap_or(rust);
    match last {
        "f64" | "f32" | "i64" | "i32" | "u64" | "u32" | "u16" | "u8" | "usize" | "isize" | "Number"
        | "Integer" => "a number".into(),
        "String" | "LuaString" | "str" | "&str" => "a string".into(),
        "Table" => "a table".into(),
        "Function" => "a function".into(),
        "bool" => "true or false".into(),
        "Vector" => "a vector".into(),
        _ => "another kind of value".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_function_given_the_wrong_kind_says_so_first() {
        assert_eq!(
            plain_argument("invalid argument #1 to 'floor' (number expected, got string)").as_deref(),
            Some("`floor` was given a string as argument 1, where it takes a number.")
        );
        assert_eq!(plain_argument("attempt to call a nil value"), None);
    }

    fn nil(name: &str, how: &'static str) -> Nil {
        Nil { name: name.into(), how, key: None, op: None, also: Vec::new(), since: None, last_written: None }
    }

    #[test]
    fn a_nil_is_named_with_what_it_most_likely_meant() {
        let members = |owner: Option<&str>| match owner {
            Some("sound") => vec!["play".to_owned(), "stop".to_owned()],
            Some(_) => Vec::new(),
            None => vec!["sound".to_owned(), "spawn".to_owned(), "despawn".to_owned(), "get".to_owned()],
        };
        let call = "attempt to call a nil value";
        assert_eq!(
            nil_said(call, &nil("sound.paly", "call"), members, false, true),
            ": `sound.paly` is not a function (it is nil). Did you mean `sound.play`?"
        );
        assert_eq!(
            nil_said(call, &nil("Destroy", "call"), members, false, true),
            ": `Destroy` is not a function (it is nil).",
            "another engine's name is `guesses`' to answer"
        );
        assert_eq!(
            nil_said(call, &nil("audio.play", "call"), members, false, true),
            ": `audio.play` is not a function (it is nil)."
        );
        let index = "attempt to index nil with 'foo'";
        assert_eq!(
            nil_said(index, &nil("undefinedthing", "index"), members, false, true),
            ": `undefinedthing` is an undefined global."
        );
        assert_eq!(
            nil_said(index, &nil("enemy", "index"), members, true, true),
            ": `enemy` is nil.",
            "a local"
        );
        assert_eq!(
            nil_said(index, &nil("state.boss", "index"), members, false, true),
            ": `state.boss` is nil."
        );
        // Where `guesses` speaks, the nil is named and no other "did you mean" is said.
        assert_eq!(
            nil_said(call, &nil("sound.paly", "call"), members, false, false),
            ": `sound.paly` is not a function (it is nil)."
        );
    }

    #[test]
    fn rust_types_are_said_in_luau_s_words() {
        let said = plain_conversion(
            "bad argument #1 to `set`: error converting Lua nil to Either<f64, Table>",
            None,
        );
        assert_eq!(
            said.as_deref(),
            Some("`set` was given nil as argument 1, where it takes a number or a table. See `frost reference set`.")
        );
        let said = plain_conversion("bad argument #2: error converting Lua string to f64", Some("get"));
        assert_eq!(
            said.as_deref(),
            Some(
                "`get` was given a string as argument 2, where it takes a number. See `frost reference get`."
            )
        );
        assert_eq!(plain_conversion("attempt to call a nil value", None), None);
    }
}
