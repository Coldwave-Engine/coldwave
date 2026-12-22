//! `frost new` and `frost reference` as real processes, and the first-game page done by a
//! program: what it tells a newcomer to type must work.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// A folder name that is free, under the build's own scratch folder.
fn free(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    folder
}

#[test]
fn new_copies_each_template_into_a_game_that_checks_and_runs() {
    let version = text(&frost(&["--version"]).stdout);
    let engine = version.trim_start_matches("frost ").split(" (").next().unwrap().to_owned();
    for (template, files) in [
        ("pong", 10),
        ("platformer", 23),
        ("arena", 23),
        ("breaker", 35),
        ("blank", 4),
        ("shooter", 37),
        ("ballast", 44),
        ("embers", 31),
        ("flint", 29),
    ] {
        let core =
            frost_remote::reference::skills().into_iter().filter(|(path, _)| path.starts_with("frost-core/"));
        let files = files + core.count() + 3; // The core skill, AGENTS, MCP, manifest.
        let folder = free(&format!("new-{template}"));
        let made = frost(&["new", folder.to_str().unwrap(), "--template", template]);
        assert!(made.status.success(), "{}", text(&made.stderr));
        let said = text(&made.stdout);
        assert!(said.contains(&format!("from the template `{template}`: {files} files")), "{said}");
        // What is in the folder that nobody asked for is said in a line each.
        assert!(said.contains("\n  AGENTS.md, .claude/ and .mcp.json are for your coding agent: what it reads to work on the game\n"), "{said}");
        assert!(fs::read_to_string(folder.join("AGENTS.md")).unwrap().contains("frost reference --search"));
        assert!(!folder.join("template.toml").exists(), "the mark stays with the template");

        let game = folder.join("game.toml");
        // The comments' commands are right from the new folder: no path into the engine.
        let project = fs::read_to_string(&game).unwrap();
        assert!(project.contains("frost dev game.toml\n") && !project.contains("fixtures/"), "{project}");
        // A new game's recording is stamped with the engine that made it, and a template
        // says nothing of how the engine is made.
        let replay = project.lines().find(|line| line.starts_with("replay")).unwrap_or_default();
        assert!(
            replay.is_empty() || replay.contains(&format!("engine = \"{engine}\"")),
            "{template}: {replay}"
        );
        for words in [
            "Phase 0",
            "gate game",
            "the engine's first template",
            "the engine's second template",
            "the web test",
            "for its test",
        ] {
            assert!(!project.contains(words), "{template} says {words:?}");
        }
        let checked = frost(&["check", game.to_str().unwrap()]);
        assert!(text(&checked.stdout).contains(": no problems ("), "{}", text(&checked.stdout));
        // Least of all the one a newcomer would copy: a template keeps nothing in a
        // `local` of a script that a snapshot of the game would not hold.
        assert!(!text(&checked.stdout).contains("W0309"), "{template}: {}", text(&checked.stdout));
        let run = frost(&["run", "--headless", "--steps", "120", game.to_str().unwrap()]);
        assert!(text(&run.stdout).starts_with("steps: 120\nworld checksum: "), "{}", text(&run.stderr));
    }
    // With no template named it is Pong.
    let folder = free("new-default");
    assert!(text(&frost(&["new", folder.to_str().unwrap()]).stdout).contains("from the template `pong`"));
    assert!(folder.join("pong.luau").is_file());
}

#[test]
fn new_refuses_a_folder_that_is_there_and_lists_the_templates_for_one_that_is_not() {
    let folder = free("new-taken");
    fs::create_dir_all(&folder).unwrap();
    let taken = frost(&["new", folder.to_str().unwrap()]);
    assert_eq!(taken.status.code(), Some(2));
    assert!(text(&taken.stderr).starts_with("frost new: E0514: "), "{}", text(&taken.stderr));
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0, "nothing was written into it");

    let unknown = frost(&["new", free("new-chess").to_str().unwrap(), "--template", "chess"]);
    assert_eq!(unknown.status.code(), Some(2));
    let said = text(&unknown.stderr);
    assert!(said.starts_with("frost new: E0515: there is no template `chess`."), "{said}");
    let listed: Vec<&str> = said.lines().skip(1).filter_map(|line| line.split_whitespace().next()).collect();
    assert_eq!(
        listed,
        ["arena", "ballast", "blank", "breaker", "embers", "flint", "platformer", "pong", "shooter"],
        "a fixture without the mark is not a template"
    );
    assert!(!free("new-chess").exists());
}

#[test]
fn new_lists_every_template_for_a_program_one_a_line() {
    let listed = frost(&["new", "--list"]);
    assert!(listed.status.success(), "{}", text(&listed.stderr));
    let lines: Vec<(String, String)> = text(&listed.stdout)
        .lines()
        .map(|line| {
            let (name, about) = line.split_once('\t').unwrap_or_else(|| panic!("no tab in {line:?}"));
            (name.to_owned(), about.to_owned())
        })
        .collect();
    // What is in the folder: each fixture with a template.toml, by name, and its line.
    let mut folder: Vec<(String, String)> = fs::read_dir(root().join("fixtures"))
        .unwrap()
        .flatten()
        .filter_map(|entry| {
            let mark = fs::read_to_string(entry.path().join("template.toml")).ok()?;
            let about = mark.lines().find_map(|line| line.strip_prefix("about = "))?;
            Some((entry.file_name().to_string_lossy().into_owned(), about.trim_matches('"').to_owned()))
        })
        .collect();
    folder.sort();
    assert_eq!(lines, folder);
    assert!(lines.iter().all(|(_, about)| !about.is_empty()), "every template says what it is");
    // In the order the refusal of a name that is no template gives them.
    let refused = text(&frost(&["new", free("new-list").to_str().unwrap(), "--template", "chess"]).stderr);
    let named: Vec<&str> =
        refused.lines().skip(1).filter_map(|line| line.split_whitespace().next()).collect();
    assert_eq!(named, lines.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>());
    // It makes no game, and says so to one that asks for both.
    let both = frost(&["new", "--list", free("new-both").to_str().unwrap()]);
    assert_eq!((both.status.code(), both.stdout.is_empty()), (Some(2), true));
    assert!(text(&both.stderr).contains("`--list` names the templates and makes no game"));
    assert!(!free("new-both").exists());
    // `--help` says the same of it.
    let help = frost(&["new", "--help"]);
    assert!(help.status.success() && text(&help.stdout).contains("frost new --list"));
}

/// docs/csharp.md, which the download with C# carries, says what the templates are written
/// in: a reader looks for no template in C# that `frost new` has not.
#[test]
fn the_csharp_page_says_the_templates_are_in_luau_and_they_are() {
    let page = fs::read_to_string(root().join("docs/csharp.md")).unwrap();
    assert!(page.contains("The templates are in Luau."));
    for line in text(&frost(&["new", "--list"]).stdout).lines() {
        let template = root().join("fixtures").join(line.split('\t').next().unwrap());
        let project = fs::read_to_string(template.join("game.toml")).unwrap();
        assert!(project.contains(".luau\"]") && !project.contains(".cs\""), "{line}");
    }
}

#[test]
fn reference_prints_the_checked_in_page() {
    let printed = frost(&["reference", "--all"]);
    assert!(printed.status.success());
    let page = fs::read_to_string(root().join("docs/scripting.md")).unwrap();
    assert_eq!(
        text(&printed.stdout),
        page,
        "docs/scripting.md is `frost reference --all`'s output: run `cargo run -q -p frost_cli -- reference --all > docs/scripting.md`"
    );
}

/// The code block of `language` that follows the first line holding `after`.
fn block<'a>(page: &'a str, after: &str, language: &str) -> &'a str {
    let rest = &page[page.find(after).unwrap_or_else(|| panic!("the page has no `{after}`"))..];
    let open = format!("```{language}\n");
    let start = rest.find(&open).unwrap() + open.len();
    &rest[start..start + rest[start..].find("```").unwrap()]
}

#[test]
fn the_first_game_page_s_steps_make_the_game_it_says() {
    let page = fs::read_to_string(root().join("docs/first-game.md")).unwrap();
    let folder = free("mygame");
    assert!(frost(&["new", folder.to_str().unwrap()]).status.success());
    for file in ["game.toml", "court.toml", "pong.luau", "sounds"] {
        assert!(folder.join(file).exists() && page.contains(&format!("| `{file}")), "{file}");
    }
    // Step 4's number is the one in the script.
    let script = fs::read_to_string(folder.join("pong.luau")).unwrap();
    assert!(script.contains(block(&page, "Near the top is a table", "lua").trim_end()));

    // Step 5: an entity, a script, and the project's `scripts` line.
    let scene = fs::read_to_string(folder.join("court.toml")).unwrap();
    fs::write(
        folder.join("court.toml"),
        scene + "\n" + block(&page, "at the end of `mygame/court.toml`", "toml"),
    )
    .unwrap();
    fs::write(folder.join("rally.luau"), block(&page, "`mygame/rally.luau`", "lua")).unwrap();
    let project = fs::read_to_string(folder.join("game.toml")).unwrap();
    let line = block(&page, "change the `scripts` line", "toml");
    assert!(project.contains("scripts = [\"pong.luau\"]\n"));
    fs::write(folder.join("game.toml"), project.replace("scripts = [\"pong.luau\"]\n", line)).unwrap();

    // Step 6: it checks, and the recorded match shows what the page says it shows.
    let game = folder.join("game.toml");
    let checked = frost(&["check", game.to_str().unwrap()]);
    assert!(text(&checked.stdout).contains(": no problems ("), "{}", text(&checked.stdout));
    let shot = folder.join("end.png");
    let command = block(&page, "run with no window", "sh");
    assert_eq!(command.trim(), "frost run --headless --steps 2124 --shot end.png --state mygame/game.toml");
    let (steps, state, game) = (["run", "--headless", "--steps", "2124"], "--state", game.to_str().unwrap());
    let mut run = frost(&[&steps[..], &["--shot", shot.to_str().unwrap(), state, game]].concat());
    // The picture needs a graphics adapter; the match and what it keeps do not.
    let unseen = text(&run.stderr).contains("E0201");
    if unseen {
        println!("SKIPPED the picture: this machine has no graphics adapter (E0201)");
        run = frost(&[&steps[..], &[state, game]].concat());
    }
    let printed = text(&run.stdout);
    let promised = &page[page.find("`\"rally.luau\":").unwrap() + 1..];
    let promised = &promised[..promised.find('`').unwrap()];
    assert!(printed.starts_with("steps: 2124\n") && printed.contains(promised), "{promised} in {printed}");
    assert!(unseen || shot.is_file());
}

/// The first-person walkthrough (`docs/guide/walk/first-person.md`) done by a program: its
/// table of settings is the template's `[tuning]`, default for default, and its three
/// changes, applied to a fresh `frost new --template flint` as the page says, make a game
/// that checks clean and plays the template's recorded input to its end.
#[test]
fn the_first_person_page_s_changes_make_the_game_it_says() {
    let page = fs::read_to_string(root().join("docs/guide/walk/first-person.md")).unwrap();
    let folder = free("first-person");
    let made = frost(&["new", folder.to_str().unwrap(), "--template", "flint"]);
    assert!(made.status.success(), "{}", text(&made.stderr));
    assert!(block(&page, "## 1. Make the game", "sh").contains("frost new flint --template flint"));

    // Step 3: every row of the table is a tuning entry of the template with that default.
    let project = fs::read_to_string(folder.join("game.toml")).unwrap();
    let rows: Vec<&str> = page.lines().filter(|line| line.starts_with("| `")).collect();
    assert_eq!(
        rows.len(),
        project
            .split("\n[tuning]\n")
            .nth(1)
            .unwrap()
            .split("\n\n")
            .next()
            .unwrap()
            .lines()
            .filter(|l| l.contains(" = { value = "))
            .count()
    );
    for row in rows {
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        let entry = format!("{} = {{ value = {},", cells[1].trim_matches('`'), cells[2]);
        assert!(project.contains(&entry), "the table's `{row}` is not the template's: no `{entry}`");
    }

    // Step 4: the rate and recoil lines in place of the template's.
    let mut project = project;
    for line in block(&page, "## 4. A heavier pistol", "toml").lines() {
        let name = line.split(" = ").next().unwrap();
        let old = project.lines().find(|old| old.starts_with(&format!("{name} = "))).unwrap().to_owned();
        project = project.replace(&old, line);
    }
    fs::write(folder.join("game.toml"), &project).unwrap();

    // Step 5: four waves, and two targets of the fourth; step 6: new cover.
    let script = fs::read_to_string(folder.join("main.luau")).unwrap();
    let waves = block(&page, "## 5. A wave of your own", "lua");
    assert!(script.contains("local WAVES = 3\n"));
    fs::write(folder.join("main.luau"), script.replace("local WAVES = 3\n", waves)).unwrap();
    let yard = fs::read_to_string(folder.join("yard.toml")).unwrap();
    let targets = block(&page, "add two targets of the fourth wave", "toml");
    let cover = block(&page, "## 6. New cover", "toml");
    fs::write(folder.join("yard.toml"), yard + "\n" + targets + "\n" + cover).unwrap();

    let game = folder.join("game.toml");
    let checked = frost(&["check", game.to_str().unwrap()]);
    assert!(text(&checked.stdout).contains(": no problems ("), "{}", text(&checked.stdout));
    let run = frost(&["run", "--headless", "--steps", "1380", "--state", game.to_str().unwrap()]);
    let printed = text(&run.stdout);
    assert!(printed.starts_with("steps: 1380\n"), "{printed}{}", text(&run.stderr));
    // The heavier pistol and the wall in front of the start change the round the recording
    // plays, so it ends elsewhere: it plays to its last step with no error, the round on.
    assert!(printed.contains("\"mode\":\"") && printed.contains("\"wave\":"), "{printed}");
}

/// `fixtures/kit.luau` is the one source of the script library the templates share.
/// Each template carries a copy, so it runs and is copied as a folder by itself; this
/// keeps every copy the source, byte for byte. Change the source, then copy it over.
#[test]
fn every_template_s_kit_is_the_one_kit() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let source = fs::read(fixtures.join("kit.luau")).unwrap();
    let mut copies = 0;
    for entry in fs::read_dir(&fixtures).unwrap().flatten() {
        let Ok(copy) = fs::read(entry.path().join("kit.luau")) else { continue };
        assert!(copy == source, "{} differs from fixtures/kit.luau", entry.path().join("kit.luau").display());
        copies += 1;
    }
    assert_eq!(copies, 4, "the platformer's, the arena game's, the brick breaker's and Ballast's");
}

/// `fixtures/figure/art/figure.gltf` (written by its `make.py`) is the one source of the
/// engine's person, as `kit.luau` is of the script library: a template or a fixture that
/// carries the figure carries a copy of it, byte for byte, anywhere under its folder.
/// Change the source (make.py), then copy it over.
#[test]
fn every_copy_of_the_figure_is_the_one_figure() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let home = fixtures.join("figure").join("art").join("figure.gltf");
    let source = fs::read(&home).unwrap();
    fn under(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() && !entry.file_name().to_string_lossy().starts_with('.') {
                under(&path, found);
            } else if path.file_name().is_some_and(|name| name == "figure.gltf") {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    under(&fixtures, &mut found);
    assert!(found.contains(&home), "{found:?}");
    for copy in found.iter().filter(|copy| **copy != home) {
        assert!(
            fs::read(copy).unwrap() == source,
            "{} differs from fixtures/figure/art/figure.gltf",
            copy.display()
        );
    }
}

/// `frost reference --types` is a Luau definitions file: for every template and with no
/// game at all, every type in it is read by Luau's own parser, and a game's own
/// components are in it with their fields' types.
#[test]
fn reference_types_is_a_definitions_file_luau_reads_with_the_game_s_components() {
    let bare = frost(&["reference", "--types"]);
    assert!(bare.status.success(), "{}", text(&bare.stderr));
    let bare = text(&bare.stdout);
    frost_script::check_definitions(&bare).unwrap();
    assert!(bare.starts_with(frost_script::TYPES) && !bare.contains("\"Player\""), "{bare}");
    assert!(bare.contains("export type Ease = \"linear\" | "), "{bare}");

    for game in [
        "2d",
        "anim",
        "arena",
        "ballast",
        "blank",
        "breaker",
        "embers",
        "flint",
        "platformer",
        "pong",
        "shooter",
    ] {
        let path = root().join("fixtures").join(game).join("game.toml");
        let printed = frost(&["reference", "--types", path.to_str().unwrap()]);
        assert!(printed.status.success(), "{game}: {}", text(&printed.stderr));
        let types = text(&printed.stdout);
        frost_script::check_definitions(&types).unwrap_or_else(|error| panic!("{game}: {error}"));
        assert!(types.len() > bare.len(), "{game} has components of its own");
    }

    let types = text(
        &frost(&["reference", "--types", root().join("fixtures/2d/game.toml").to_str().unwrap()]).stdout,
    );
    for line in [
        "export type Player = { grounded: boolean?, vy: number? }",
        "    Player: Player?,",
        "    & ((entity: Entity, component: \"Player\", field: \"vy\") -> number)",
        "    & ((entities: {Entity}, component: \"Player\", field: \"vy\", values: buffer) -> ())",
        "    & ((entity: Entity, component: \"Player\", field: \"grounded\", value: boolean) -> ())",
        "    & ((entity: Entity, component: \"Sprite\", field: \"image\" | \"frame\") -> string)",
    ] {
        assert!(types.lines().any(|found| found == line), "missing `{line}` in:\n{types}");
    }
    assert!(types.contains("\"Player.vy\""), "numeric query selectors come from schemas");
    assert!(!types.contains("\"Player.grounded\""), "boolean fields are scalar only");

    // A declaration's comment is a `---` one directly above it, and nothing else is.
    let lines: Vec<&str> = types.lines().collect();
    for (at, line) in lines.iter().enumerate() {
        let declares = line.starts_with("declare ") || line.starts_with("export type ");
        assert!(!declares || lines[at - 1].starts_with("--- "), "no doc comment above `{line}`");
        let plain = line.trim_start().starts_with("-- ");
        assert!(!plain || at < 7, "a plain comment below the heading, which no editor shows: `{line}`");
    }
    assert!(types.contains("\ndeclare function library(name: string): any\n"), "2d has no library");

    // A game's library has the type of the table it returns: the names that are in it
    // when it has run, each function's parameters by name, and its comment.
    let types = text(
        &frost(&["reference", "--types", root().join("fixtures/platformer/game.toml").to_str().unwrap()])
            .stdout,
    );
    for line in [
        "export type Library1_kit_luau = {",
        "    --- `value` moved toward `target` by at most `by`, never past it.",
        "    approach: (value: any, target: any, by: any) -> ...any,",
        "    ease: {",
        "        out_back: (t: any) -> ...any,",
        "declare library: ((name: \"kit.luau\") -> Library1_kit_luau)",
        "    & ((name: string) -> any)",
    ] {
        assert!(types.lines().any(|found| found == line), "missing `{line}` in:\n{types}");
    }
    assert!(!types.contains("byte_at"), "a local function of the library is not in its table");

    let refused = frost(&["reference", "--kinds"]);
    assert_eq!(refused.status.code(), Some(2));
    let missing = frost(&["reference", "--types", "no-such/game.toml"]);
    assert!(!missing.status.success() && text(&missing.stderr).contains("E04"), "{}", text(&missing.stderr));
}

/// A template is what a new game starts as, so none may be too loud: the sound of each
/// one's recorded game, as `frost run --wav` writes it, never reaches full scale (no
/// moment is cut off, W0438) and keeps a little room under it. A sound that is turned
/// up, or one more that plays over the rest, fails here and is turned down in the
/// template (`sound.effects`, a sound's `volume`), not by raising this.
#[test]
fn every_template_s_recorded_game_sounds_without_clipping_and_peaks_under_0_95() {
    let fixtures = root().join("fixtures");
    let (mut heard, mut loud) = (0, Vec::new());
    for entry in fs::read_dir(&fixtures).unwrap().flatten() {
        let (folder, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if !folder.join("template.toml").is_file() {
            continue;
        }
        let game = folder.join("game.toml");
        let project = fs::read_to_string(&game).unwrap();
        // replay = { steps = 2124, checksum = "..." }
        let steps = project.lines().find_map(|line| {
            let written = line.strip_prefix("replay = { steps = ")?;
            Some(written.split(',').next()?.trim().to_owned())
        });
        let steps = steps.unwrap_or_else(|| panic!("the template `{name}` has no recorded game"));
        let wav = free(&format!("loud-{name}.wav"));
        let run = frost(&[
            "run",
            "--headless",
            "--steps",
            &steps,
            "--wav",
            wav.to_str().unwrap(),
            game.to_str().unwrap(),
        ]);
        let (said, warned) = (text(&run.stdout), text(&run.stderr));
        assert!(run.status.success(), "{name}: {warned}");
        let peak: f32 = said.lines().find_map(|line| line.strip_prefix("peak: ")).unwrap().parse().unwrap();
        println!("{name}: {steps} steps, peak {peak}");
        if warned.contains("W0438") || peak >= 0.95 {
            loud.push(format!("the template `{name}` peaks at {peak} of full scale in its recorded game"));
        }
        let _ = fs::remove_file(wav);
        heard += 1;
    }
    assert!(heard >= 7, "the templates were found: {heard}");
    assert!(loud.is_empty(), "{}", loud.join("\n"));
}

#[test]
fn new_keeps_a_baseline_without_a_manual_commit() {
    // Outside every repository, so that `frost new` starts one: the build's folder may be in
    // a checkout (the gate's is), so this test alone writes in the system's folder.
    let folder = std::env::temp_dir().join(format!("frost-new-baseline-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let made = Command::new(env!("CARGO_BIN_EXE_frost"))
        .env("GIT_DIR", folder.join("wrong-repository"))
        .env("GIT_INDEX_FILE", folder.join("wrong-index"))
        .args(["new", folder.to_str().unwrap(), "--profile", "phone"])
        .output()
        .unwrap();
    assert!(made.status.success(), "{}", text(&made.stderr));
    assert!(
        text(&made.stdout).contains(
            "\n  .git is a repository with the game as made, so each change can be compared with it\n"
        ),
        "{}",
        text(&made.stdout)
    );
    let head = Command::new("git").current_dir(&folder).args(["show", "HEAD:game.toml"]).output().unwrap();
    assert!(head.status.success(), "{}", text(&head.stderr));
    assert!(text(&head.stdout).contains("profile = \"phone\""));
    let status = Command::new("git").current_dir(&folder).args(["status", "--porcelain"]).output().unwrap();
    assert!(status.stdout.is_empty(), "{}", text(&status.stdout));
    let _ = fs::remove_dir_all(&folder);
}

/// The second game is made inside a repository this test makes for it: where the build's
/// folder is (in a checkout, as the gate's, or outside every repository, as a builder's)
/// decides nothing. Each game says why it has no repository of its own.
#[test]
fn new_can_skip_git_and_keeps_an_enclosing_repository() {
    let enclosing = free("new-enclosing");
    fs::create_dir_all(&enclosing).unwrap();
    let init = Command::new("git")
        .current_dir(&enclosing)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .args(["-c", "init.templateDir=", "init", "--quiet"])
        .output()
        .unwrap();
    assert!(init.status.success(), "{}", text(&init.stderr));
    for (folder, flags, why) in [
        (free("new-no-git"), vec!["--no-git"], "git was skipped"),
        (enclosing.join("game"), vec![], "the game is inside an existing repository"),
    ] {
        let made = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["new", folder.to_str().unwrap()])
            .args(flags)
            .output()
            .unwrap();
        assert!(made.status.success(), "{}", text(&made.stderr));
        assert!(text(&made.stdout).contains(why), "{why}: {}", text(&made.stdout));
        assert!(!folder.join(".git").exists());
        assert!(
            !text(&made.stdout).contains(".git is a repository"),
            "no repository is named: {}",
            text(&made.stdout)
        );
        assert!(folder.join(".frost/accepted/game/manifest.json").is_file());
    }
    assert!(enclosing.join(".git").is_dir(), "the enclosing repository is still there");
}

/// A template is a newcomer's first game, played with a mouse or a finger as often as with
/// keys: every one whose scenes have an interface `Button` gives the pointer's place to
/// actions (`[input] pointer`) and names the action that presses a node (`[ui] press`),
/// or a click and a tap on its buttons do nothing (the 3D template's START did not).
#[test]
fn every_template_with_a_button_lets_the_pointer_press_it() {
    let fixtures = root().join("fixtures");
    let mut buttoned = Vec::new();
    for entry in fs::read_dir(&fixtures).unwrap().flatten() {
        let (folder, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if !folder.join("template.toml").is_file() {
            continue;
        }
        let scenes = fs::read_dir(&folder).unwrap().flatten().filter(|file| {
            file.path().extension().is_some_and(|end| end == "toml")
                && fs::read_to_string(file.path())
                    .is_ok_and(|text| text.lines().any(|line| line.starts_with("Button = ")))
        });
        if scenes.count() == 0 {
            continue;
        }
        let project = fs::read_to_string(folder.join("game.toml")).unwrap();
        let ui = project.split("\n[ui]\n").nth(1).map(|rest| rest.split("\n[").next().unwrap_or(rest));
        assert!(
            project.lines().any(|line| line.starts_with("pointer = {")),
            "{name}: a Button, and no `[input] pointer`"
        );
        assert!(
            ui.is_some_and(|ui| ui.lines().any(|line| line.starts_with("press = "))),
            "{name}: a Button, and no `[ui] press`"
        );
        buttoned.push(name);
    }
    buttoned.sort();
    assert_eq!(buttoned, ["ballast", "embers", "flint"], "the templates with a menu or a START");
}
