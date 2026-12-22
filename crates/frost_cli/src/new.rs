//! `frost new`: start a game from a template. A template is a finished small game: a
//! folder of the engine's `fixtures/` that holds a `template.toml` with one line about
//! it. The new game is a copy of that folder, so its author changes a game that works.
//! Templates are not inside the `frost` program: a downloaded `frost` reads the `templates`
//! folder beside it, and one built by cargo the `fixtures` of its checkout.
//! `frost new --list` names them for a program, one a line.

use std::fs;
use std::path::{Path, PathBuf};

use frost_platform::slashed;

use crate::run::RunError;

const USAGE: &str =
    "Usage: frost new NAME [--template TEMPLATE] [--profile PROFILE] [--agent AGENT] [--verbose] [--no-git] | frost new --list";
/// What `frost new --help` prints.
pub(crate) const HELP: &str = "\
Usage: frost new NAME [--template TEMPLATE] [--profile PROFILE] [--agent AGENT] [--verbose] [--no-git]
       frost new --list

Makes the folder NAME as a copy of a template: a finished small game to change. Pong
when no template is named. The templates are read from the `templates` folder beside
`frost`, or else from the `fixtures` of the checkout `frost` was built in. The game's `id`
(what its saves are kept under) is made from NAME.

  --template TEMPLATE   the template to copy
  --profile PROFILE     where the game is played: desktop, phone, web or handheld.
                        Writes `profile = \"PROFILE\"` at the top of game.toml, whose
                        defaults fill in what the file leaves out (`frost reference
                        project`); with phone, the game is ready for a phone as it is
  --agent AGENT         the coding agent's harness to set the game up for: claude (the
                        default: .claude/skills and .mcp.json), codex (.agents/skills and
                        .codex/config.toml) or cursor (.cursor/skills and .cursor/mcp.json);
                        each also reads AGENTS.md. `frost skills --here --agent` adds one later
  --no-git              keep a baseline in .frost/accepted instead of making a repository
  --verbose             also name every file the agents' guides wrote
  --list                name every template, one a line: its name, a tab, and the line
                        about it from its template.toml, in the order of their names.
                        Exit status 2, and nothing listed, when there are none (E0519)";
/// The template used when none is named: the smallest whole game.
const DEFAULT: &str = "pong";
/// The file that makes a fixture a template. It is not copied.
const MARK: &str = "template.toml";

/// What `frost new` was asked.
#[derive(Debug, PartialEq, Eq)]
enum Asked {
    /// The folder to make, the template to copy, the profile to write, if any, whether
    /// to name every guide written, whether to skip git, and the harness asked for, if any.
    Make(PathBuf, String, Option<String>, bool, bool, Option<&'static str>),
    /// The templates there are.
    List,
    /// What the command takes.
    Help,
}

/// Reads the arguments that follow `frost new`.
fn parse(args: &[String]) -> Result<Asked, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let (mut folder, mut template, mut list, mut profile, mut verbose) = (None, None, false, None, false);
    let mut no_git = false;
    let mut agent = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--help" => return Ok(Asked::Help),
            "--list" => list = true,
            "--verbose" => verbose = true,
            "--no-git" => no_git = true,
            "--template" => {
                let name = rest
                    .next()
                    .ok_or_else(|| wrong("`--template` needs a template's name after it.".into()))?;
                template = Some(name.clone());
            }
            "--agent" => agent = Some(crate::skills::agent_named(rest.next(), USAGE)?.name),
            "--profile" => {
                let name = rest
                    .next()
                    .ok_or_else(|| wrong("`--profile` needs a profile's name after it.".into()))?;
                if frost_remote::Profile::named(name).is_none() {
                    return Err(wrong(format!(
                        "`--profile {name}` is not a profile: write desktop, phone, web or handheld."
                    )));
                }
                profile = Some(name.clone());
            }
            flag if flag.starts_with("--") => return Err(wrong(format!("`{flag}` is not an option here."))),
            path if folder.is_none() => folder = Some(PathBuf::from(path)),
            extra => return Err(wrong(format!("`{extra}` is a second name. One game is made at a time."))),
        }
    }
    if list {
        return match folder.is_none() && template.is_none() && profile.is_none() && !no_git && agent.is_none()
        {
            true => Ok(Asked::List),
            false => Err(wrong("`--list` names the templates and makes no game: give it alone.".into())),
        };
    }
    let folder = folder.ok_or_else(|| wrong("what is the game called? Give the folder to make.".into()))?;
    Ok(Asked::Make(folder, template.unwrap_or_else(|| DEFAULT.to_owned()), profile, verbose, no_git, agent))
}

/// Where the templates are: the `templates` folder `beside` a downloaded `frost` when it
/// is there, or else the `fixtures` of the `checkout` a `frost` built by cargo was built
/// in. A downloaded `frost` without that folder has none, and is told where they belong.
fn shelf(beside: Option<PathBuf>, checkout: Option<PathBuf>, program: &Path) -> Result<PathBuf, RunError> {
    beside
        .or_else(|| checkout.map(|root| root.join("fixtures")))
        .ok_or_else(|| RunError::NoTemplates { folder: program.join("templates") })
}

/// The templates under `fixtures`, by name, each with what its `template.toml` says
/// about it.
fn templates(fixtures: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(fixtures).into_iter().flatten().flatten() {
        let Ok(mark) = fs::read_to_string(entry.path().join(MARK)) else { continue };
        let about = mark
            .lines()
            .find_map(|line| line.trim().strip_prefix("about")?.trim_start().strip_prefix('=').map(str::trim))
            .unwrap_or_default()
            .trim_matches('"');
        found.push((entry.file_name().to_string_lossy().into_owned(), about.to_owned()));
    }
    found.sort();
    found
}

/// Whether a file or folder of a template is something a tool left there and no part of
/// the game: a name that starts with a dot (`.DS_Store`, an editor's folder), Python's
/// `__pycache__` and its `.pyc` files, a file an editor keeps beside the one it edits
/// (`main.luau~`, `.swp`), `stills`, where a template's bot puts its pictures, and
/// `saves`, where `frost dev` kept what the template's author played. Git
/// ignores most of these, so they sit in a checkout unseen; a new game gets none of them.
fn left_behind(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy();
    name.starts_with('.')
        || name == "__pycache__"
        || name == "stills"
        || name == "saves"
        || name == "Thumbs.db"
        || [".pyc", ".pyo", "~", ".swp", ".tmp", ".orig"].iter().any(|end| name.ends_with(end))
}

/// The `id` a new game in `folder` is given: its name in the letters an id may hold (a to
/// z, digits, `-`, `_`), under `com.example.`, which its author changes before it ships.
fn id_for(folder: &Path) -> String {
    let name = folder.file_name().map(|name| name.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut id: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    id.truncate(52);
    let id = id.trim_matches('-');
    format!("com.example.{}", if id.is_empty() { "game" } else { id })
}

/// What a copied text file says: the template's mentions of where it lives in the engine
/// (`inside`, like `fixtures/pong/`) taken out, so the commands its comments show are right
/// from the new game's folder, the template's own `id` made the new game's (`ids`), and
/// a recording's `engine` this engine (`engine`): the engine's own tests hold every
/// template's recording on the engine that copies it, so the new game's is this one's,
/// not that of the day the template was last recorded.
fn copied_text(text: &str, inside: &str, ids: (&str, &str), engine: &str) -> String {
    let text = text.replace(inside, "");
    let text = text.replace(&format!("id = \"{}\"", ids.0), &format!("id = \"{}\"", ids.1));
    let mut lines: Vec<String> = Vec::new();
    for line in text.split_inclusive('\n') {
        let stamped = match (line.trim_start().starts_with("replay"), line.find("engine = \"")) {
            (true, Some(at)) => {
                let value = at + "engine = \"".len();
                match line[value..].find('"') {
                    Some(end) => format!("{}{engine}{}", &line[..value], &line[value + end..]),
                    None => line.to_owned(),
                }
            }
            _ => line.to_owned(),
        };
        lines.push(stamped);
    }
    lines.concat()
}

/// Copies every file under `from` to the same place under `to`, but for the template's
/// mark and for what a tool left behind, and returns how many there were. Each text file
/// is what [`copied_text`] makes of it.
fn copy(from: &Path, to: &Path, inside: &str, ids: (&str, &str)) -> Result<usize, RunError> {
    let failed = |path: &Path, error: std::io::Error| RunError::Write {
        path: path.to_owned(),
        reason: error.to_string(),
    };
    fs::create_dir_all(to).map_err(|error| failed(to, error))?;
    let mut copied = 0;
    let mut entries: Vec<_> = fs::read_dir(from).map_err(|error| failed(from, error))?.flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if left_behind(&entry.file_name()) {
            continue;
        }
        if source.is_dir() {
            copied += copy(&source, &target, inside, ids)?;
        } else if entry.file_name() != MARK {
            let text =
                ["toml", "luau", "py"].iter().any(|kind| source.extension().is_some_and(|ext| ext == *kind));
            match fs::read_to_string(&source).ok().filter(|_| text) {
                Some(text) => fs::write(&target, copied_text(&text, inside, ids, &crate::changes::engine())),
                None => fs::copy(&source, &target).map(|_| ()),
            }
            .map_err(|error| failed(&target, error))?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Where this `frost` reads its templates. A download has them beside `frost`; a `frost` built
/// by cargo reads the checkout's, where they are the games the engine tests itself with.
fn found() -> Result<PathBuf, RunError> {
    let program = std::env::current_exe().ok().map(|program| program.canonicalize().unwrap_or(program));
    let home = program.as_deref().and_then(Path::parent).unwrap_or(Path::new("."));
    shelf(crate::players::beside("templates"), crate::players::checkout(), home)
}

/// The templates under `fixtures`: refused when there are none.
fn known(fixtures: &Path) -> Result<Vec<(String, String)>, RunError> {
    let known = templates(fixtures);
    match known.is_empty() {
        true => Err(RunError::NoTemplates { folder: fixtures.to_owned() }),
        false => Ok(known),
    }
}

/// Makes the game: a new folder that is a copy of the template in `fixtures`, with the
/// agents' guides for `agent`'s harness beside it (each named as it is written when `verbose`).
fn make(
    fixtures: &Path,
    folder: &Path,
    template: &str,
    agent: &'static crate::skills::Agent,
    verbose: bool,
) -> Result<usize, RunError> {
    let known = known(fixtures)?;
    if !known.iter().any(|(name, _)| name == template) {
        return Err(RunError::NoTemplate { name: template.to_owned(), known });
    }
    if folder.exists() {
        return Err(RunError::Exists { folder: folder.to_owned() });
    }
    let ids = (format!("com.example.{template}"), id_for(folder));
    let copied = copy(&fixtures.join(template), folder, &format!("fixtures/{template}/"), (&ids.0, &ids.1))?;
    Ok(copied + crate::skills::game(folder, Some(agent), verbose)? + 1) // The installation manifest.
}

/// Writes `profile = "NAME"` into a new game's project file, under its `scene` (or in
/// place of a `profile` line the template has), so its defaults are that profile's.
fn profiled(project: &Path, profile: &str) -> Result<(), RunError> {
    let failed =
        |error: std::io::Error| RunError::Write { path: project.to_owned(), reason: error.to_string() };
    let text = fs::read_to_string(project).map_err(failed)?;
    let line = format!("profile = \"{profile}\"");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    match lines.iter().position(|written| written.trim_start().starts_with("profile ")) {
        Some(at) => lines[at] = line,
        None => {
            let scene = lines.iter().position(|written| written.trim_start().starts_with("scene"));
            let at = scene.map_or(0, |at| at + 1);
            let said = format!("# Where the game is played: the defaults of what this file leaves out (`frost reference project`).\n{line}");
            lines.insert(at, said);
        }
    }
    fs::write(project, lines.join("\n") + "\n").map_err(failed)
}

/// Keep the finished template as the first baseline, without needing a global git identity.
fn accepted(folder: &Path, why: &str) -> Result<(), RunError> {
    let game = folder.join("game.toml");
    let session = frost_remote::Session::load(&game)?;
    crate::accepted::keep(&game, session.files(), None).map_err(|why| RunError::Says(slashed(&game), why))?;
    println!("{why}; kept the first baseline in .frost/accepted");
    Ok(())
}

/// Start a repository only outside another repository and when the author wants one.
fn baseline(folder: &Path, template: &str, no_git: bool) -> Result<(), RunError> {
    if no_git {
        return accepted(folder, "git was skipped");
    }
    let absolute = fs::canonicalize(folder).map_err(|e| RunError::Says(slashed(folder), e.to_string()))?;
    if absolute.ancestors().skip(1).any(|parent| parent.join(".git").exists()) {
        return accepted(folder, "the game is inside an existing repository");
    }
    let message = format!("new from template {template}");
    for args in [
        vec!["-c", "init.templateDir=", "init", "--quiet"],
        vec!["add", "--all"],
        vec![
            "-c",
            "user.name=Coldwave",
            "-c",
            "user.email=coldwave@localhost",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "-m",
            &message,
        ],
    ] {
        let output = std::process::Command::new("git")
            .current_dir(folder)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR")
            .args(args)
            .output();
        let why = match output {
            Ok(output) if output.status.success() => continue,
            Ok(output) => String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return accepted(folder, "git is not installed");
            }
            Err(error) => error.to_string(),
        };
        return Err(RunError::Says(
            slashed(folder),
            format!("the game was made, but its first commit could not be kept: {why}"),
        ));
    }
    println!("kept the first git commit: {message}");
    Ok(())
}

/// Runs the command.
pub(crate) fn new(args: &[String]) -> Result<(), RunError> {
    let (folder, template, profile, verbose, no_git, agent) = match parse(args)? {
        Asked::Make(folder, template, profile, verbose, no_git, agent) => {
            (folder, template, profile, verbose, no_git, agent)
        }
        Asked::Help => {
            println!("{HELP}");
            return Ok(());
        }
        Asked::List => {
            // One a line, for a program to read: the name, a tab, the line about it.
            for (name, about) in known(&found()?)? {
                println!("{name}\t{about}");
            }
            return Ok(());
        }
    };
    let agent = agent.and_then(crate::skills::Agent::named).unwrap_or(crate::skills::DEFAULT_AGENT);
    let copied = make(&found()?, &folder, &template, agent, verbose)?;
    if let Some(profile) = &profile {
        profiled(&folder.join("game.toml"), profile)?;
    }
    baseline(&folder, &template, no_git)?;
    let game = crate::next::quote(&slashed(&folder.join("game.toml")));
    println!("made {} from the template `{template}`: {copied} files", slashed(&folder));
    // What a newcomer finds in the folder and did not ask for, in a line each.
    let skills = agent.skills.split('/').next().unwrap_or(agent.skills);
    let said = match agent.mcp.split_once('/') {
        Some((folder, _)) if folder == skills => format!("AGENTS.md and {skills}/"),
        _ => format!("AGENTS.md, {skills}/ and {}", agent.mcp),
    };
    println!("  {said} are for your coding agent: what it reads to work on the game");
    if folder.join(".git").is_dir() {
        println!("  .git is a repository with the game as made, so each change can be compared with it");
    }
    println!();
    println!("try:");
    let width = game.len() + "frost export web  --out site".len();
    for (command, does) in [
        (format!("frost dev {game}"), "play it; edits show as you save"),
        (format!("frost check {game}"), "list what is wrong, playing one second"),
        (format!("frost export web {game} --out site"), "a folder any web host serves"),
    ] {
        println!("  {command:width$}   {does}");
    }
    eprintln!("next: frost dev {game}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    fn game_files() -> crate::skills::Files {
        crate::skills::game_files(&[crate::skills::DEFAULT_AGENT], &Default::default())
    }

    #[test]
    fn a_new_game_gets_the_template_s_files_and_nothing_a_tool_left_in_it() {
        let root = frost_platform::test_folder().join(format!("frost_new_unit_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let template = root.join("fixtures/toy");
        let kept = ["game.toml", "main.luau", "art/hero.png", "tools/bot.py", "sounds/hit.wav"];
        let junk = [
            ".DS_Store",
            "art/.DS_Store",
            ".vscode/settings.json",
            "tools/__pycache__/bot.cpython-314.pyc",
            "tools/bot.pyc",
            "main.luau~",
            ".main.luau.swp",
            "stills/00030-title.png",
            "art/Thumbs.db",
            "game.toml.orig",
        ];
        for file in kept.iter().chain(&junk).chain(&[MARK]) {
            let path = template.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "about = \"a toy\"\n").unwrap();
        }
        let made = root.join("mine");
        assert_eq!(
            make(&root.join("fixtures"), &made, "toy", crate::skills::DEFAULT_AGENT, false).unwrap(),
            kept.len() + game_files().len() + 1
        );
        assert_eq!(fs::read_to_string(made.join("AGENTS.md")).unwrap(), include_str!("../game-agents.md"));
        // Every template and harness file, with no folder holding only junk.
        fn walk(folder: &Path, under: &str, found: &mut Vec<String>) {
            for entry in fs::read_dir(folder).unwrap().flatten() {
                let name = format!("{under}{}", entry.file_name().to_string_lossy());
                if entry.path().is_dir() {
                    found.push(format!("{name}/"));
                    walk(&entry.path(), &format!("{name}/"), found);
                } else {
                    found.push(name);
                }
            }
        }
        let mut found = Vec::new();
        walk(&made, "", &mut found);
        found.sort();
        let mut expected = std::collections::BTreeSet::new();
        for name in kept
            .iter()
            .map(|s| (*s).to_owned())
            .chain(game_files().into_keys())
            .chain(std::iter::once(".frost-skills.json".to_owned()))
        {
            expected.insert(name.clone());
            for parent in Path::new(&name).ancestors().skip(1) {
                if !parent.as_os_str().is_empty() {
                    expected.insert(format!("{}/", slashed(parent)));
                }
            }
        }
        assert_eq!(found, expected.into_iter().collect::<Vec<_>>());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn new_takes_a_name_and_an_optional_template_or_lists_them() {
        assert_eq!(
            parse(&args("mine")).unwrap(),
            Asked::Make("mine".into(), "pong".to_owned(), None, false, false, None)
        );
        assert_eq!(
            parse(&args("mine --agent cursor")).unwrap(),
            Asked::Make("mine".into(), "pong".to_owned(), None, false, false, Some("cursor"))
        );
        assert_eq!(
            parse(&args("--template arena games/mine --verbose")).unwrap(),
            Asked::Make("games/mine".into(), "arena".to_owned(), None, true, false, None)
        );
        assert_eq!(
            parse(&args("mine --profile phone")).unwrap(),
            Asked::Make("mine".into(), "pong".to_owned(), Some("phone".to_owned()), false, false, None)
        );
        assert_eq!(
            (parse(&args("--list")).unwrap(), parse(&args("a --help")).unwrap()),
            (Asked::List, Asked::Help)
        );
        let cases = [
            ("", "what is the game called?"),
            ("a b", "`b` is a second name"),
            ("a --template", "`--template` needs a template's name"),
            ("a --from pong", "`--from` is not an option"),
            ("--list mine", "`--list` names the templates and makes no game"),
            ("--list --template pong", "give it alone"),
            ("a --profile tablet", "`--profile tablet` is not a profile"),
            ("a --agent vim", "`--agent vim` is not a harness frost sets up: write claude, codex or cursor"),
            ("a --agent", "`--agent` needs claude, codex or cursor"),
        ];
        for (line, says) in cases {
            let message = parse(&args(line)).unwrap_err().to_string();
            assert!(message.starts_with("E0501: ") && message.contains(says), "{line}: {message}");
            assert!(message.ends_with(USAGE), "{message}");
        }
    }

    #[test]
    fn a_new_game_takes_its_id_from_its_name() {
        assert_eq!(id_for(Path::new("games/My Game!")), "com.example.my-game");
        assert_eq!(id_for(Path::new("???")), "com.example.game");
        let made = copied_text(
            "id = \"com.example.embers\"\n# fixtures/embers/x\n",
            "fixtures/embers/",
            ("com.example.embers", "com.example.mine"),
            "0.5.0 r600",
        );
        assert_eq!(made, "id = \"com.example.mine\"\n# x\n");
        // A new game's recording is stamped with the engine that made it.
        let made = copied_text(
            "replay = { steps = 9, checksum = \"ab\", engine = \"0.0.1 r352\" }\n# engine = \"x\"\n",
            "fixtures/embers/",
            ("com.example.embers", "com.example.mine"),
            "0.5.0 r600",
        );
        assert_eq!(
            made,
            "replay = { steps = 9, checksum = \"ab\", engine = \"0.5.0 r600\" }\n# engine = \"x\"\n"
        );
    }

    #[test]
    fn a_downloaded_frost_without_its_templates_says_where_they_belong() {
        let home = Path::new("/opt/frost");
        let (beside, checkout) = (PathBuf::from("/opt/frost/templates"), PathBuf::from("/src/coldwave"));
        assert_eq!(shelf(Some(beside.clone()), Some(checkout.clone()), home).unwrap(), beside);
        assert_eq!(shelf(None, Some(checkout), home).unwrap(), PathBuf::from("/src/coldwave/fixtures"));
        let none = shelf(None, None, home).unwrap_err().to_string();
        assert!(none.starts_with("E0519: no templates were found in /opt/frost/templates, "), "{none}");
        // One sentence: it ends at the only full stop.
        assert_eq!(none.matches(". ").count(), 0, "{none}");
        // A folder with no template in it is the same.
        let empty = frost_platform::test_folder().join(format!("frost_new_empty_{}", std::process::id()));
        fs::create_dir_all(&empty).unwrap();
        assert!(known(&empty).unwrap_err().to_string().starts_with("E0519: "));
        assert!(make(&empty, &empty.join("mine"), "pong", crate::skills::DEFAULT_AGENT, false)
            .unwrap_err()
            .to_string()
            .starts_with("E0519: "));
        fs::remove_dir_all(&empty).unwrap();
    }

    #[test]
    fn a_profile_is_written_under_the_scene_once() {
        let root = frost_platform::test_folder().join(format!("frost_new_profile_{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let project = root.join("game.toml");
        fs::write(&project, "# A game.\nscene = \"s.toml\"\n\n[window]\nsize = [320, 180]\n").unwrap();
        profiled(&project, "phone").unwrap();
        let written = fs::read_to_string(&project).unwrap();
        assert!(
            written.starts_with("# A game.\nscene = \"s.toml\"\n# Where the game is played"),
            "{written}"
        );
        assert!(written.contains("profile = \"phone\"\n\n[window]"), "{written}");
        profiled(&project, "web").unwrap();
        let again = fs::read_to_string(&project).unwrap();
        assert_eq!(again.matches("profile =").count(), 1, "{again}");
        assert!(again.contains("profile = \"web\""));
        fs::remove_dir_all(&root).unwrap();
    }
}
