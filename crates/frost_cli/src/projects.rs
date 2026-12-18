//! `frost projects [DIR] [--deep [N]] [--json]`: the project files at the top of a folder,
//! each with its space and how many scenes it lists, in the order `frost test` walks them.
//! A file is a project file when its `scene` is a string ([`frost_remote::outline`]): the
//! engine says what one is, so an editor's menu of games need not read TOML by its own
//! rule. With `--deep`, the folders under it too (a repository whose game is a folder
//! down), each file with its folder and whether it is its folder's main game.

use std::fs;
use std::path::{Path, PathBuf};

use frost_platform::slashed;

use crate::run::RunError;

const USAGE: &str = "Usage: frost projects [DIR] [--deep [N]] [--json]";

/// How many folders down `--deep` looks when it names no number.
const DEEP: usize = 3;

/// Folders `--deep` never looks in, besides hidden ones (`.git`, `.cache`): what tools
/// make, not what an author wrote.
const NOT_GAMES: [&str; 5] = ["target", "node_modules", "build", "downloads", "bin"];

/// A project file found: where it is from the folder asked about, and what it is.
struct Found {
    /// The file from the folder asked about, with `/` (`expedition/game.toml`).
    file: String,
    /// Its folder from there; empty at the top.
    folder: String,
    space: String,
    scenes: usize,
    test_of: Option<String>,
    replayed: bool,
    main: bool,
}

/// Lists the project files at the top of the folder named (`.` when none is), one line
/// a file or, with `--json`, `[{file, space, scenes, test_of}]`. With `--deep [N]`, those
/// of the folders up to N down too (3 when no number is given), and each also has its
/// `folder`, whether it has a `replay`, and `main`. A folder with none is an empty list, not a failure.
pub(crate) fn projects(args: &[String]) -> Result<bool, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let (mut json, mut folder, mut deep) = (false, None, None);
    let mut args = args.iter().peekable();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--deep" => {
                // A number after it is how far down; anything else is the folder.
                let levels =
                    args.next_if(|next| !next.is_empty() && next.bytes().all(|b| b.is_ascii_digit()));
                deep = Some(match levels {
                    Some(levels) => levels.parse().map_err(|_| {
                        wrong(format!("`--deep {levels}` is too far down: give a small number."))
                    })?,
                    None => DEEP,
                });
            }
            flag if flag.starts_with("--") => return Err(wrong(format!("`{flag}` is not an option."))),
            _ if folder.is_some() => return Err(wrong(format!("`{arg}` is a second folder: name one."))),
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    let folder = folder.unwrap_or_else(|| PathBuf::from("."));
    if !folder.is_dir() {
        return Err(wrong(format!("`{}` is not a folder.", slashed(&folder))));
    }
    let mut found = Vec::new();
    walk(&folder, "", deep.unwrap_or(0), &mut found);
    if json {
        let rows: Vec<_> = found
            .iter()
            .map(|one| {
                let mut row = serde_json::json!({
                    "file": one.file, "space": one.space, "scenes": one.scenes, "test_of": one.test_of
                });
                if deep.is_some() {
                    row["folder"] = one.folder.as_str().into();
                    row["replay"] = one.replayed.into();
                    row["main"] = one.main.into();
                }
                row
            })
            .collect();
        println!("{}", serde_json::Value::Array(rows));
        return Ok(true);
    }
    for one in &found {
        let test = one.test_of.as_ref().map(|of| format!(": a test of {of}")).unwrap_or_default();
        let main = if deep.is_some() && one.main { ": the folder's game" } else { "" };
        println!(
            "{}: {}, {} scene{}{test}{main}",
            one.file,
            one.space,
            one.scenes,
            if one.scenes == 1 { "" } else { "s" }
        );
    }
    if found.is_empty() {
        let hint = match deep {
            None => ". `--deep` looks in the folders under it too".to_owned(),
            Some(levels) => format!(", nor in its folders {levels} down"),
        };
        println!(
            "no project files in {}: a project file is a .toml whose `scene` names a scene{hint}",
            slashed(&folder)
        );
    }
    Ok(true)
}

/// The project files of `folder` (`under` from the folder asked about), by name, then
/// those of its folders `deep` levels down, by name. Never through a link, a hidden
/// folder or one of [`NOT_GAMES`].
fn walk(folder: &Path, under: &str, deep: usize, found: &mut Vec<Found>) {
    let entries = crate::test::entries(folder);
    let from = found.len();
    for entry in &entries {
        if !entry.is_file() || entry.extension().is_none_or(|end| end != "toml") {
            continue;
        }
        let Some(name) = entry.file_name().and_then(|name| name.to_str()) else { continue };
        let Ok(text) = fs::read_to_string(entry) else { continue };
        let Some((space, scenes)) = frost_remote::outline(&text) else { continue };
        found.push(Found {
            file: if under.is_empty() { name.to_owned() } else { format!("{under}/{name}") },
            folder: under.to_owned(),
            space,
            scenes,
            test_of: frost_remote::test_of(&text),
            replayed: frost_remote::recorded(&text),
            main: false,
        });
    }
    if let Some(main) = main_of(&found[from..], folder) {
        found[from + main].main = true;
    }
    if deep == 0 {
        return;
    }
    for entry in &entries {
        let Some(name) = entry.file_name().and_then(|name| name.to_str()) else { continue };
        let linked = fs::symlink_metadata(entry).is_ok_and(|entry| entry.file_type().is_symlink());
        if linked || !entry.is_dir() || name.starts_with('.') || NOT_GAMES.contains(&name) {
            continue;
        }
        let under = if under.is_empty() { name.to_owned() } else { format!("{under}/{name}") };
        walk(entry, &under, deep - 1, found);
    }
}

/// Which of a folder's project files is its game, as a guess a tool can open without
/// asking: never a saved test (`test_of`); one with a recorded run (`replay`) before one
/// without (a bench, a sweep, a lab); then the one named after its folder, then
/// `game.toml`, then the first by name. None when every file is a test.
fn main_of(files: &[Found], folder: &Path) -> Option<usize> {
    let named = folder
        .canonicalize()
        .ok()
        .and_then(|folder| Some(format!("{}.toml", folder.file_name()?.to_str()?)))
        .unwrap_or_default();
    let rank = |one: &Found| {
        let name = one.file.rsplit('/').next().unwrap_or(&one.file);
        (!one.replayed, name != named, name != "game.toml")
    };
    (0..files.len()).filter(|&at| files[at].test_of.is_none()).min_by_key(|&at| (rank(&files[at]), at))
}
