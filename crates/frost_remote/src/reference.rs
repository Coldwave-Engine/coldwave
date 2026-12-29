//! Small, deterministic game documentation shared by CLI, JSON-RPC and MCP.
//! The old whole reference remains byte-for-byte available through [`all`].
mod all;
mod calls;
mod catalog;
mod entries;
mod forms;
mod pages;
mod port;
mod said;
mod search;
mod skills;
#[cfg(test)]
mod tests;

use entries::Entry;
use std::collections::BTreeSet;

pub use all::tokens;
pub use catalog::{skill_catalog, skill_search, skill_version, Skill};
pub use search::search;
pub use skills::skills;

/// Port skill files, keyed by their installation-relative paths.
pub fn port_skills() -> std::collections::BTreeMap<String, String> {
    port::port_files()
}
/// Stable instructions, without the generated index.
pub const CORE: &str = include_str!("reference/core.md");
/// The page names and one-line reasons to open them, in fixed order.
pub const PAGES: &[(&str, &str)] = pages::PAGES;

/// The complete legacy scripting reference, without a total token limit.
pub fn all() -> String {
    all::text()
}

/// Each call's example, and how the test of them (`frost_cli/tests/examples.rs`) plays
/// it: "" in a fresh 2D game, "3d" in a 3D one, or "not run: WHY" for one that is only
/// compiled. `examples.tsv` has a call, a tab, the example, and that mark after a tab.
fn marked() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    include_str!("reference/examples.tsv").lines().filter_map(|line| {
        let mut parts = line.splitn(3, '\t');
        Some((parts.next()?, parts.next()?, parts.next().unwrap_or_default()))
    })
}

fn examples() -> impl Iterator<Item = (&'static str, &'static str)> {
    marked().map(|(name, example, _)| (name, example))
}

fn entries() -> Vec<Entry> {
    entries::split(&all())
}

fn index_for(entries: &[Entry]) -> String {
    let mut out = String::from("## Pages\n\n");
    for (page, about) in PAGES {
        let names: BTreeSet<_> = entries
            .iter()
            .filter(|e| e.page == *page)
            .flat_map(|e| {
                e.names.iter().filter(move |name| {
                    (e.text.starts_with("| `") && e.text.lines().next().unwrap().split('|').count() < 7)
                        || examples().any(|(call, _)| call == name.as_str())
                })
            })
            .collect();
        out += &format!("- `{page}`: {about}");
        if !names.is_empty() {
            out += " Calls: ";
            out += &names.into_iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
            out.push('.');
        }
        out.push('\n');
    }
    out
}

/// Index only, for generation and measurement.
pub fn index() -> String {
    index_for(&entries())
}
/// The default read: stable core followed by the small page index.
pub fn core() -> String {
    format!("{CORE}\n{}", index())
}

fn page_for(name: &str, entries: &[Entry]) -> Option<String> {
    let (_, about) = PAGES.iter().find(|(page, _)| *page == name)?;
    let mut out = format!("# {name}\n\n{about}\n\n");
    out += &render(entries.iter().filter(|entry| entry.page == name));
    match name {
        "csharp" => out += include_str!("../../../docs/csharp.md"),
        "csharp-flow" => out += include_str!("reference/csharp-flow.md"),
        "kit" => out += include_str!("../../../docs/kit.md"),
        "export" => out += include_str!("reference/export.md"),
        "words" => out += include_str!("reference/words.md"),
        "optimize" => {
            out += include_str!("reference/optimize.md");
            out += &crate::inspect::costs_page();
        }
        "playtest" => out += include_str!("reference/playtest.md"),
        "ecs" => out += include_str!("reference/ecs.md"),
        "shapes" => out += include_str!("reference/shapes.md"),
        "protocol" => {
            out += include_str!("reference/protocol.md");
            for command in crate::catalogue::CATALOGUE {
                out += &format!("- `protocol.{}`\n", command.name);
            }
        }
        _ => (),
    }
    Some(out)
}

/// A page, a script call's entry (`calls.rs`), a component or its field, a key of the project
/// file, an effect, or `protocol.COMMAND`.
/// `None` means no exact name: use [`search`] to discover it.
pub fn read(name: &str) -> Option<String> {
    if name == "core" {
        return Some(core());
    }
    if name == "index" {
        return Some(index());
    }
    if let Some(name) = name.strip_prefix("protocol.") {
        return crate::catalogue::CATALOGUE.iter().find(|c| c.name == name).map(crate::catalogue::describe);
    }
    if name == "csharp.calls" {
        return Some(forms::parity_table());
    }
    let entries = entries();
    let name = if pages::PILOT.contains(&name) { "playtest" } else { name };
    if let Some(page) = page_for(name, &entries) {
        return Some(page);
    }
    if calls::is_call(name) {
        return calls::entry(name, &entries);
    }
    let mut found: Vec<_> = entries.iter().filter(|e| e.names.iter().any(|n| n == name)).collect();
    // A component by its name (`Spin`): its table's rows are each a field's (`Spin.rate`).
    if found.is_empty() {
        let field = |n: &String| n.strip_prefix(name).is_some_and(|rest| rest.starts_with('.'));
        found = entries.iter().filter(|e| e.names.iter().any(field)).collect();
    }
    // A burst's look is its emitter's, said once there.
    if let (true, Some(look)) = (found.is_empty(), name.strip_prefix("Burst.")) {
        return read(&format!("Emitter.{look}"));
    }
    let Some(first) = found.first() else { return said::said(name, &entries) };
    let mut out = format!("# {name}\n\nPage: {}\n\n", first.page);
    out += &render(found.into_iter());
    Some(out)
}

fn render<'a>(entries: impl Iterator<Item = &'a Entry>) -> String {
    let mut out = String::new();
    let mut table = 0;
    for entry in entries {
        let columns = if entry.fence.is_none() && entry.text.starts_with('|') {
            entry.text.lines().next().unwrap().split('|').count()
        } else {
            0
        };
        if columns > 0 && columns == table {
            out = out.trim_end().to_owned();
            out.push('\n');
            out += entry.text.trim();
            out.push_str("\n\n");
        } else {
            out += &entry.render();
        }
        table = columns;
    }
    out
}
