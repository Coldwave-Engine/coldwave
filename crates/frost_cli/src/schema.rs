//! `frost schema [--kind scene|project|ground] [GAME.toml]`: a game's files as JSON Schema
//! ([`frost_remote::schema`]), for an editor that completes and checks TOML as it is typed.

use std::path::Path;

use frost_remote::Session;

use crate::run::RunError;

const USAGE: &str = "Usage: frost schema [--kind scene|project|ground] [GAME.toml]";
const KINDS: &str = "scene, project, ground";

/// Prints the schema of the kind named (a scene's when none is) for the game named, or
/// for a 2D game with no components of its own.
pub(crate) fn schema(args: &[String]) -> Result<(), RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let (mut game, mut kind) = (None, "scene");
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--kind" => match args.next().map(String::as_str) {
                Some(named @ ("scene" | "project" | "ground")) => kind = named,
                Some(other) => return Err(wrong(format!("`--kind {other}` is not a kind: {KINDS}."))),
                None => return Err(wrong(format!("`--kind` needs a kind after it: {KINDS}."))),
            },
            flag if flag.starts_with("--") => return Err(wrong(format!("`{flag}` is not an option."))),
            _ if game.is_some() => return Err(wrong(format!("`{arg}` is a second game: name one."))),
            _ => game = Some(Path::new(arg)),
        }
    }
    let made = match (kind, game) {
        // A ground file is the same in every game.
        ("ground", _) => frost_remote::schema::ground(),
        // A project file's own schema needs only its text, which need not load: the file
        // being written is the one an editor completes.
        ("project", Some(game)) => {
            let text = std::fs::read_to_string(game).map_err(|error| {
                wrong(format!("{} could not be read: {error}.", frost_platform::slashed(game)))
            })?;
            frost_remote::schema::project(Some(&text))
        }
        ("project", None) => frost_remote::schema::project(None),
        // A game whose scripts do not load still has components to complete.
        (_, Some(game)) => {
            let declared = Session::declared(game)?;
            frost_remote::schema::scene(&declared.components.iter().collect::<Vec<_>>(), &declared.about)
        }
        // No game: the engine's own components, as an empty scene has them.
        (_, None) => {
            let session = Session::from_files(Path::new("scene.toml"), [("scene.toml".to_owned(), "")])?;
            frost_remote::schema::scene(&session.components().collect::<Vec<_>>(), &session.about())
        }
    };
    println!("{}", serde_json::to_string_pretty(&made).expect("a JSON value is written"));
    Ok(())
}
