//! A game in C# that is not Fusion's, in a real browser. Its scripts run in a .NET runtime
//! the page loads beside the player (`frost export web`, with no variable set), and the game
//! played on its recording comes to the run checksum a desktop's .NET comes to: every world
//! from the start to the step held at.
//!
//! The browser tests run when asked for, as the others do (`FROST_WEB_TESTS=1`, the
//! Emscripten SDK, headless Chrome), with a `frost` built with `--features dotnet` and
//! `FROST_CSHARP_WEB_PACKAGES` naming the folder of the three packages the export reads
//! (`frost_script`'s `csharp/web.rs`): a `frost` built by cargo has no `csharp-web` folder
//! beside it, as a download has, and the tests fetch nothing. Without them each prints `SKIPPED` and passes, unless
//! `FROST_CSHARP_WEB_REQUIRED=1`, with which it fails.

mod browser;
mod devtools;
mod nameless;
mod page;
// `frost dev --web` of a game in C#: a saved script reaches the tab as it plays.
#[path = "web_csharp/dev.rs"]
mod dev;

use browser::*;

/// What a test of a game in C# in a browser has not got, each thing by its name: the web
/// tests asked for, a `frost` that compiles C#, and the folder of the three packages.
fn missing() -> Vec<&'static str> {
    let mut missing = Vec::new();
    if !std::env::var_os("FROST_WEB_TESTS").is_some_and(|value| value == "1") {
        missing.push("FROST_WEB_TESTS=1 (the Emscripten SDK and Chrome)");
    }
    if !cfg!(feature = "dotnet") {
        missing.push("a build with `--features dotnet`");
    }
    if std::env::var_os("FROST_CSHARP_WEB_PACKAGES").is_none() {
        missing.push("FROST_CSHARP_WEB_PACKAGES (the folder of the three .NET packages the export reads)");
    }
    missing
}

/// Whether the test runs. With `FROST_CSHARP_WEB_REQUIRED=1` (the gate's) a test that would
/// be skipped fails, naming what it has not got, so a run that should hold the browser to
/// the desktop never passes having held nothing.
fn allowed(test: &str) -> bool {
    let missing = missing();
    if !missing.is_empty() {
        let required = std::env::var_os("FROST_CSHARP_WEB_REQUIRED").is_some_and(|value| value == "1");
        assert!(
            !required,
            "{test} is required (FROST_CSHARP_WEB_REQUIRED=1) and needs {}",
            missing.join(", and ")
        );
        println!("SKIPPED {test}: it needs {}", missing.join(", and "));
    }
    missing.is_empty()
}

/// What a desktop comes to at `steps`: the world's checksum and the run's.
fn native(game: &Path, steps: u32) -> (String, String) {
    let run = frost().args(["run", "--headless", "--steps", &steps.to_string()]).arg(game).output().unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let printed = String::from_utf8(run.stdout).unwrap();
    let line = |prefix: &str| {
        printed.lines().find_map(|line| line.strip_prefix(prefix)).unwrap_or_else(|| panic!("{printed}"))
    };
    (line("world checksum: ").to_owned(), line("run checksum: ").to_owned())
}

/// Plays the exported game in headless Chrome to `steps` and gives what the page printed.
/// A page that never holds there fails with what its console said.
fn played(out: &Path, port: u16, reports: &Receiver<Report>, backend: &str, steps: u32) -> String {
    let url = format!("http://127.0.0.1:{port}/?backend={backend}&size=320x180&hold={steps}&report=/report");
    let mut browser = Browser::open(&url, out.with_file_name(format!("chrome-{backend}")));
    let console = browser.console();
    let report = reports.recv_timeout(Duration::from_secs(300)).unwrap_or_else(|_| {
        let said: Vec<String> = console.try_iter().collect();
        panic!("the {backend} page never held at step {steps}; its console:\n{}", said.join("\n"))
    });
    assert_eq!(report.backend, backend);
    report.lines
}

#[test]
fn a_game_in_csharp_plays_its_recording_in_a_browser_as_on_a_desktop() {
    if !allowed("a_game_in_csharp_plays_its_recording_in_a_browser_as_on_a_desktop") {
        return;
    }
    let folder = scratch("web_csharp");
    let (out, game) = (folder.join("site"), fixture("csharp/web").join("game.toml"));
    let (world, run) = native(&game, 600);
    let export = frost()
        .args(["export", "web", "--recording"])
        .arg(&game)
        .arg("--out")
        .arg(&out)
        .env_remove("FROST_CSHARP_WEB")
        .output()
        .unwrap();
    // What a browser downloads for the runtime, file by file with gzip, is in what it says.
    let said = String::from_utf8_lossy(&export.stderr).into_owned();
    println!("{said}");
    assert!(export.status.success(), "the export failed");
    assert!(said.contains("C# beside the web player: "), "{said}");
    assert!(out.join("dotnet/_framework/dotnet.js").is_file(), "no .NET runtime was exported");
    // The runtime goes with its licence and the notices of what it is made with.
    let licence = fs::read_to_string(out.join("dotnet/LICENSE.TXT")).unwrap();
    assert!(licence.contains("MIT License"), "{licence}");
    assert!(fs::metadata(out.join("dotnet/THIRD-PARTY-NOTICES.TXT")).unwrap().len() > 1000);
    // And it is one of the libraries of the export's licences.txt, with both texts, in both
    // players: the list no longer says .NET's runtime is left out.
    let listed = fs::read_to_string(out.join("licences.txt")).unwrap();
    let at = listed.find("\n.NET runtime for a browser ").expect("licences.txt lists .NET's runtime");
    let entry = &listed[at..at + listed[at..].find("\n\n").unwrap()];
    assert!(entry.contains("licence: MIT") && entry.contains("(LICENSE.TXT)"), "{entry}");
    assert!(entry.contains("(THIRD-PARTY-NOTICES.TXT)") && !entry.contains("  in: "), "{entry}");
    assert!(!listed.contains("Nor is .NET's runtime"), "{}", &listed[..900]);

    let (port, reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let lines = played(&out, port, &reports, backend, 600);
        println!("{backend}:\n{lines}");
        let holding = format!("frost_player: holding at step 600 checksum {world}");
        assert!(lines.lines().any(|line| line == holding), "{backend} printed:\n{lines}");
        let whole = format!("frost_player: run checksum {run}");
        assert!(lines.lines().any(|line| line == whole), "{backend} printed:\n{lines}");
        assert!(lines.lines().any(|line| line.starts_with("frost_csharp: steps 600 ")), "{lines}");
    }
}

#[test]
fn a_script_in_csharp_that_throws_in_a_browser_is_said_with_the_function_it_threw_in() {
    if !allowed("a_script_in_csharp_that_throws_in_a_browser_is_said_with_the_function_it_threw_in") {
        return;
    }
    let folder = scratch("web_csharp_thrown");
    for name in ["game.toml", "scene.toml"] {
        fs::copy(fixture("csharp/web").join(name), folder.join(name)).unwrap();
    }
    let script = fs::read_to_string(fixture("csharp/web").join("main.cs")).unwrap();
    let thrown = "order.Clear();\n        if (game.Steps == 5) throw new System.InvalidOperationException(\"five steps\");";
    assert!(script.contains("order.Clear();"));
    fs::write(folder.join("main.cs"), script.replacen("order.Clear();", thrown, 1)).unwrap();
    let out = folder.join("site");
    let export = frost()
        .args(["export", "web", "--recording"])
        .arg(folder.join("game.toml"))
        .arg("--out")
        .arg(&out)
        .env_remove("FROST_CSHARP_WEB")
        .output()
        .unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, _reports) = serve(out.clone());
    let url = format!("http://127.0.0.1:{port}/?backend=gl&size=320x180&hold=20");
    let mut browser = Browser::open(&url, out.with_file_name("chrome-thrown"));
    let console = browser.console();
    let ended = Instant::now() + Duration::from_secs(300);
    let mut said = Vec::new();
    // A shipped script has no symbols, here as on a desktop: no line, but the function, also
    // compiled ahead of time (`FROST_CSHARP_AOT=1`), where the stack names no function of the
    // script's and the one the engine called is named.
    let told = "E0302 main.cs: InvalidOperationException: five steps (in Main.Step)";
    while !said.iter().any(|line: &String| line.contains(told)) {
        let left = ended.saturating_duration_since(Instant::now());
        match console.recv_timeout(left) {
            Ok(line) => said.push(line),
            Err(_) => panic!("the page never said what the script threw; its console:\n{}", said.join("\n")),
        }
    }
}

/// A game whose every script is marked for Fusion exports as it always did, with no
/// variable set: a module and no .NET. `FROST_CSHARP_WEB=0` holds every game to that, so one
/// that is not marked is refused as it was; `FROST_CSHARP_WEB=1` gives the marked one .NET.
#[test]
fn a_game_marked_for_fusion_exports_with_no_dotnet_and_the_switch_decides_for_any_game() {
    let test = "a_game_marked_for_fusion_exports_with_no_dotnet_and_the_switch_decides_for_any_game";
    if !allowed(test) {
        return;
    }
    let folder = scratch("web_csharp_marked");
    let export = |game: &str, to: &str, switch: Option<&str>| {
        let mut command = frost();
        let game = if game == "plain" { folder.join("plain") } else { fixture(game) };
        command.args(["export", "web"]).arg(game.join("game.toml")).arg("--out").arg(folder.join(to));
        match switch {
            Some(said) => command.env("FROST_CSHARP_WEB", said),
            None => command.env_remove("FROST_CSHARP_WEB"),
        };
        let done = command.output().unwrap();
        (done.status.success(), String::from_utf8_lossy(&done.stderr).into_owned())
    };
    let (exported, said) = export("csharp/fusion", "marked", None);
    assert!(exported, "{said}");
    assert!(said.contains("no .NET in the web player"), "{said}");
    assert!(folder.join("marked/game/compiled.wasm").is_file());
    assert!(!folder.join("marked/dotnet").exists(), "a game marked for Fusion was given .NET");
    let page = fs::read_to_string(folder.join("marked/index.html")).unwrap();
    assert!(!page.contains("dotnet"), "the page of a game marked for Fusion names .NET");

    // Fusion only: a game not whole is refused before a player is built, with the line that is
    // not (a type looked up by its name asks for .NET itself, so it stays refused).
    fs::create_dir_all(folder.join("plain")).unwrap();
    fs::write(folder.join("plain/game.toml"), "scene = \"s.toml\"\nscripts = [\"go.cs\"]\n").unwrap();
    fs::write(folder.join("plain/s.toml"), "").unwrap();
    let plain = |step: &str| {
        let code = format!(
            "using Coldwave;\npublic static class Go {{ public static void Step(float dt) {{ {step} }} }}\n"
        );
        fs::write(folder.join("plain/go.cs"), code).unwrap();
    };
    plain("var found = System.Type.GetType(\"Go\");");
    let (exported, said) = export("plain", "refused", Some("0"));
    assert!(!exported, "{said}");
    assert!(said.contains("go.cs line 2: a local of type `System.Type` is not in Fusion"), "{said}");
    assert!(!folder.join("refused/index.html").exists());
    // And one with no mark that is whole is a module, also when its step is lent nothing.
    plain("");
    let (exported, said) = export("plain", "whole", Some("0"));
    assert!(exported, "{said}");
    assert!(folder.join("whole/game/compiled.wasm").is_file(), "{said}");
    assert!(!folder.join("whole/dotnet").exists(), "a game exported as Fusion only was given .NET");

    // The runtime for every game: the marked one too.
    let (exported, said) = export("csharp/fusion", "beside", Some("1"));
    assert!(exported, "{said}");
    assert!(folder.join("beside/dotnet/_framework/dotnet.js").is_file(), "{said}");
    assert!(!folder.join("beside/game/compiled.wasm").exists());
    // Neither route's page holds this machine's folders or its user's name: a script's
    // assembly kept the path of its symbols' file in the cache (`csharp/web.rs`).
    nameless::nameless(&folder.join("marked"));
    nameless::nameless(&folder.join("beside"));
}

/// With the packages in no folder, the export names them and the one command that fetches
/// them, and fetches nothing; and compiling ahead of time without .NET's tools for it names
/// the command that installs them.
#[test]
fn an_export_without_dotnets_packages_names_them_and_the_command_that_gets_them() {
    let test = "an_export_without_dotnets_packages_names_them_and_the_command_that_gets_them";
    if !allowed(test) {
        return;
    }
    let folder = scratch("web_csharp_lacking");
    let empty = folder.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let export = |ahead: bool| {
        let mut command = frost();
        command
            .args(["export", "web"])
            .arg(fixture("csharp/web").join("game.toml"))
            .arg("--out")
            .arg(folder.join("site"))
            // No folder has them: not the one named, not NuGet's own, not frost's cache.
            .env("FROST_CSHARP_WEB_PACKAGES", &empty)
            .env("NUGET_PACKAGES", &empty)
            .env("FROST_CACHE", folder.join("cache"))
            .env_remove("FROST_CSHARP_WEB")
            .env_remove("FROST_CSHARP_AOT_PACKS");
        match ahead {
            true => command.env("FROST_CSHARP_AOT", "1"),
            false => command.env_remove("FROST_CSHARP_AOT"),
        };
        let done = command.output().unwrap();
        assert!(!done.status.success(), "the export passed with no packages");
        String::from_utf8_lossy(&done.stderr).into_owned()
    };
    let said = export(false);
    assert!(said.contains("frost export: E0311 main.cs: "), "{said}");
    for package in ["Microsoft.NET.Sdk.WebAssembly.Pack ", "Microsoft.NETCore.App.Runtime.Mono.browser-wasm "]
    {
        assert!(said.contains(package), "{said}");
    }
    assert!(said.contains("run `frost export web GAME.toml --out DIR --fetch` once"), "{said}");
    assert!(said.trim_end().ends_with("Nothing was fetched."), "{said}");
    assert!(!folder.join("site/index.html").exists(), "a page was written with no runtime beside it");

    // Ahead of time: this machine's SDK may have the workload, and then the packages are the
    // ones missing; without it the tools are, and both ways to get them are said.
    let said = export(true);
    assert!(
        (said.contains("--fetch` fetches them once from nuget.org into frost's cache")
            && said.contains("`dotnet workload install wasm-tools` installs them into the SDK")
            && said.trim_end().ends_with("Nothing was fetched."))
            || said.contains("E0311"),
        "{said}"
    );
}

/// With no variable and no tools for compiling ahead of time where the export looks (an
/// empty cache, no folder named), a first export still works: the scripts are interpreted
/// and the export says in one sentence how to get the tools. A machine whose SDK has the
/// workload compiles ahead of time instead, which is said too.
#[test]
fn an_export_without_the_tools_interprets_and_says_how_to_get_them() {
    let test = "an_export_without_the_tools_interprets_and_says_how_to_get_them";
    if !allowed(test) {
        return;
    }
    let folder = scratch("web_csharp_untooled");
    let done = frost()
        .args(["export", "web"])
        .arg(fixture("csharp/again").join("game.toml"))
        .arg("--out")
        .arg(folder.join("site"))
        .env("FROST_CACHE", folder.join("cache"))
        .env_remove("FROST_CSHARP_AOT")
        .env_remove("FROST_CSHARP_AOT_PACKS")
        .env_remove("FROST_CSHARP_WEB")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{said}");
    assert!(
        (said.contains("the scripts run interpreted in this export: ")
            && said.contains("`frost export web GAME.toml --out DIR --fetch` fetches them once")
            && said.contains("; interpreted, by the runtime as .NET publishes it"))
            || said.contains("; compiled ahead of time"),
        "{said}"
    );
    assert!(folder.join("site/dotnet/_framework/dotnet.js").is_file(), "{said}");
}

/// Every file under `folder`, with its path from there.
fn files(folder: &Path, under: &str, into: &mut Vec<(String, PathBuf)>) {
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let name = format!("{under}{}", entry.file_name().to_string_lossy());
        match entry.path().is_dir() {
            true => files(&entry.path(), &format!("{name}/"), into),
            false => into.push((name, entry.path())),
        }
    }
}

#[test]
fn a_game_in_luau_exported_for_the_web_has_nothing_of_dotnet_even_with_the_switch_on() {
    if !web_allowed("a_game_in_luau_exported_for_the_web_has_nothing_of_dotnet_even_with_the_switch_on") {
        return;
    }
    let out = scratch("web_csharp_luau").join("site");
    let export = frost()
        .args(["export", "web"])
        .arg(fixture("pong").join("game.toml"))
        .arg("--out")
        .arg(&out)
        .env("FROST_CSHARP_WEB", "1")
        .output()
        .unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let mut all = Vec::new();
    files(&out, "", &mut all);
    assert!(all.iter().any(|(name, _)| name == "index.html"));
    for (name, path) in all {
        assert!(!name.starts_with("dotnet"), "{name} was exported");
        // The page and the players' loaders name no runtime, no door to one, and none of
        // the player's functions a runtime's page calls.
        if name.ends_with(".html") || name.ends_with(".js") {
            let text = fs::read_to_string(&path).unwrap();
            for mark in ["dotnet", "loadCsharp", "frost.cs", "frost_cs_"] {
                assert!(!text.contains(mark), "{name} names `{mark}`");
            }
        }
        if name.ends_with(".wasm") {
            let bytes = fs::read(&path).unwrap();
            let mark = b"frost_cs_call";
            assert!(!bytes.windows(mark.len()).any(|window| window == mark), "{name} exports a door to .NET");
        }
    }
}

#[test]
fn a_script_in_csharp_that_names_files_or_sockets_is_warned_of_when_the_game_is_for_the_web() {
    if !cfg!(feature = "dotnet") {
        println!("SKIPPED a_script_in_csharp_that_names_files_or_sockets_is_warned_of_when_the_game_is_for_the_web: it needs a build with `--features dotnet`");
        return;
    }
    let folder = scratch("web_csharp_warned");
    for name in ["game.toml", "scene.toml"] {
        fs::copy(fixture("csharp/web").join(name), folder.join(name)).unwrap();
    }
    let script = fs::read_to_string(fixture("csharp/web").join("main.cs")).unwrap();
    // Line 6 and 7 name the parts of .NET; 21 and 22 reach out of the page; 23 only joins
    // two names, and 24 is the game's own `Net`. Threads are refused on every route (CW111),
    // the web's too, so they are not a warning of the web's.
    let script =
        script.replace("using Coldwave;", "using Coldwave;\nusing System.IO;\nusing System.Net.Sockets;");
    let order = "    static readonly List<(int Row, float Y)> order = new();\n";
    assert!(script.contains(order));
    let more = "    static bool Kept() => File.Exists(\"kept.txt\");\n    static TcpClient Opened() => new TcpClient();\n    static string Joined() => Path.Combine(\"a\", \"b\");\n    static int Net = 3;\n";
    fs::write(folder.join("main.cs"), script.replace(order, &format!("{order}{more}"))).unwrap();
    let check = |web: &str| {
        let checked =
            frost().arg("check").arg(folder.join("game.toml")).env("FROST_CSHARP_WEB", web).output().unwrap();
        String::from_utf8_lossy(&checked.stdout).into_owned() + &String::from_utf8_lossy(&checked.stderr)
    };
    let said = check("1");
    assert!(said.contains("warning: W0316 main.cs: line 21 uses `File` of `System.IO`"), "{said}");
    assert!(said.contains("warning: W0316 main.cs: line 22 uses `TcpClient` of `System.Net`"), "{said}");
    assert_eq!(said.matches("W0316").count(), 2, "{said}");
    // A game for a desktop may read a file.
    let said = check("0");
    assert!(!said.contains("W0316"), "{said}");
}

/// A game of the engine's in C# exported with .NET beside the player and played on its
/// recording to `steps` in WebGPU and WebGL2: the world's checksum and the run's are the desktop's,
/// and the run's is the one the project's `replay` holds when it holds one at `steps`.
fn held_to_the_desktop(name: &str, steps: u32) {
    project_held_to_the_desktop(name, "game.toml", steps, None);
}

/// [`held_to_the_desktop`] of another project file of the fixture's folder, exported with
/// `FROST_CSHARP_WEB` as `web` says, or not set.
fn project_held_to_the_desktop(name: &str, project: &str, steps: u32, web: Option<&str>) {
    let folder = scratch(&format!("web_csharp_{}_{}", name.replace('/', "_"), project.replace('.', "_")));
    game_held_to_the_desktop(name, &fixture(name).join(project), &folder.join("site"), steps, web, None);
}

/// Whether the tests compiling C# ahead of time for a browser run: asked for (`FROST_CSHARP_AOT_TESTS=1`).
fn ahead_allowed(test: &str) -> bool {
    let asked = std::env::var_os("FROST_CSHARP_AOT_TESTS").is_some_and(|value| value == "1");
    if !asked {
        println!("SKIPPED {test}: it needs FROST_CSHARP_AOT_TESTS=1 (and .NET's tools for WebAssembly)");
    }
    asked && allowed(test)
}

/// The game at `game`, exported into `out` and held as [`held_to_the_desktop`] holds one.
/// `ahead` says how its C# is made for the page: compiled ahead of time
/// (`FROST_CSHARP_AOT=1`), interpreted (`0`), or as the variable says where the test runs.
fn game_held_to_the_desktop(
    name: &str,
    game: &Path,
    out: &Path,
    steps: u32,
    web: Option<&str>,
    ahead: Option<bool>,
) {
    let (out, game) = (out.to_owned(), game.to_owned());
    let (world, run) = native(&game, steps);
    let project = fs::read_to_string(&game).unwrap();
    if project.contains(&format!("replay = {{ steps = {steps},")) {
        assert!(
            project.contains(&format!("checksum = \"{run}\"")),
            "{name}: the desktop's run {run} is not the replay's"
        );
    }
    let mut export = frost();
    export.args(["export", "web", "--recording"]).arg(&game).arg("--out").arg(&out);
    match web {
        Some(web) => export.env("FROST_CSHARP_WEB", web),
        None => export.env_remove("FROST_CSHARP_WEB"),
    };
    if let Some(ahead) = ahead {
        export.env("FROST_CSHARP_AOT", if ahead { "1" } else { "0" });
    }
    let export = export.output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let said = String::from_utf8_lossy(&export.stderr);
    // The export says which way the scripts were made, so neither way passes for the other.
    match ahead {
        Some(true) => assert!(said.contains("; compiled ahead of time"), "{said}"),
        Some(false) => assert!(said.contains("; interpreted"), "{said}"),
        None => {}
    }
    if web == Some("mixed") {
        assert!(
            said.contains("runs in .NET beside it") && out.join("game/compiled.wasm").is_file(),
            "{said}"
        );
    }
    let (port, reports) = serve(out.clone());
    for backend in ["gpu", "gl"] {
        let lines = played(&out, port, &reports, backend, steps);
        let holding = format!("frost_player: holding at step {steps} checksum {world}");
        assert!(lines.lines().any(|line| line == holding), "{name} on {backend} printed:\n{lines}");
        let whole = format!("frost_player: run checksum {run}");
        assert!(lines.lines().any(|line| line == whole), "{name} on {backend} printed:\n{lines}");
        let how = match ahead {
            Some(true) => ", compiled ahead of time",
            Some(false) => ", interpreted",
            None => "",
        };
        println!("{name} on {backend}{how} at step {steps}: world {world}, run {run}, as on the desktop");
    }
}

/// Every game in C# of the engine's, compiled ahead of time (`FROST_CSHARP_AOT=1`) and run by
/// .NET beside the player in WebGPU and WebGL2, comes to the desktop's world and run at the
/// step its project records, as interpreted; a game Fusion has whole is given .NET
/// (`FROST_CSHARP_WEB=1`). Every game is played, and the test names each that differed.
#[test]
fn every_game_in_csharp_compiled_ahead_of_time_plays_its_recording_in_a_browser_as_on_a_desktop() {
    let test = "every_game_in_csharp_compiled_ahead_of_time_plays_its_recording_in_a_browser_as_on_a_desktop";
    if !ahead_allowed(test) {
        return;
    }
    const GAMES: [(&str, &str, u32, Option<&str>); 31] = [
        ("csharp/again", "game.toml", 70, None),
        ("csharp/compare", "game.toml", 48, Some("1")),
        ("csharp/coroutines", "game.toml", 600, Some("1")),
        ("csharp/jobs", "game.toml", 600, Some("1")),
        ("csharp/interleave", "game.toml", 600, Some("1")),
        ("csharp/web", "game.toml", 600, None),
        ("csharp/asked", "game.toml", 300, None),
        ("csharp/calls", "game.toml", 180, None),
        ("csharp/calls", "fusion.toml", 180, Some("1")),
        ("csharp/churn", "game.toml", 1200, Some("1")),
        ("csharp/defines", "game.toml", 120, Some("1")),
        ("csharp/fusion", "game.toml", 60, Some("1")),
        ("csharp/generics", "game.toml", 120, Some("1")),
        ("csharp/heap", "game.toml", 120, Some("1")),
        ("csharp/kit", "game.toml", 600, None),
        ("csharp/lent", "game.toml", 120, None),
        ("csharp/nans", "game.toml", 60, Some("1")),
        ("csharp/parallel", "game.toml", 120, Some("1")),
        ("csharp/quarry", "game.toml", 480, None),
        ("csharp/scenes", "game.toml", 120, Some("1")),
        ("csharp/screens", "game.toml", 120, Some("1")),
        ("csharp/shapes", "game.toml", 120, Some("1")),
        ("csharp/statics", "game.toml", 600, Some("1")),
        ("csharp/tables", "game.toml", 240, Some("1")),
        ("csharp/text", "game.toml", 4, None),
        ("csharp/track", "game.toml", 600, None),
        ("csharp/truths", "game.toml", 120, None),
        ("csharp/wheels", "game.toml", 600, None),
        ("csharp/written", "game.toml", 120, Some("1")),
        ("csharp/vigil", "game.toml", 3732, None),
        ("csharp/embers", "game.toml", 2653, None),
    ];
    // Every folder of fixtures/csharp is in the list: a new game is held here too.
    let mut folders: Vec<String> = (fs::read_dir(fixture("csharp")).unwrap().flatten())
        .filter(|entry| entry.path().join("game.toml").is_file())
        .map(|entry| format!("csharp/{}", entry.file_name().to_string_lossy()))
        .collect();
    folders.sort();
    let mut listed: Vec<&str> = GAMES.iter().map(|(name, ..)| *name).collect();
    listed.dedup();
    listed.sort_unstable();
    assert_eq!(folders, listed, "the games of fixtures/csharp and the games this test plays");
    let only = std::env::var("FROST_CSHARP_AOT_ONLY").ok();
    let mut differed = Vec::new();
    for (name, project, steps, web) in GAMES {
        if only.as_ref().is_some_and(|only| !only.split(',').any(|one| name.ends_with(one))) {
            println!("LEFT OUT {name} {project}: FROST_CSHARP_AOT_ONLY does not name it");
            continue;
        }
        let folder =
            scratch(&format!("web_csharp_ahead_{}_{}", name.replace('/', "_"), project.replace('.', "_")));
        let (game, out) = (fixture(name).join(project), folder.join("site"));
        let label = format!("{name} {project}");
        let held = std::panic::catch_unwind(|| {
            game_held_to_the_desktop(&label, &game, &out, steps, web, Some(true));
        });
        if held.is_err() {
            println!("DIFFERED {label}, compiled ahead of time");
            differed.push(label);
        }
    }
    assert!(
        differed.is_empty(),
        "compiled ahead of time, these did not come to the desktop's run: {differed:?}"
    );
}

/// What C# leaves to the machine when a number does not fit: a `float` or a `double` turned
/// into a whole number it is out of range of, not a number, or without end. The engine's
/// rule is CW101 (`frost_script`'s `Scripts.Refusals.cs`): straight into a `byte`, an
/// `sbyte`, a `short`, a `ushort`, a `char`, an `nint` or a `nuint` is refused, with the two
/// ways to write it through an `int`. This plays a script that turns nineteen such numbers,
/// scaled by the step so that no compiler folds them, each of the ways the rule leaves
/// (through an `int` to the five small types, clamped, and straight into `int`, `uint`,
/// `long` and `ulong`), and keeps a sum of each: the desktop's .NET, the interpreter in a
/// page and, when asked for, the page's C# compiled ahead of time come to one world.
#[test]
fn numbers_out_of_range_turned_into_whole_ones_are_the_desktops_in_a_browser() {
    let test = "numbers_out_of_range_turned_into_whole_ones_are_the_desktops_in_a_browser";
    if !allowed(test) {
        return;
    }
    let folder = scratch("web_csharp_narrow");
    fs::copy(fixture("csharp/web").join("scene.toml"), folder.join("scene.toml")).unwrap();
    // The fixture's project without the run it records: this script's is another.
    let project = fs::read_to_string(fixture("csharp/web").join("game.toml")).unwrap();
    let (before, rest) = project.split_once("replay = ").unwrap();
    let (_, after) = rest.split_once("\n]\n").unwrap();
    fs::write(folder.join("game.toml"), format!("{before}{after}")).unwrap();
    fs::write(folder.join("main.cs"), NARROW).unwrap();
    let game = folder.join("game.toml");
    // The desktop's own sums are not all one number: the script did turn what it was given.
    let state = frost().args(["run", "--headless", "--steps", "120", "--state"]).arg(&game).output().unwrap();
    let state = String::from_utf8_lossy(&state.stdout).into_owned();
    assert!(state.contains("\"Steps\":120"), "{state}");
    println!("the desktop keeps: {}", state.lines().find(|line| line.starts_with("state: ")).unwrap());
    let ways: &[bool] = if ahead_allowed(test) { &[false, true] } else { &[false] };
    for ahead in ways {
        let out = folder.join(if *ahead { "ahead" } else { "interpreted" });
        game_held_to_the_desktop("numbers out of range", &game, &out, 120, None, Some(*ahead));
    }
}

/// The script of [`numbers_out_of_range_turned_into_whole_ones_are_the_desktops_in_a_browser`].
const NARROW: &str = r#"using System;
using Coldwave;

[State]
public struct Kept
{
    public int Steps;
    public double Bytes, Clamped, Small, Ints, Uints, Longs, Ulongs, Singles;
}

public static class Main
{
    static readonly double[] given =
    {
        300.7, -1.5, 255.999, 256.0, -129.2, 65535.9, 65536.0, 2147483647.0, 2147483648.0, -2147483649.0,
        4294967296.5, 1e19, -1e19, 1e300, double.NaN, double.PositiveInfinity, double.NegativeInfinity,
        0.999, -0.999,
    };

    // One more whole number into a sum of 32 bits, kept as the `double` that holds it exactly.
    static double Mix(double sum, long value)
    {
        uint mixed = (uint)(long)sum;
        mixed = (mixed ^ (uint)(value & 0xffffffffL)) * 16777619u;
        mixed = (mixed ^ (uint)((value >> 32) & 0xffffffffL)) * 16777619u;
        return mixed;
    }

    public static void Step(float dt, TransformColumns transform, ref Kept kept)
    {
        double scale = 1.0 + kept.Steps * 0.37;
        foreach (double one in given)
        {
            double x = one * scale;
            float f = (float)x;
            kept.Bytes = Mix(kept.Bytes, (byte)(int)x);
            kept.Clamped = Mix(kept.Clamped, (byte)Math.Clamp((int)x, 0, 255));
            kept.Small = Mix(kept.Small, (sbyte)(int)x);
            kept.Small = Mix(kept.Small, (short)(int)x);
            kept.Small = Mix(kept.Small, (ushort)(int)x);
            kept.Small = Mix(kept.Small, (char)(int)x);
            kept.Ints = Mix(kept.Ints, (int)x);
            kept.Uints = Mix(kept.Uints, (uint)x);
            kept.Longs = Mix(kept.Longs, (long)x);
            kept.Ulongs = Mix(kept.Ulongs, (long)(ulong)x);
            kept.Singles = Mix(kept.Singles, (int)f);
            kept.Singles = Mix(kept.Singles, (uint)f);
            kept.Singles = Mix(kept.Singles, (long)f);
            kept.Singles = Mix(kept.Singles, (long)(ulong)f);
            kept.Singles = Mix(kept.Singles, (byte)(int)f);
        }
        kept.Steps++;
    }
}
"#;

/// `fixtures/csharp/fusion`, the game Fusion has whole: its module in a page with no .NET,
/// in WebGPU and WebGL2, comes to the desktop's world and to the run its project records.
/// The web player's part of Fusion's same-result gate (docs/fusion-native.md).
#[test]
fn the_game_fusion_has_whole_plays_its_recording_in_a_browser_as_on_a_desktop() {
    if allowed("the_game_fusion_has_whole_plays_its_recording_in_a_browser_as_on_a_desktop") {
        held_to_the_desktop("csharp/fusion", 60);
    }
}

/// `fixtures/csharp/calls/fusion.toml`, a game Fusion has whole whose steps ask the engine
/// (find, get, set, spawn, despawn, send, random, input, tuning, a sound, the engine's
/// maths, a timer, a tween, the frame's size, where a thing is): its module in a page with
/// no .NET, answered by the player through the page's glue (`web/fusion.js`), comes to the
/// desktop's world under .NET and to the run its project records, in WebGPU and WebGL2.
#[test]
fn a_game_fusion_has_whole_that_asks_the_engine_plays_its_recording_in_a_browser_as_on_a_desktop() {
    if allowed(
        "a_game_fusion_has_whole_that_asks_the_engine_plays_its_recording_in_a_browser_as_on_a_desktop",
    ) {
        project_held_to_the_desktop("csharp/calls", "fusion.toml", 180, None);
    }
}

/// `fixtures/csharp/calls`, the mixed game, asked for mixed (`FROST_CSHARP_WEB=mixed`):
/// Fusion's module for its two marked scripts beside .NET for the third in one page,
/// stepped in the project's order, comes to the desktop's world under .NET alone and to
/// the run its project records. Not asked, it is .NET's whole in the page, as before.
#[test]
fn a_mixed_game_plays_its_recording_in_a_browser_as_on_a_desktop() {
    if allowed("a_mixed_game_plays_its_recording_in_a_browser_as_on_a_desktop") {
        project_held_to_the_desktop("csharp/calls", "game.toml", 180, Some("mixed"));
        held_to_the_desktop("csharp/calls", 180);
    }
}

/// `fixtures/csharp/heap`, whose step makes arrays, a list, a span, objects and a seeded
/// `Random` from the step's arena: in a page, Fusion's module comes to the desktop's world.
#[test]
fn the_game_whose_step_makes_arrays_and_lists_plays_its_recording_in_a_browser_as_on_a_desktop() {
    if allowed("the_game_whose_step_makes_arrays_and_lists_plays_its_recording_in_a_browser_as_on_a_desktop")
    {
        held_to_the_desktop("csharp/heap", 120);
    }
}

/// Fusion's persistent heap growing in a page (`frost_script`'s `fusion_again.rs`), with the
/// games of `frost_remote`'s `tests/fusion`: `grows` keeps 12.7 MiB in static lists by step 120,
/// so the page relocates its statics area as the heap grows (the player's memory is its
/// allocator's), and steps that fill the heap run again; `overflow` (to step 39) does what a
/// step can do outside its module in a step that fills the heap part way, and runs it again.
/// Each comes to the desktop's world under .NET, in WebGPU and WebGL2.
#[test]
fn a_heap_that_grows_in_a_page_plays_as_on_a_desktop() {
    if allowed("a_heap_that_grows_in_a_page_plays_as_on_a_desktop") {
        let games = Path::new(env!("CARGO_MANIFEST_DIR")).join("../frost_remote/tests/fusion");
        for (game, steps) in [("grows", 200), ("overflow", 39)] {
            let out = scratch(&format!("web_csharp_heap_{game}")).join("site");
            game_held_to_the_desktop(game, &games.join(game).join("game.toml"), &out, steps, None, None);
        }
    }
}

/// In a page, as Fusion's module and as .NET, each to the desktop's world after every step
/// (docs/fusion-native.md): `fixtures/csharp/written`, changes refused later; `compare`, whose
/// step folds `string.Compare`'s and `CompareTo`'s very numbers, not only their signs
/// ("Text compared by culture"); `scenes`, what a script does as each scene starts; `nans`,
/// not-a-numbers' bits read by the engine's rule.
#[test]
fn games_fusion_has_whole_play_in_a_browser_as_its_module_and_as_dotnet_as_on_a_desktop() {
    if allowed("games_fusion_has_whole_play_in_a_browser_as_its_module_and_as_dotnet_as_on_a_desktop") {
        for (game, steps) in
            [("csharp/written", 120), ("csharp/compare", 48), ("csharp/scenes", 120), ("csharp/nans", 60)]
        {
            held_to_the_desktop(game, steps);
            project_held_to_the_desktop(game, "game.toml", steps, Some("1"));
        }
    }
}

/// `fixtures/csharp/generics`, whose step makes generics of its own (one copy for each type)
/// and dictionaries: in a page, Fusion's module comes to the desktop's world.
#[test]
fn the_game_whose_step_makes_generics_and_dictionaries_plays_its_recording_in_a_browser_as_on_a_desktop() {
    if allowed("the_game_whose_step_makes_generics_and_dictionaries_plays_its_recording_in_a_browser_as_on_a_desktop") {
        held_to_the_desktop("csharp/generics", 120);
    }
}

/// `fixtures/csharp/kit`: the kit for C# brought from another engine, whose vectors, turns,
/// colours and sequences are `float` arithmetic and the engine's own sine: the same world
/// in a browser's .NET as on a desktop.
#[test]
fn the_game_on_the_kit_plays_its_recording_in_a_browser_as_on_a_desktop() {
    if allowed("the_game_on_the_kit_plays_its_recording_in_a_browser_as_on_a_desktop") {
        held_to_the_desktop("csharp/kit", 600);
    }
}

/// `fixtures/csharp/lent`: a read by a handle gives what the step's spans wrote, of the thing
/// written, of another, and beside a component the step is not lent.
#[test]
fn reads_by_a_handle_see_what_the_steps_spans_wrote_in_a_browser() {
    if allowed("reads_by_a_handle_see_what_the_steps_spans_wrote_in_a_browser") {
        held_to_the_desktop("csharp/lent", 120);
    }
}

/// `fixtures/csharp/truths`: the same of a true or false, whose column a step is lent as a copy.
#[test]
fn a_truth_a_steps_span_wrote_is_read_back_in_the_step_in_a_browser() {
    if allowed("a_truth_a_steps_span_wrote_is_read_back_in_the_step_in_a_browser") {
        held_to_the_desktop("csharp/truths", 120);
    }
}

/// Vigil, the arena template in C#, its whole recording.
#[test]
fn vigil_in_csharp_plays_its_whole_recording_in_a_browser_as_on_a_desktop() {
    if allowed("vigil_in_csharp_plays_its_whole_recording_in_a_browser_as_on_a_desktop") {
        held_to_the_desktop("csharp/vigil", 3732);
    }
}

/// Embers, the 3D template in C#, on Jolt, its whole recording.
#[test]
fn embers_in_csharp_plays_its_whole_recording_in_a_browser_as_on_a_desktop() {
    if allowed("embers_in_csharp_plays_its_whole_recording_in_a_browser_as_on_a_desktop") {
        held_to_the_desktop("csharp/embers", 2653);
    }
}

/// `fixtures/csharp/asked`, the calls that answer from the world.
#[test]
fn asked_in_csharp_plays_in_a_browser_as_on_a_desktop() {
    if allowed("asked_in_csharp_plays_in_a_browser_as_on_a_desktop") {
        held_to_the_desktop("csharp/asked", 300);
    }
}

/// A game in C# kept outside the engine, on both backends when asked for (`FROST_CSHARP_GAME`,
/// `FROST_CSHARP_STEPS` or its `replay`'s step): the desktop's checksums on WebGPU and WebGL2.
/// One Fusion compiles whole is asked to be Fusion's module, needing none of .NET's packages.
#[test]
fn an_outside_game_in_csharp_plays_its_recording_in_a_browser_as_on_a_desktop() {
    let Some(game) = std::env::var_os("FROST_CSHARP_GAME").map(PathBuf::from) else {
        return println!("SKIPPED an_outside_game_in_csharp_plays_its_recording_in_a_browser_as_on_a_desktop: FROST_CSHARP_GAME names no game");
    };
    let checked = frost().arg("check").arg(&game).output().unwrap().stdout;
    let whole = !String::from_utf8_lossy(&checked).contains(".cs: .NET's: ");
    let other = missing().into_iter().any(|need| !(whole && need.contains("PACKAGES")));
    if other && !allowed("an_outside_game_in_csharp_plays_its_recording_in_a_browser_as_on_a_desktop") {
        return;
    }
    let project = fs::read_to_string(&game).unwrap();
    let replay = project.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("replay = { steps = ")?;
        let (steps, rest) = rest.split_once(',')?;
        let checksum = rest.split('"').nth(1)?;
        Some((steps.trim().parse::<u32>().ok()?, checksum.to_owned()))
    });
    let steps = std::env::var("FROST_CSHARP_STEPS")
        .ok()
        .and_then(|steps| steps.parse().ok())
        .or(replay.as_ref().map(|(steps, _)| *steps))
        .expect("FROST_CSHARP_STEPS, or a `replay` in the project");
    let (world, run) = native(&game, steps);
    // A game outside the engine may have been accepted on an older engine: its `replay` is
    // said beside the desktop's run, and the browser is held to the desktop's.
    if let Some((held, checksum)) = &replay {
        if *held == steps {
            let same =
                if &run == checksum { "the same" } else { "NOT the same (accepted on another engine?)" };
            println!("the desktop's run {run} and the project's replay {checksum}: {same}");
        }
    }
    let out = scratch("web_csharp_outside").join("site");
    let export = frost()
        .args(["export", "web", "--recording"])
        .arg(&game)
        .arg("--out")
        .arg(&out)
        .env_remove("FROST_CSHARP_WEB")
        .env("FROST_FUSION_NATIVE", if whole { "1" } else { "0" })
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&export.stderr).into_owned();
    println!("{said}");
    assert!(export.status.success(), "the export failed");
    assert_eq!(out.join("game/compiled.wasm").is_file(), whole, "Fusion's module in the page: {said}");
    let (port, reports) = serve(out.clone());
    for backend in ["gpu", "gl"] {
        let lines = played(&out, port, &reports, backend, steps);
        let holding = format!("frost_player: holding at step {steps} checksum {world}");
        assert!(lines.lines().any(|line| line == holding), "{backend} printed:\n{lines}");
        let whole = format!("frost_player: run checksum {run}");
        assert!(lines.lines().any(|line| line == whole), "{backend} printed:\n{lines}");
        let stats =
            lines.lines().find(|line| line.starts_with("frost_csharp: ")).unwrap_or("no frost_csharp line");
        println!("{backend} at step {steps}: world {world}, run {run}, as on the desktop; {stats}");
    }
}

/// The page's .NET is started once, so a game the page loads again (`frost.reset()`,
/// a `frost.seek` back) finds its scripts' static fields as the game before left them,
/// where `frost` compiles a script anew at each load. The engine calls `OnRestore` of each
/// script before anything else of it in the game loaded again, as after a put back:
/// `fixtures/csharp/again` keeps in a static field the width it last gave its mark, emptied
/// only there, and comes to the desktop's worlds after a seek back and after a reset.
fn loaded_again_as_on_the_desktop(ahead: Option<bool>) {
    let how = if ahead == Some(true) { "ahead" } else { "as_set" };
    let folder = scratch(&format!("web_csharp_again_{how}"));
    let (game, out) = (fixture("csharp/again").join("game.toml"), folder.join("site"));
    let (at_10, at_70) = (native(&game, 10).0, native(&game, 70).0);
    let mut export = frost();
    export.args(["export", "web"]).arg(&game).arg("--out").arg(&out).env_remove("FROST_CSHARP_WEB");
    if let Some(ahead) = ahead {
        export.env("FROST_CSHARP_AOT", if ahead { "1" } else { "0" });
    }
    let export = export.output().unwrap();
    let said = String::from_utf8_lossy(&export.stderr);
    assert!(export.status.success(), "{said}");
    assert!(ahead != Some(true) || said.contains("; compiled ahead of time"), "{said}");
    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let mut page = page::Driven::open(port, backend, "320x180", folder.join(format!("chrome-{backend}")));
        let said = page.run(
            r#"
            frost.drive(true);
            const out = { end: frost.seek(70) };
            out.back = frost.seek(10);
            out.on = frost.replay(60);
            out.reset = frost.reset();
            out.early = frost.replay(10);
            return out;
            "#,
        );
        let at = |step: u32, checksum: &str| serde_json::json!({ "step": step, "checksum": checksum });
        assert_eq!(said["end"], at(70, &at_70), "{backend}: the recording");
        assert_eq!(said["back"], at(10, &at_10), "{backend}: a seek back, the game loaded again");
        assert_eq!(said["on"], at(70, &at_70), "{backend}: and on to the end");
        assert_eq!(said["early"], at(10, &at_10), "{backend}: after a reset");
        println!("csharp/again on {backend} ({how}): steps 10 and 70 after a seek back and a reset, as on the desktop");
    }
}

#[test]
fn a_game_in_csharp_loaded_again_by_its_page_plays_as_one_whose_program_started_anew() {
    if allowed("a_game_in_csharp_loaded_again_by_its_page_plays_as_one_whose_program_started_anew") {
        loaded_again_as_on_the_desktop(None);
    }
}

#[test]
fn a_game_in_csharp_compiled_ahead_of_time_loaded_again_by_its_page_plays_as_one_started_anew() {
    if ahead_allowed(
        "a_game_in_csharp_compiled_ahead_of_time_loaded_again_by_its_page_plays_as_one_started_anew",
    ) {
        loaded_again_as_on_the_desktop(Some(true));
    }
}

/// A browser without the newer form of WebAssembly's exceptions, which .NET's runtime is
/// compiled with: the page says which browsers have it, and asks for nothing of the game.
#[test]
fn a_browser_too_old_for_dotnet_is_told_which_one_the_game_needs() {
    if !allowed("a_browser_too_old_for_dotnet_is_told_which_one_the_game_needs") {
        return;
    }
    let out = scratch("web_csharp_old").join("site");
    let game = fixture("csharp/web").join("game.toml");
    let export = frost()
        .args(["export", "web"])
        .arg(&game)
        .arg("--out")
        .arg(&out)
        .env_remove("FROST_CSHARP_WEB")
        .output()
        .unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    // The browser of this test answers as an old one does, and the page's words are printed.
    let page = fs::read_to_string(out.join("index.html")).unwrap();
    let head = "<meta charset=\"utf-8\">";
    assert!(page.contains(head), "the page's head is as this test knows it");
    let old = format!(
        "{head}\n<script>WebAssembly.validate = function () {{ return false; }};\
         setInterval(function () {{ var said = document.getElementById('sorry'); if (!said) return;\
         var asked = performance.getEntriesByType('resource').filter(function (one) {{ return /\\/(dotnet|game|gl|gpu)\\//.test(one.name); }}).length;\
         console.log('told: ' + said.querySelector('p').textContent + ' fetched: ' + asked); }}, 200);</script>"
    );
    fs::write(out.join("index.html"), page.replacen(head, &old, 1)).unwrap();
    let (port, _reports) = serve(out.clone());
    let mut browser =
        Browser::open(&format!("http://127.0.0.1:{port}/?backend=gl"), out.with_file_name("chrome-old"));
    let console = browser.console();
    let ended = Instant::now() + Duration::from_secs(60);
    let mut seen = Vec::new();
    let told = loop {
        let left = ended.saturating_duration_since(Instant::now());
        let line = console
            .recv_timeout(left)
            .unwrap_or_else(|_| panic!("the page never said it; its console:\n{}", seen.join("\n")));
        if line.starts_with("told: ") {
            break line;
        }
        seen.push(line);
    };
    assert_eq!(
        told,
        "told: It needs a newer browser: Safari 18.4 (on an iPhone or iPad, iOS 18.4), Chrome 137, Edge 137 or Firefox 131, or later. fetched: 0"
    );
}

/// `frost test --exported web` holds a game in C# to `frost` in a browser's two
/// players, where the page's .NET is started once: `fixtures/csharp/again`, whose static
/// field the game before leaves, plays again after `frost.reset()` and after seeks.
#[test]
fn frost_test_exported_web_holds_a_game_in_csharp_loaded_again_by_the_page_to_the_run_frost_plays() {
    let test =
        "frost_test_exported_web_holds_a_game_in_csharp_loaded_again_by_the_page_to_the_run_frost_plays";
    if !allowed(test) {
        return;
    }
    let game = fixture("csharp/again").join("game.toml");
    let started = Instant::now();
    let tested = frost().args(["test", "--exported", "web"]).arg(&game).output().unwrap();
    let said = String::from_utf8_lossy(&tested.stdout).into_owned();
    assert!(tested.status.success(), "{said}{}", String::from_utf8_lossy(&tested.stderr));
    assert!(
        said.contains(" after seeks; and in a browser, in the WebGPU player and the WebGL2 one\n"),
        "{said}"
    );
    println!("frost test --exported web took {:.1} s", started.elapsed().as_secs_f64());
}
