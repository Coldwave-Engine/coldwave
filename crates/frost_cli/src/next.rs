//! One useful next command after a successful command, on standard error.
//!
//! The command names its game by a path that works from the folder `frost` was run in:
//! the one the command was given, a folder's `game.toml`, or the `game.toml` here. A
//! `--json` answer keeps [`command`]'s words as they are, for the programs that read it.
use std::path::Path;

pub(crate) fn command(verb: &str) -> &'static str {
    match verb {
        "check" | "add" | "remove" => "frost test",
        "test" => "frost dev game.toml",
        "bench" => "frost profile summary game.toml",
        "sim" => "frost bench game.toml",
        "doctor" => "frost new mygame",
        "install" | "update" => "frost doctor",
        "skills" => "frost reference",
        "cook" => "frost export web game.toml --out site",
        "devices" => "frost export android game.toml --out out/android --play",
        "budgets" => "frost bench game.toml --check",
        "projects" => "frost dev game.toml",
        "run" | "dev" | "profile" | "blame" => "frost test",
        "changes" => "frost check game.toml",
        _ => "frost help",
    }
}

/// The options whose value follows them as the next argument, which is no game.
const VALUED: [&str; 8] =
    ["--out", "--input", "--against", "--set", "--steps", "--port", "--template", "--says"];

/// The first argument after the verb that is neither an option nor an option's value.
fn named(args: &[String]) -> Option<&str> {
    let valued = |at: usize| args.get(at - 1).is_some_and(|before| VALUED.contains(&before.as_str()));
    let (_, arg) = args.iter().enumerate().skip(1).find(|(at, arg)| !arg.starts_with('-') && !valued(*at))?;
    Some(arg.as_str())
}

/// The game the command was about, as a path that works from the folder `frost` runs in:
/// the project file it was given, a folder's `game.toml`, or the `game.toml` here.
/// `None` when there is no such file: a folder of many games, or none.
fn game(args: &[String]) -> Option<String> {
    let path = match named(args) {
        Some(file) if file.ends_with(".toml") => return Some(quote(file)),
        Some(folder) => Path::new(folder).join("game.toml"),
        None => Path::new("game.toml").to_path_buf(),
    };
    path.is_file().then(|| quote(&frost_platform::slashed(&path)))
}

/// [`command`] for the game the command line named: its `game.toml` is that game's path
/// from here, `frost test` tests that game alone, and with no such file the hint is the
/// command that lists the games (`frost projects`) where a file would be named.
fn here(verb: &str, args: &[String]) -> String {
    let said = command(verb);
    let game = game(args);
    match (said, game) {
        ("frost test", Some(game)) => format!("frost test {game}"),
        (said, Some(game)) => said.replace("game.toml", &game),
        (said, None) if said.contains("game.toml") => {
            match named(args).filter(|folder| !folder.ends_with(".toml")) {
                Some(folder) => format!("frost projects {} --deep", quote(folder)),
                None => "frost projects --deep".to_owned(),
            }
        }
        (said, None) => said.to_owned(),
    }
}

pub(crate) fn print(args: &[String]) {
    let Some(verb) = args.first().map(String::as_str) else { return };
    if args.iter().any(|arg| arg == "--json") {
        return;
    }
    match verb {
        "new" if args.iter().any(|arg| arg == "--list") => {
            eprintln!("next: frost new mygame");
            return;
        }
        "test" if args.iter().any(|arg| arg == "--exported") => {
            let next = crate::exported::NEXT;
            eprintln!(
                "next: {}",
                game(args).map_or_else(|| next.to_owned(), |game| next.replace("game.toml", &game))
            );
            return;
        }
        "new" | "play" | "playtest" | "serve" | "mcp" | "dap" | "profile" | "optimize" | "prove" | "land"
        | "review" | "store" => return,
        "skills" if args.iter().any(|arg| arg == "--port") => return,
        "remove" if args.get(1).is_some_and(|name| crate::parts::named(name).is_some()) => return,
        "export" => {
            let out = args
                .windows(2)
                .find(|pair| pair[0] == "--out")
                .map(|pair| pair[1].as_str())
                .unwrap_or("site");
            // The route the C# took, when Fusion declined it: last, where it is seen.
            if let Some(said) = crate::export::declined() {
                eprintln!("{said}");
            }
            if args.get(1).is_some_and(|kind| kind == "web") {
                eprintln!("next: frost play {}", quote(out));
            } else {
                eprintln!("next: frost devices");
            }
            return;
        }
        flag if flag.starts_with('-') || flag == "help" => return,
        _ => {}
    }
    eprintln!("next: {}", here(verb, args));
}

/// After a `frost test` that failed (`game`, the first that did): the command that shows
/// what changed and why, against the game as accepted when one is kept, else against git.
pub(crate) fn failed(game: &Path) {
    let against = if frost_remote::accepted_files(game, None).is_some() { " --against accepted" } else { "" };
    eprintln!("next: frost prove {}{against}", quote(&frost_platform::slashed(game)));
}

pub(crate) fn quote(value: &str) -> String {
    if !value.is_empty() && value.chars().all(|c| c.is_ascii_alphanumeric() || "./_-".contains(c)) {
        value.to_owned()
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commands_name_an_action_and_export_paths_are_shell_quoted() {
        for verb in ["check", "test", "bench", "doctor", "skills"] {
            assert!(command(verb).starts_with("frost "));
        }
        assert_eq!(quote("my site"), "'my site'");
        assert_eq!(quote("site"), "site");
        assert_eq!(quote(""), "''");
    }

    /// The hint names the game by the path the command was given, which works from the
    /// folder the command ran in, never a `game.toml` that is not there.
    #[test]
    fn a_hint_names_the_game_by_a_path_that_works_from_here() {
        let args = |line: &str| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(here("test", &args("test mygame/game.toml")), "frost dev mygame/game.toml");
        assert_eq!(here("check", &args("check mygame/game.toml")), "frost test mygame/game.toml");
        assert_eq!(
            here("bench", &args("bench --steps 9 my/demo.toml")),
            "frost profile summary my/demo.toml"
        );
        assert_eq!(
            here("blame", &args("blame g/game.toml --input g/run.toml x.T.x")),
            "frost test g/game.toml"
        );
        let spaced = ["test", "--against", "old", "my game/game.toml"].map(str::to_owned);
        assert_eq!(here("test", &spaced), "frost dev 'my game/game.toml'");
        // A folder with a game.toml names it; a folder of many games, the command that lists them.
        let folder = frost_platform::test_folder().join(format!("frost_next_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("one")).unwrap();
        std::fs::write(folder.join("one/game.toml"), "scene = \"s.toml\"\n").unwrap();
        let one = frost_platform::slashed(&folder.join("one"));
        let all = frost_platform::slashed(&folder);
        assert_eq!(
            here("test", &args(&format!("test {one}"))),
            format!("frost dev {}", quote(&format!("{one}/game.toml")))
        );
        assert_eq!(
            here("test", &args(&format!("test {all}"))),
            format!("frost projects {} --deep", quote(&all))
        );
        assert_eq!(here("check", &args(&format!("check {all}"))), "frost test");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
