//! `frost reference --types`: the script API as a Luau definitions file, for an editor's
//! language server (luau-lsp). The globals that do not depend on a game are
//! `frost_script::TYPES`; what follows them here is made from the components a game has,
//! the engine's and its own, so `get(entity, "Player", "vy")` is known to be a number,
//! and from what its libraries return. Each declaration's comment is a `---` one
//! directly above it: the kind a language server shows.

use frost_core::{Schema, Value};
use frost_remote::About;
use frost_script::Member;

/// A library as a script names it, and the members of the table it returns when that
/// could be seen (`ScriptHost::library_members`).
pub(crate) type Library = (String, Option<Vec<(String, Member)>>);

/// A sentence as one line of a comment.
fn one_line(said: &str) -> String {
    said.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The whole definitions file for a game with these components and libraries.
pub(crate) fn definitions(schemas: &[&Schema], libraries: &[Library], about: &About) -> String {
    let mut out = String::from(frost_script::TYPES);
    let quoted = |names: &mut dyn Iterator<Item = &str>| -> String {
        names.map(|name| format!("\"{name}\"")).collect::<Vec<_>>().join(" | ")
    };

    out.push_str("\n--- The easings a tween takes.\n");
    out.push_str(&format!("export type Ease = {}\n", quoted(&mut frost_anim::EASES.iter().copied())));
    out.push_str("\n--- Every component of this game: the engine's, then the project's.\n");
    out.push_str(&format!(
        "export type ComponentName = {}\n",
        quoted(&mut schemas.iter().map(|schema| schema.name()))
    ));

    out.push('\n');
    for schema in schemas {
        out.push_str(&format!(
            "--- The `{}` component as `spawn` takes it: the fields to set, the rest at their defaults.\n",
            schema.name()
        ));
        // What it is, where a comment in the project file says.
        if let Some(said) = about.of(schema.name(), None) {
            out.push_str(&format!("--- {}\n", one_line(said)));
        }
        let said = |field: &frost_core::Field| about.of(schema.name(), Some(&field.name));
        let typed = |field: &frost_core::Field| format!("{}: {}?", key(&field.name), kind(&field.default));
        if schema.fields().is_empty() {
            out.push_str(&format!("export type {} = {{}}\n", schema.name()));
        } else if schema.fields().iter().all(|field| said(field).is_none()) {
            let fields: Vec<String> = schema.fields().iter().map(typed).collect();
            out.push_str(&format!("export type {} = {{ {} }}\n", schema.name(), fields.join(", ")));
        } else {
            // A field a line, each under what it is.
            out.push_str(&format!("export type {} = {{\n", schema.name()));
            for field in schema.fields() {
                if let Some(said) = said(field) {
                    out.push_str(&format!("    --- {}\n", one_line(said)));
                }
                out.push_str(&format!("    {},\n", typed(field)));
            }
            out.push_str("}\n");
        }
    }
    out.push_str("\n--- What `spawn` takes beside component names: components with values, and a name.\n");
    out.push_str("export type Parts = {\n    name: string?,\n");
    for schema in schemas {
        out.push_str(&format!("    {}: {}?,\n", key(schema.name()), schema.name()));
    }
    out.push_str("}\n\n");
    out.push_str("--- A list of the entities that have every named component.\n");
    let paths: Vec<String> = schemas
        .iter()
        .flat_map(|schema| {
            schema
                .fields()
                .iter()
                .filter(|field| kind(&field.default) == "number")
                .map(|field| format!("{}.{}", schema.name(), field.name))
        })
        .collect();
    let fields = quoted(&mut paths.iter().map(String::as_str));
    let fields = if fields.is_empty() { "never" } else { &fields };
    out.push_str(&format!("declare each: ((...ComponentName) -> {{ Entity }})\n    & ((...(ComponentName | {{ {fields} }})) -> ({{ Entity }}, ...buffer))\n"));
    out.push_str("--- Creates an entity with the named components at their defaults, or with the values\n");
    out.push_str("--- and the name a table gives. Names and tables mix in any order.\n");
    out.push_str("declare function spawn(...: ComponentName | Parts): Entity\n");

    // One shape of `get` and of `set` for each type a component's fields have.
    let (mut gets, mut sets) = (Vec::new(), Vec::new());
    for schema in schemas {
        for wanted in ["number", "boolean", "string"] {
            let mut fields = schema.fields().iter().filter(|field| kind(&field.default) == wanted);
            let fields = quoted(&mut fields.by_ref().map(|field| field.name.as_str()));
            if fields.is_empty() {
                continue;
            }
            let named = format!("entity: Entity, component: \"{}\", field: {fields}", schema.name());
            gets.push(format!("    & (({named}) -> {wanted})"));
            sets.push(format!("    & (({named}, value: {wanted}) -> ())"));
            if wanted == "number" {
                let named = named.replace("entity: Entity", "entities: {Entity}");
                sets.push(format!("    & (({named}, values: buffer) -> ())"));
            }
        }
    }
    // The last shape takes any names, so a component made of text at run time still reads.
    out.push_str("--- Reads one field.\n");
    out.push_str("declare get: ((entity: Entity, component: string, field: string) -> Sent)\n");
    out.push_str(&gets.join("\n"));
    out.push_str("\n--- Writes one field, or a numeric f64 buffer for an entity list. Values must match the field type.\n");
    out.push_str("declare set: ((entity: Entity, component: string, field: string, value: Sent) -> ())\n");
    out.push_str("    & ((entities: {Entity}, component: string, field: string, values: buffer) -> ())\n");
    out.push_str(&sets.join("\n"));
    out.push('\n');
    library(&mut out, libraries);
    out
}

/// `library`, and a type for each library whose table could be seen. What a function
/// of a library takes and gives is not known and is written `any`: its parameters'
/// names and how many there are, are.
fn library(out: &mut String, libraries: &[Library]) {
    let (mut shapes, mut unseen) = (Vec::new(), Vec::new());
    for (at, (name, found)) in libraries.iter().enumerate() {
        let Some(found) = found else {
            unseen.push(format!("`{name}`"));
            continue;
        };
        let word = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
        let kind = format!("Library{}_{}", at + 1, name.chars().map(word).collect::<String>());
        out.push_str(&format!(
            "\n--- What `library(\"{name}\")` returns, as the library made it when these types were written.\n"
        ));
        out.push_str(&format!("export type {kind} = {}\n", table(found, 1)));
        shapes.push(format!("((name: \"{name}\") -> {kind})\n    & "));
    }
    out.push_str("\n--- Runs a library of the project and returns what it returns.\n");
    if !unseen.is_empty() {
        out.push_str(&format!(
            "--- Not typed, so `any`: {}. It could not be read or run when these types were written, or\n--- returns something other than a table of names. Fix it and make the types again.\n",
            unseen.join(", ")
        ));
    }
    match shapes.is_empty() {
        true => out.push_str("declare function library(name: string): any\n"),
        // The shape that takes any name is last, so a name that is known finds its own first.
        false => out.push_str(&format!("declare library: {}((name: string) -> any)\n", shapes.concat())),
    }
    out.push_str("--- Luau's own name for `library`: the same function.\n");
    match shapes.is_empty() {
        true => out.push_str("declare function require(name: string): any\n"),
        false => out.push_str(&format!("declare require: {}((name: string) -> any)\n", shapes.concat())),
    }
}

/// A table of a library as a type, its members one a line, `depth` levels in.
fn table(members: &[(String, Member)], depth: usize) -> String {
    let indent = "    ".repeat(depth);
    let mut out = String::from("{\n");
    for (name, member) in members {
        let kind = match member {
            Member::Function { params, variadic, about } => {
                about.iter().for_each(|line| out.push_str(&format!("{indent}--- {line}\n")));
                let mut taken: Vec<String> = params.iter().map(|param| format!("{param}: any")).collect();
                taken.extend(variadic.then(|| "...any".to_owned()));
                format!("({}) -> ...any", taken.join(", "))
            }
            Member::Number => "number".to_owned(),
            Member::Text => "string".to_owned(),
            Member::Bool => "boolean".to_owned(),
            Member::Table(inner) => table(inner, depth + 1),
            Member::Other => "any".to_owned(),
        };
        out.push_str(&format!("{indent}{}: {kind},\n", key(name)));
    }
    out.push_str(&"    ".repeat(depth - 1));
    out.push('}');
    out
}

/// A field's type as a script sees it.
fn kind(default: &Value) -> &'static str {
    match default {
        Value::F32(_) | Value::F64(_) | Value::U32(_) | Value::I32(_) => "number",
        Value::Bool(_) => "boolean",
        Value::Str(_) => "string",
    }
}

/// A table key as Luau writes it: bare when it is a name, quoted when it is a word of
/// the language or anything else.
fn key(name: &str) -> String {
    const WORDS: [&str; 21] = [
        "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local",
        "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
    ];
    let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && !name.is_empty()
        && !WORDS.contains(&name);
    match plain {
        true => name.to_owned(),
        false => format!("[\"{name}\"]"),
    }
}
