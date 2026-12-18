//! `frost check`: what is wrong with a game, found by loading it and playing its first second.
//!
//! ```text
//! $ frost check game.toml
//! game.toml:14: E0404: `window.title` is not known here. What can be written here: size, background, filter, orientation, fit.
//! art/coin.png: E0409: art/coin.png cannot be shown as a picture: it is not a PNG file. Save it again as a PNG file.
//! rules.luau: warning: W0308 rules.luau: the script defines no `step` function, ...
//! checked 4 files: 2 errors, 1 warning
//! ```
//!
//! One problem a line on standard output, as `FILE:LINE: MESSAGE`, errors first; the
//! message is word for word what loading the game would say, less the place it
//! repeats (the protocol's keeps it). The last line counts.
//! The exit status is 0 when nothing would stop the game from loading (warnings do
//! not), 1 when something would, and 2 when the command line is wrong. The list is
//! `frost_remote`'s (`Session::check`), which the protocol serves too, as `game.check`.
//! With `--json` the one line printed is the object `game.check` returns,
//! `{errors, warnings, problems, csharp}`, with `took_ms` beside it: the engine's own time
//! for the run, the one field that differs from run to run. The exit status is the same.
//! `csharp` is where a C# language server is started for the game and what the engine
//! compiles with (null for a game with no C# script): checking a game writes that project,
//! so an editor has it before the game was ever played, and when a script of it does not
//! compile.
//! For a game in C#, one line for each script says which way an export takes it, Fusion's
//! code or .NET's, and why (`export::Routes`); with `--json`, `routes` says the same as data:
//! `[{script, way, whole, why, said}]`, `way` being `"fusion"`, `"whole"` or `"dotnet"`.
//! The last line says what was checked: that a game with no error loads and plays its first
//! second, and that `frost test` plays the whole recording. `--explain-touch` prints,
//! before it, what the project's `profile` filled in and the touch controls the game has
//! (`frost_remote::profile_report`), those as the `fingers` a project file would write.
//! With `--shots` the game's named frames are then taken and compared: see `shots.rs`.
//! With `--costs` the problems are followed by what the game's files cost a player who
//! downloads them (`costs.rs`); with `--json` too, the one line is
//! `{errors, warnings, problems, csharp, costs, pictures}`: `pictures` is what the game's
//! pictures take of a graphics device's memory, as the protocol's `assets.pictures` answers.

use std::path::{Path, PathBuf};

use frost_platform::slashed;
use frost_remote::Session;

use crate::run::RunError;

const USAGE: &str =
    "Usage: frost check [--json] [--costs] [--shots [--write-shots]] [--explain-touch] [--tuning] GAME.toml";

/// A problem's message with the place the line already starts with taken out of it:
/// `scene.toml:10: E0103: ...`, not `scene.toml:10: scene.toml: E0103 line 10: ...`.
/// The protocol's message keeps it whole.
fn once(message: &str, file: Option<&Path>, line: Option<usize>) -> String {
    let Some(file) = file else { return message.to_owned() };
    let mut rest = message;
    let named = slashed(file);
    if let Some(after) = rest.strip_prefix(named.as_str()) {
        rest = after.strip_prefix(": ").or_else(|| after.strip_prefix(' ')).unwrap_or(after);
    }
    // `CODE line N: `, or a script's `CODE NAME line N: `, where N is the line's own.
    let Some(line) = line else { return rest.to_owned() };
    if let Some(after) = rest.strip_prefix(format!("line {line}: ").as_str()) {
        return after.to_owned();
    }
    let said = format!(" line {line}: ");
    let Some((head, tail)) = rest.split_once(said.as_str()) else { return rest.to_owned() };
    let mut words = head.split(' ');
    let code = words.next().unwrap_or_default();
    let coded =
        code.len() == 5 && code.starts_with(['E', 'W']) && code[1..].bytes().all(|b| b.is_ascii_digit());
    let script = words.next().is_none_or(|name| named.ends_with(name) && words.next().is_none());
    match coded && script {
        true => format!("{code}: {tail}"),
        false => rest.to_owned(),
    }
}

/// `frost check`: prints the problems. `Ok(true)` means the game would load.
pub(crate) fn check(args: &[String]) -> Result<bool, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let started = std::time::Instant::now();
    let (mut game, mut shots, mut write, mut json, mut costs) = (None, false, false, false, false);
    let (mut explain, mut tuning) = (false, false);
    for arg in args {
        match arg.as_str() {
            "--shots" => shots = true,
            "--costs" => costs = true,
            "--json" => json = true,
            "--explain-touch" => explain = true,
            "--tuning" => tuning = true,
            "--write-shots" => write = true,
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` is not an option of `frost check`.")))
            }
            path if game.is_none() => game = Some(PathBuf::from(path)),
            extra => return Err(wrong(format!("`{extra}` is a second game. `frost check` takes one."))),
        }
    }
    let game = game.ok_or_else(|| wrong("which game? Add the path of a project file or a scene.".into()))?;
    if write && !shots {
        return Err(wrong("`--write-shots` goes with `--shots`.".into()));
    }
    let (mut problems, files) = Session::check(&game);
    let loads = !problems.iter().any(|problem| problem.error);
    // What the game's own run keeps: numbers that are things' (W0312, W0313).
    if loads {
        problems.extend(frost_remote::kept_problems(&game));
    }
    // What the files cost is asked of a game that loads: it needs the list of its files.
    let costs = match costs && loads {
        true => {
            let session = Session::load(&game)?;
            let pictures = (frost_remote::pictures_report(&session), crate::pictures::asked(&session));
            Some((crate::costs::costs(&session, &game, "web")?, pictures))
        }
        false => None,
    };
    // The tuning values and switches, as `game.info` has them, for `--set NAME=VALUE`.
    let tuned = match tuning && loads {
        true => Some(tuning_values(&game)?),
        false => None,
    };
    if json {
        let report = frost_remote::check_report(&problems, game.parent().unwrap_or(Path::new("")));
        let mut report: serde_json::Value =
            serde_json::from_str(&report).expect("game.check's report is JSON");
        if let Some((costs, (pictures, _))) = &costs {
            report["costs"] = crate::costs::json(costs);
            report["pictures"] = pictures.clone();
        }
        // With --shots, what became of each frame and, with --write-shots, the pictures
        // written: a game that does not load has none to take.
        let mut held = loads;
        if shots {
            let (taken, wrote) = match loads {
                true => crate::shots::json(&game, write)?,
                false => (serde_json::json!([]), serde_json::json!([])),
            };
            held &= taken.as_array().is_some_and(|shots| {
                shots.iter().all(|shot| matches!(shot["outcome"].as_str(), Some("same" | "written")))
            });
            (report["shots"], report["wrote"]) = (taken, wrote);
        }
        if let Some(tuned) = &tuned {
            report["tuning"] = tuned.clone();
        }
        // Which way each C# script goes in an export, as the lines below say it, for a tool.
        #[cfg(feature = "dotnet")]
        if loads {
            let session = Session::load(&game)?;
            if let Some(routes) = crate::export::Routes::of(&session) {
                report["routes"] = routes.json(&session);
            }
        }
        report["took_ms"] = serde_json::json!(started.elapsed().as_millis() as u64);
        report["next"] = serde_json::json!(crate::next::command("check"));
        println!("{report}");
        return Ok(held);
    }
    let mut errors = 0;
    for problem in &problems {
        errors += usize::from(problem.error);
        let place = match (&problem.file, problem.line) {
            (Some(file), Some(line)) => format!("{}:{line}: ", slashed(file)),
            (Some(file), None) => format!("{}: ", slashed(file)),
            (None, _) => String::new(),
        };
        let warning = if problem.error { "" } else { "warning: " };
        println!("{place}{warning}{}", once(&problem.message, problem.file.as_deref(), problem.line));
    }
    // What each atlas's patterns matched, so nobody has to guess.
    for file in
        files.iter().filter(|file| file.to_string_lossy().to_ascii_lowercase().ends_with(".atlas.toml"))
    {
        let (Ok(source), Some(folder)) = (std::fs::read(file), file.parent()) else { continue };
        let Ok(matched) = frost_assets::atlas::matched(&source, &frost_remote::listed(folder)) else {
            continue;
        };
        for (pattern, found) in matched {
            println!("{}: \"{pattern}\" matches {}: {}", slashed(file), found.len(), found.join(", "));
        }
    }
    // Which way each C# script goes in an export, and why (docs/fusion-native.md).
    #[cfg(feature = "dotnet")]
    if errors == 0 {
        let session = Session::load(&game)?;
        for line in crate::export::Routes::of(&session).map_or_else(Vec::new, |routes| routes.lines(&session))
        {
            println!("{line}");
        }
    }
    // What the profile gave, from the project file alone, of a game that loads: a bare
    // scene has none.
    let report = std::fs::read_to_string(&game).ok().and_then(|text| frost_remote::profile_report(&text));
    // Said only when asked (`--explain-touch`): the defaults a newcomer never chose are
    // no problem, and a line of them on every check read as one.
    if let (Some((line, touch)), 0, true) = (&report, errors, explain) {
        if let Some(line) = line {
            println!("{line}");
        }
        print!("{touch}");
    }
    println!("{}", summary(files.len(), errors, problems.len() - errors));
    if let Some((costs, (_, pictures))) = &costs {
        print!("{}{pictures}", crate::costs::text(costs, "web"));
    }
    if let Some(tuned) = tuned.as_ref().and_then(serde_json::Value::as_array) {
        println!("tuning: {} values, each set for a run by `--set NAME=VALUE`", tuned.len());
        for entry in tuned {
            let number = |key: &str| entry[key].as_f64().map(|n| n.to_string());
            let range = match (number("min"), number("max"), number("step")) {
                (None, None, _) => String::new(),
                (min, max, step) => format!(
                    " ({} to {}{})",
                    min.unwrap_or_else(|| "any".into()),
                    max.unwrap_or_else(|| "any".into()),
                    step.map_or_else(String::new, |step| format!(", step {step}"))
                ),
            };
            let about = entry["about"].as_str().map_or_else(String::new, |about| format!(": {about}"));
            let (name, default) =
                (entry["name"].as_str().unwrap_or_default(), number("default").unwrap_or_default());
            println!("  {name} = {default}{range}{about}");
        }
    }
    // A game that does not load has no frames to take.
    if shots && errors == 0 {
        return crate::shots::shots(&game, write);
    }
    Ok(errors == 0)
}

/// The project's tuning values, one record each as `game.info` answers them: the protocol's
/// own, so the two cannot differ.
fn tuning_values(game: &Path) -> Result<serde_json::Value, RunError> {
    let session = Session::load(game)?;
    let mut server =
        frost_remote::Server::new(session, frost_remote::Dialect::Protocol, frost_remote::Trust::Read);
    let reply = server.handle(r#"{"jsonrpc":"2.0","id":1,"method":"game.info"}"#).unwrap_or_default();
    let reply: serde_json::Value = serde_json::from_str(&reply).unwrap_or_default();
    Ok(reply["result"]["tuning"].clone())
}

/// The last line: how much was looked at and what was found.
fn summary(files: usize, errors: usize, warnings: usize) -> String {
    let count = |number: usize, what: &str| format!("{number} {what}{}", if number == 1 { "" } else { "s" });
    let found = match (errors, warnings) {
        (0, 0) => "no problems".to_owned(),
        (errors, 0) => count(errors, "error"),
        (0, warnings) => count(warnings, "warning"),
        (errors, warnings) => format!("{}, {}", count(errors, "error"), count(warnings, "warning")),
    };
    // What a check did and did not do, said where a game passes it: a newcomer takes a
    // clean check for a clean game, and it played one second of it.
    let played = match errors {
        0 => " (it loads and plays its first second; `frost test` plays the whole recording)",
        _ => "",
    };
    format!("checked {}: {found}{played}", count(files, "file"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_line_counts_files_errors_and_warnings() {
        let played = " (it loads and plays its first second; `frost test` plays the whole recording)";
        assert_eq!(summary(1, 0, 0), format!("checked 1 file: no problems{played}"));
        // The place is said once, by the line's start.
        let scene = Path::new("game/scene.toml");
        assert_eq!(
            once("game/scene.toml: E0103 line 10: entity `enemy` uses...", Some(scene), Some(10)),
            "E0103: entity `enemy` uses..."
        );
        let script = Path::new("game/main.luau");
        assert_eq!(once("E0302 main.luau line 9: E0004: ...", Some(script), Some(9)), "E0302: E0004: ...");
        assert_eq!(once("E0302 main.luau line 9: x", Some(script), Some(8)), "E0302 main.luau line 9: x");
        assert_eq!(once("W0308 main.luau: no step", Some(script), None), "W0308 main.luau: no step");
        let project = Path::new("game/game.toml");
        assert_eq!(once("game/game.toml line 67: E0602: x", Some(project), Some(67)), "E0602: x");
        assert_eq!(summary(4, 2, 1), "checked 4 files: 2 errors, 1 warning");
        assert_eq!(summary(3, 0, 2), format!("checked 3 files: 2 warnings{played}"));
        assert_eq!(summary(3, 1, 0), "checked 3 files: 1 error");
    }

    #[test]
    fn a_bad_command_line_is_a_usage_error() {
        let args = |line: &str| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        for (line, says) in [
            ("", "which game?"),
            ("a.toml b.toml", "`b.toml` is a second game"),
            ("--fix a.toml", "`--fix` is not an option"),
            ("--write-shots a.toml", "`--write-shots` goes with `--shots`"),
        ] {
            let message = check(&args(line)).unwrap_err().to_string();
            assert!(
                message.starts_with("E0501: ") && message.contains(says) && message.ends_with(USAGE),
                "{message}"
            );
        }
    }
}
