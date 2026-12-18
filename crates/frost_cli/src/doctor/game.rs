//! The checks of a game (`frost doctor GAME.toml`): whether it loads, its recording, the
//! engine that wrote it, what agents are given (.mcp.json, skills), its C# and whether it
//! can be exported from here. The game is read, never written: the recording is played
//! by `frost test` with the cook cache off, so nothing is cooked into it either.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use frost_platform::slashed;

use super::env::Ran;
use super::machine;
use super::{fix, ok, skip, warn, Check, Env, Of, Phone};

/// A game named to the doctor.
pub(crate) struct Game {
    /// Its project file, absolute.
    pub(crate) file: PathBuf,
    /// The folder the project file is in.
    pub(crate) folder: PathBuf,
    /// The project file's text.
    pub(crate) text: String,
    loaded: OnceLock<Loaded>,
}

/// What loading the game said, as `frost check` says it.
#[derive(Clone, Debug)]
pub(crate) struct Loaded {
    pub(crate) errors: usize,
    pub(crate) warnings: usize,
    /// The first error's words (else the first warning's), on one line.
    pub(crate) first: Option<String>,
}

impl Game {
    /// The game whose project file is `file`, when it can be read.
    pub(crate) fn read(file: &Path) -> Option<Self> {
        let file = file.canonicalize().ok()?;
        let text = std::fs::read_to_string(&file).ok()?;
        let folder = file.parent()?.to_owned();
        Some(Game { file, folder, text, loaded: OnceLock::new() })
    }

    /// Its path, for a message and a command.
    pub(crate) fn shown(&self) -> String {
        slashed(&self.file)
    }

    /// Whether it is made for `phone`: its project plays as a phone's (`profile = "phone"`)
    /// or has that phone's own table (`[android]`, `[ios]`), read off the text.
    pub(crate) fn made_for(&self, phone: Phone) -> bool {
        let mut table = "";
        for line in self.text.lines().map(str::trim) {
            if let Some(header) = line.strip_prefix('[') {
                table = header.trim_start_matches('[').split([']', '.']).next().unwrap_or_default().trim();
                if table == phone.word() {
                    return true;
                }
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) =
                (key.trim(), value.split('#').next().unwrap_or_default().trim().trim_matches(['"', '\'']));
            if table.is_empty() && (key == phone.word() || (key == "profile" && value == "phone")) {
                return true;
            }
        }
        false
    }

    /// Loads it once, as `frost check` does; the checks that want it wait for it.
    pub(crate) fn loaded(&self) -> &Loaded {
        self.loaded.get_or_init(|| {
            let (problems, _) = frost_remote::Session::check(&self.file);
            let errors = problems.iter().filter(|problem| problem.error).count();
            let first = problems.iter().find(|problem| problem.error).or(problems.first());
            Loaded {
                errors,
                warnings: problems.len() - errors,
                first: first.map(|problem| problem.message.lines().next().unwrap_or_default().to_owned()),
            }
        })
    }

    /// The value of `key` in the project file's `replay` (`steps`, `checksum`, `engine`).
    pub(crate) fn replay(&self, key: &str) -> Option<String> {
        let mut lines = self.text.lines().map(str::trim);
        let inline = lines.clone().find_map(|line| {
            let rest = line.strip_prefix("replay")?.trim_start().strip_prefix('=')?;
            Some(rest.trim().to_owned())
        });
        let table = || -> Option<String> {
            lines.find(|line| *line == "[replay]")?;
            Some(lines.take_while(|line| !line.starts_with('[')).collect::<Vec<_>>().join(", "))
        };
        let body = inline.or_else(table)?;
        let after = body.split(key).skip(1).find_map(|rest| rest.trim_start().strip_prefix('='))?;
        let value = after.trim_start();
        match value.strip_prefix('"') {
            Some(quoted) => Some(quoted.split('"').next()?.to_owned()),
            None => Some(value.split(|c: char| c == ',' || c == '}' || c.is_whitespace()).next()?.to_owned()),
        }
    }

    /// Whether the project file holds a recording (`recording = ...`).
    pub(crate) fn recorded(&self) -> bool {
        self.text.lines().any(|line| {
            line.trim_start().strip_prefix("recording").is_some_and(|rest| rest.trim_start().starts_with('='))
        })
    }
}

/// The game, which these checks are only run with.
fn the(game: Option<&Game>) -> &Game {
    game.expect("a game's check is run only with a game")
}

pub(crate) const CHECK: Check = Check {
    name: "check",
    of: Of::Game,
    instead: "frost check {game}",
    why: "Whether the game loads, as `frost check` says it: its project file, scenes, scripts (C# compiled too), pictures and models, each problem with its file and line. An error is what makes `frost dev`, `frost run` and an export refuse the game; a warning is probably a mistake. The doctor gives the count and the first; `frost check` lists them all.",
    run: |_, game| {
        let game = the(game);
        let loaded = game.loaded();
        let first = loaded.first.clone().unwrap_or_default();
        match (loaded.errors, loaded.warnings) {
            (0, 0) => ok("loads: no problem (frost check)"),
            (0, warnings) => ok(format!("loads, with {warnings} warning{}: {first}", if warnings == 1 { "" } else { "s" })),
            (errors, _) => fix(
                format!("does not load: {errors} error{}, first {first}", if errors == 1 { "" } else { "s" }),
                format!("frost check \"{}\"", game.shown()),
            ),
        }
    },
};

pub(crate) const DISPLAY: Check = Check {
    name: "display",
    of: Of::Game,
    instead: "frost check {game}",
    why: "What the game's project file asks of the display: the most pictures drawn a second (`[window] fps`; 0 or left out: as many as the display shows), whether a picture waits its turn for the display (`[window] vsync`), and how large a 3D game's scene is drawn (`[render] scale`, 0.5 to 1 of the frame each way, the interface over it at the frame's own pixels). A script may ask for another cap or scale while the game runs (`frame.fps`, `frame.scale`); `game.info` and `profile.summary` say what is in force then. The steps are sixty a second under any of them. A frame time measured here is under these: a cap of 30 makes a 33 ms frame of any amount of work.",
    run: |_, game| match frost_remote::display_asked(&the(game).text) {
        Some((display, vsync)) => ok(format!(
            "{}, {}, scene at scale {}",
            match display.fps {
                0 => "no cap on pictures".to_owned(),
                fps => format!("at most {fps} pictures a second"),
            },
            if vsync { "each waits for the display (vsync)" } else { "shown as drawn (no vsync)" },
            display.scale
        )),
        None => skip("the project file does not read: see check"),
    },
};

pub(crate) const RECORDING: Check = Check {
    name: "recording",
    of: Of::Game,
    instead: "frost test {game}",
    why: "A game's recording (`recording` in the project file) is input played back, and its `replay` what that comes to: `frost test` plays it and holds the game to the checksum and the shots. The doctor runs `frost test` (with the cook cache off, so nothing is written) when it finishes in the doctor's time, else says to. A recording that no longer holds means the game behaves differently than when it was written: `frost test` says where, and `frost changes` what the engine changed since.",
    run: |env, game| {
        let game = the(game);
        if !game.recorded() {
            return warn(
                "no recording: frost test has no run to hold the game to",
                Some(format!("keep a run's input (input.history) as `recording`, then `frost test --write \"{}\"`", game.shown())),
            );
        }
        let Some(steps) = game.replay("steps") else {
            return fix(
                "a recording but no `replay`: what it comes to is not written",
                format!("frost test --write \"{}\"", game.shown()),
            );
        };
        // Played at once, beside the game's own check: a game that does not load fails here too.
        let file = game.file.to_string_lossy().into_owned();
        match env.run_with(&env.program, &["test", &file], &[("FROST_CACHE", "off")]) {
            Ran::Done { ok: true, .. } => ok(format!("{steps} steps replay to their checksum (frost test passes)")),
            Ran::Done { ok: false, out, err } => {
                let said = format!("{out}\n{err}");
                let first = said.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("it fails").to_owned();
                fix(format!("frost test fails: {first}"), format!("frost test \"{}\"", game.shown()))
            }
            Ran::Late => skip(format!(
                "{steps} steps take longer than {:.1} s to replay: run `frost test \"{}\"`",
                env.patience.as_secs_f32(),
                game.shown()
            )),
            Ran::Missing => skip("this frost could not be started again to replay it"),
        }
    },
};

pub(crate) const PIN: Check = Check {
    name: "pin",
    of: Of::Game,
    instead: "frost changes",
    why: "`frost test --write` writes the engine that wrote a replay beside its checksum (engine = \"0.0.1 r27\": the version and the revision, which counts CHANGES.md's entries). A replay from an older revision may not hold on this frost: `frost changes 27` prints what changed since, each with what to write for the old behaviour. One from a newer frost than this one was made by an engine this one does not know: update frost.",
    run: |_, game| {
        let game = the(game);
        let Some(engine) = game.replay("engine") else {
            return match game.replay("steps") {
                Some(_) => skip("the replay names no engine (frost test --write writes it)"),
                None => skip("no replay (see recording)"),
            };
        };
        let ours = crate::changes::revision();
        let theirs = engine.rsplit_once(" r").and_then(|(_, revision)| revision.parse::<usize>().ok());
        match theirs {
            None => skip(format!("the replay's engine \"{engine}\" names no revision")),
            Some(theirs) if theirs == ours => ok(format!("written by this frost's revision (r{ours})")),
            Some(theirs) if theirs < ours => ok(format!(
                "written by r{theirs}; this frost is r{ours}: {} changes since (`frost changes {theirs}`)",
                ours - theirs
            )),
            Some(theirs) => fix(
                format!("written by r{theirs}, newer than this frost (r{ours})"),
                "take a frost of that revision or later (`frost --version` says which this is)",
            ),
        }
    },
};

/// How to write the game's harness files again.
fn here(env: &Env, game: &Game) -> String {
    format!("cd \"{}\" && \"{}\" skills --here", slashed(&game.folder), slashed(&env.program))
}

pub(crate) const MCP: Check = Check {
    name: "mcp",
    of: Of::Machine,
    instead: "cat .mcp.json",
    why: "A game's .mcp.json tells an agent's harness (Claude Code, and others that read it) how to start `frost mcp game.toml`. It must name frost by its absolute path: a relative or bare `frost` breaks when the game is copied, or the harness starts with another PATH or folder (the agent audit found this). `frost skills --here` writes it with this frost's path, and writes it again only when it was not edited since. With no game named, there is none to look at.",
    run: |env, game| {
        let Some(game) = game else { return skip("no game named: `frost doctor GAME.toml` checks its .mcp.json") };
        // Another harness's file is held to the bytes this frost writes for it.
        let agents = crate::skills::agents_of(&game.folder, None);
        let (claude, others): (Vec<&crate::skills::Agent>, Vec<_>) = agents.into_iter().partition(|agent| agent.mcp == ".mcp.json");
        for agent in &others {
            if std::fs::read_to_string(game.folder.join(agent.mcp)).ok() != Some(agent.server()) {
                return warn(
                    format!("{} is not what this frost writes for {}: it may run another frost", agent.mcp, agent.title),
                    Some(here(env, game)),
                );
            }
        }
        if claude.is_empty() {
            let named: Vec<_> = others.iter().map(|agent| agent.mcp).collect();
            return ok(format!("{} runs this frost by its absolute path", named.join(" and ")));
        }
        let file = game.folder.join(".mcp.json");
        let Ok(text) = std::fs::read_to_string(&file) else {
            return warn("no .mcp.json: an agent's harness is not told how to start frost mcp", Some(here(env, game)));
        };
        let edited = !crate::skills::installed_as_written(&game.folder, ".mcp.json");
        let again = |problem: String| match edited {
            false => fix(problem, here(env, game)),
            true => fix(problem, format!("in .mcp.json (edited, so frost skills keeps it), set \"command\": \"{}\"", slashed(&env.program))),
        };
        let Ok(read) = serde_json::from_str::<serde_json::Value>(&text) else {
            return again(format!("{} is not JSON", slashed(&file)));
        };
        let servers = read["mcpServers"].as_object().into_iter().flatten();
        let server = servers
            .map(|(_, server)| server)
            .find(|server| server["args"].as_array().is_some_and(|args| args.first().and_then(|arg| arg.as_str()) == Some("mcp")));
        let Some(server) = server else { return again(".mcp.json names no server that runs `frost mcp`".to_owned()) };
        let command = server["command"].as_str().unwrap_or_default();
        let path = Path::new(command);
        if !path.is_absolute() {
            return again(format!(
                ".mcp.json runs \"{command}\", not an absolute path: a copy of the game, or a harness with another PATH, does not find it"
            ));
        }
        if !path.is_file() {
            return again(format!(".mcp.json runs {command}, which is not there (frost moved?)"));
        }
        let played = server["args"].as_array().and_then(|args| args.get(1)?.as_str()).unwrap_or_default();
        if !played.is_empty() && !game.folder.join(played).is_file() && !Path::new(played).is_file() {
            return again(format!(".mcp.json plays {played}, which is not beside it"));
        }
        let this = path.canonicalize().is_ok_and(|real| real == env.program);
        match this {
            true => ok(format!(".mcp.json runs this frost by its absolute path, playing {played}")),
            false => warn(format!(".mcp.json runs another frost: {command}"), Some(here(env, game))),
        }
    },
};

pub(crate) const SKILLS: Check = Check {
    name: "skills",
    of: Of::Game,
    instead: "frost skills --here",
    why: "`frost skills --here` installs, beside game.toml, the reference skills an agent reads (.claude/skills), AGENTS.md and .mcp.json, keeping what it wrote in .frost-skills.json. Each frost writes its own reference: skills from an older frost describe an engine that has changed. The doctor works out what `frost skills --here` would do now, writing nothing: how many files it would write or update, and how many it would keep because they were edited.",
    run: |env, game| {
        let game = the(game);
        let pending = crate::skills::pending(&game.folder);
        if !pending.installed {
            return warn("no skills installed (no .frost-skills.json): agents get no reference", Some(here(env, game)));
        }
        let kept = match pending.kept {
            0 => String::new(),
            n => format!("; {n} edited, which it keeps"),
        };
        match pending.writes + pending.removes {
            0 => ok(format!("skills, AGENTS.md and .mcp.json are this frost's ({} files{kept})", pending.current)),
            n => warn(
                format!("frost skills --here would change {n} file{} (from another frost){kept}", if n == 1 { "" } else { "s" }),
                Some(here(env, game)),
            ),
        }
    },
};

/// The C# scripts under `folder` (not in what .NET builds into, `bin/` and `obj/`).
fn csharp_files(folder: &Path) -> usize {
    let mut found = 0;
    let mut waiting = vec![(folder.to_owned(), 0)];
    while let Some((folder, depth)) = waiting.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            match entry.file_type() {
                Ok(kind)
                    if kind.is_dir()
                        && depth < 6
                        && !name.starts_with('.')
                        && name != "bin"
                        && name != "obj" =>
                {
                    waiting.push((entry.path(), depth + 1))
                }
                Ok(kind) if kind.is_file() && name.ends_with(".cs") => found += 1,
                _ => {}
            }
        }
    }
    found
}

pub(crate) const CSHARP: Check = Check {
    name: "csharp",
    of: Of::Game,
    instead: "frost check {game}",
    why: "A game with scripts in C# is compiled when it loads, by the frost download with C# (+csharp +dotnet) and the .NET SDK 10 or later (see dotnet). The doctor counts the game's .cs files and, when there are some, says whether this frost can compile them and whether they did (the game's check). Play, bench and export use Release optimisation; the debugger uses Debug. Both retain portable symbols before export.",
    run: |env, game| {
        let game = the(game);
        let files = csharp_files(&game.folder);
        if files == 0 {
            return skip("no C# scripts: the game is Luau");
        }
        if !cfg!(feature = "dotnet") {
            return fix(
                format!("{files} C# scripts, and this frost compiles no C#"),
                "take the frost download whose name ends in -csharp, or build frost with `--features dotnet`",
            );
        }
        if env.find("dotnet").is_none() {
            return fix(format!("{files} C# scripts and no .NET SDK (see dotnet)"), "install the .NET SDK 10 or later from https://dot.net");
        }
        match game.loaded().errors {
            0 => ok(format!("{files} C# scripts compile: Release (optimised); debugger: Debug")),
            _ => fix(format!("{files} C# scripts; the game does not load (see check)"), format!("frost check \"{}\"", game.shown())),
        }
    },
};

pub(crate) const EXPORT: Check = Check {
    name: "export",
    of: Of::Game,
    instead: "frost doctor --why export",
    why: "Whether `frost export` can make the game here for each place it plays: desktop and the web from the players beside frost (or, from a checkout, built with Rust and Emscripten), iOS from a checkout on a Mac with Xcode, Android from a checkout with the SDK, the NDK and Java. Each missing piece is its own check above, with its fix; this line puts them together for the game.",
    run: |env, game| {
        let game = the(game);
        if game.loaded().errors > 0 {
            return skip("the game does not load (see check)");
        }
        let checkout = env.checkout.is_some();
        let desktop = match machine::shipped(env) {
            Some(shipped) => shipped.of(env!("FROST_SOURCE")),
            None => checkout,
        };
        let web = machine::web_players(env) || (checkout && env.find("emcc").is_some());
        let xcode = env.os == "macos" && xcode_chosen(env);
        let android_sdk = machine::android_sdk(env);
        let ndk = env.folder("ANDROID_NDK_HOME").is_some()
            || android_sdk.as_ref().is_some_and(|sdk| crate::export::newest(&sdk.join("ndk"), |folder| folder.join("toolchains").is_dir()).is_some());
        let mut ready = Vec::new();
        let mut not = Vec::new();
        let mut tell = |name: &str, missing: Option<&str>| match missing {
            None => ready.push(name.to_owned()),
            Some(missing) => not.push(format!("{name} ({missing})")),
        };
        tell("desktop", (!desktop).then_some("see players"));
        tell("web", (!web).then_some(if checkout { "see emsdk" } else { "see players" }));
        tell(
            "iOS",
            match () {
                _ if env.os != "macos" => Some("a Mac"),
                _ if !checkout => Some("the engine's source"),
                _ if !xcode => Some("see xcode"),
                _ => None,
            },
        );
        tell(
            "Android",
            match () {
                _ if !checkout => Some("the engine's source"),
                _ if android_sdk.is_none() => Some("see android-sdk"),
                _ if !ndk => Some("see ndk"),
                _ => None,
            },
        );
        let ready_said = match ready.is_empty() {
            true => "nothing".to_owned(),
            false => ready.join(", "),
        };
        match not.is_empty() {
            true => ok(format!("exports from here to {ready_said}")),
            false => warn(format!("exports from here to {ready_said}; not to {}", not.join(", ")), None),
        }
    },
};

/// Whether Xcode (not only its command line tools) is chosen.
fn xcode_chosen(env: &Env) -> bool {
    if env.var("DEVELOPER_DIR").is_some() {
        return true;
    }
    matches!(env.run("xcode-select", &["-p"]), Ran::Done { ok: true, out, .. } if !out.contains("CommandLineTools"))
}
