//! `frost reference`: shell arguments for the shared documentation in frost_remote.
//! `--all` preserves docs/scripting.md; budgets cover the default and each page.
//! Luau definitions remain the CLI's `--types` output.

use std::path::Path;

use frost_remote::Session;

use crate::run::RunError;

const USAGE: &str = "Usage: frost reference [PAGE | CALL | --search WORDS... | --all | --types [GAME.toml]]";

pub(crate) use frost_remote::reference::{all as text, tokens};

/// What each library of a game returns, seen by running it in a machine of its own with
/// the game's other libraries beside it: the game that was loaded is not touched. A
/// library that cannot be read or run so, or that returns no plain table, has `None`.
fn libraries(names: &[String], game: &Path) -> Vec<crate::types::Library> {
    let folder = game.parent().unwrap_or(Path::new(""));
    let mut host = frost_script::ScriptHost::new();
    for name in names {
        if let Ok(source) = std::fs::read_to_string(folder.join(name)) {
            // A library that does not compile was refused when the game was loaded.
            let _ = host.add_library(name, &source);
        }
    }
    names.iter().map(|name| (name.clone(), host.library_members(name))).collect()
}

/// Prints the reference, or with `--types` the script API as a Luau definitions file
/// for the game named, or for a game with no components of its own.
pub(crate) fn reference(args: &[String]) -> Result<(), RunError> {
    match args {
        [] => print!("{}", frost_remote::reference::core()),
        [all] if all == "--all" => print!("{}", text()),
        [search, words @ ..] if search == "--search" && !words.is_empty() => {
            print!("{}", frost_remote::reference::search(&words.join(" ")));
        }
        [types] if types == "--types" => {
            // No game: the engine's own components, as an empty scene has them.
            let session = Session::from_files(Path::new("scene.toml"), [("scene.toml".to_owned(), "")])?;
            print!(
                "{}",
                crate::types::definitions(&session.components().collect::<Vec<_>>(), &[], &session.about())
            );
        }
        [types, game] if types == "--types" => {
            // A game whose scripts do not load still has components to complete.
            let declared = Session::declared(Path::new(game))?;
            let libraries = libraries(&declared.libraries, Path::new(game));
            print!(
                "{}",
                crate::types::definitions(
                    &declared.components.iter().collect::<Vec<_>>(),
                    &libraries,
                    &declared.about
                )
            );
        }
        [name] if !name.starts_with('-') => match frost_remote::reference::read(name) {
            Some(text) => print!("{text}"),
            None => return Err(RunError::Usage(format!("No reference entry `{name}`. Try `frost reference --search {name}` or `frost reference` for the index."), USAGE)),
        },
        [extra, ..] => return Err(RunError::Usage(format!("`{extra}` is not an option here."), USAGE)),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_and_every_page_hold_the_approved_budgets() {
        let budgets = crate::budgets::parse(include_str!("../../../budgets.toml")).unwrap();
        let core = tokens(&frost_remote::reference::core());
        let limit = budgets["api.script_reference_core_tokens"];
        assert!(core as f64 <= limit, "the core plus index has {core} tokens; the limit is {limit}");
        let limit = budgets["api.script_reference_page_tokens"];
        for (name, _) in frost_remote::reference::PAGES {
            let count = tokens(&frost_remote::reference::read(name).unwrap());
            assert!(
                count as f64 <= limit,
                "reference page `{name}` has {count} tokens; the limit is {limit}"
            );
        }
    }
}
