//! `frost dev --web` of a game in C#: a saved script is compiled for the page's .NET and sent
//! over the dev socket, and the open tab loads it and swaps it in as it plays, with no export
//! and no page loaded again; the game goes on as a desktop run that swapped the same code in
//! at the same step (`frost run --reload`).

use super::*;

/// `frost dev --web`, stopped when the test ends however it ends: only the process it started.
struct Dev(std::process::Child);

impl Drop for Dev {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `frost dev --web` on a copy of the C# web fixture, and the copy's folder; what it says of
/// itself (standard error) is in `said.txt` beside the copy.
fn started(name: &str) -> (Dev, BufReader<std::process::ChildStdout>, PathBuf) {
    let folder = scratch(name);
    let project = folder.join("project");
    fs::create_dir_all(&project).unwrap();
    for name in ["game.toml", "scene.toml", "main.cs"] {
        fs::copy(fixture("csharp/web").join(name), project.join(name)).unwrap();
    }
    let mut dev = frost()
        .args(["dev", "--web", "--exit-after", "300"])
        .arg(project.join("game.toml"))
        .env_remove("FROST_CSHARP_WEB")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(fs::File::create(folder.join("said.txt")).unwrap())
        .spawn()
        .unwrap();
    let printed = BufReader::new(dev.stdout.take().unwrap());
    (Dev(dev), printed, project)
}

/// The tab's console lines until one has `start`; panics with what it said otherwise.
fn wait_for(console: &Receiver<String>, start: &str, seen: &mut Vec<String>) -> String {
    let ends = Instant::now() + Duration::from_secs(180);
    loop {
        match console.recv_timeout(ends.saturating_duration_since(Instant::now())) {
            Ok(line) if line.contains(start) => {
                seen.push(line.clone());
                return line;
            }
            Ok(line) => seen.push(line),
            Err(_) => panic!("the tab never printed `{start}`; its console:\n{}", seen.join("\n")),
        }
    }
}

/// A saved script reaches the tab: one that throws at once says so there.
#[test]
fn frost_dev_web_plays_a_game_in_csharp_and_a_saved_script_reaches_the_tab() {
    if !allowed("frost_dev_web_plays_a_game_in_csharp_and_a_saved_script_reaches_the_tab") {
        return;
    }
    let (dev, mut printed, project) = started("web_csharp_dev");
    let mut first = String::new();
    printed.read_line(&mut first).unwrap();
    let url = first.trim().strip_prefix("serving ").unwrap_or_else(|| panic!("frost dev printed: {first}"));
    let mut browser =
        Browser::open(&format!("{url}?backend=gl&size=320x180"), project.with_file_name("chrome"));
    let (console, mut seen) = (browser.console(), Vec::new());
    wait_for(&console, "frost_player: playing game.toml", &mut seen);
    std::thread::sleep(Duration::from_millis(1000));
    // A script that throws at once: what the tab says after the save is the saved script's.
    let script = fs::read_to_string(project.join("main.cs")).unwrap();
    let thrown = "order.Clear();\n        if (game.Steps != -1) throw new System.InvalidOperationException(\"saved\");";
    fs::write(project.join("main.cs"), script.replacen("order.Clear();", thrown, 1)).unwrap();
    wait_for(&console, "InvalidOperationException: saved", &mut seen);
    drop(browser);
    drop(dev);
}

/// The tab holds at step 120 of the recording, a script is saved, and the tab steps on: each
/// world after is the desktop's with the saved code swapped in before step 121, and the page
/// was never loaded again.
#[test]
fn a_csharp_script_saved_under_frost_dev_web_is_swapped_into_the_playing_tab_as_on_a_desktop() {
    if !allowed("a_csharp_script_saved_under_frost_dev_web_is_swapped_into_the_playing_tab_as_on_a_desktop") {
        return;
    }
    let (dev, mut printed, project) = started("web_csharp_dev_swap");
    let mut first = String::new();
    printed.read_line(&mut first).unwrap();
    let url = first.trim().strip_prefix("serving ").unwrap_or_else(|| panic!("frost dev printed: {first}"));
    let page = format!("{url}?backend=gl&size=320x180&hold=120");
    let mut browser =
        Browser::open_with(&page, project.with_file_name("chrome"), &["--remote-debugging-port=0"]);
    let (console, mut seen) = (browser.console(), Vec::new());
    let port = devtools::port_in(&wait_for(&console, "DevTools listening on ", &mut seen)).unwrap();
    wait_for(&console, "a development page: it takes", &mut seen);
    wait_for(&console, "holding at step 120", &mut seen);
    let mut tools = devtools::DevTools::connect(&devtools::page_socket(port, url));
    let mut asked = |expression: &str| {
        let said = tools
            .call("Runtime.evaluate", serde_json::json!({ "expression": expression, "returnByValue": true }));
        said["result"]["value"].as_str().map(str::to_owned).unwrap_or_else(|| said.to_string())
    };

    let script = project.join("main.cs");
    let new =
        fs::read_to_string(&script).unwrap().replace("drifter.Vy[i] * dt;", "drifter.Vy[i] * dt * 1.5f;");
    let saved = Instant::now();
    fs::write(&script, &new).unwrap();
    let loaded = wait_for(&console, "frost_dev: loaded main.cs in ", &mut seen);
    let to_tab = saved.elapsed();
    let mut line = String::new();
    while !line.contains("sent script.reload") {
        line.clear();
        printed.read_line(&mut line).unwrap();
    }
    println!(
        "save to the tab's runtime: {:.1} ms; {}; {}",
        to_tab.as_secs_f64() * 1000.0,
        line.trim(),
        loaded
    );
    // The engine takes the file between two frames: give it one.
    std::thread::sleep(Duration::from_millis(200));
    asked("frost.drive(true); ''");
    let mut held = Vec::new();
    for (to, steps) in [(121, 1), (150, 29), (200, 50)] {
        asked(&format!("frost.advance({steps}); ''"));
        held.push((to, asked("frost.checksum()")));
    }
    // `frost dev` takes the save in after it sent it: stopped in that compile, the compiler it
    // started would write its library on, under the next run's (a compile cut short).
    std::thread::sleep(Duration::from_secs(3));
    drop(browser);
    drop(dev);
    assert_eq!(
        seen.iter().filter(|line| line.contains("frost_player: playing")).count(),
        1,
        "the page was never loaded again: {}",
        seen.join("\n")
    );

    // The game's script was compiled ahead of the save, to warm the compiler, as a save is.
    let said = fs::read_to_string(project.with_file_name("said.txt")).unwrap();
    assert!(!said.contains("warming the C# compiler"), "{said}");

    // The desktop: the recording to step 120 (it holds `right` from step 101), then nothing,
    // as the tab's keys were, with the saved code swapped in before step 121.
    let input = project.join("input.toml");
    let recording =
        "recording = [\n    { steps = 100 },\n    { steps = 20, right = 1 },\n    { steps = 80 },\n]\n";
    fs::write(&input, recording).unwrap();
    let swapped = project.with_file_name("swapped").join("main.cs");
    fs::create_dir_all(swapped.parent().unwrap()).unwrap();
    fs::write(&swapped, &new).unwrap();
    fs::write(&script, fs::read_to_string(fixture("csharp/web").join("main.cs")).unwrap()).unwrap();
    for (to, checksum) in held {
        let run = frost()
            .args(["run", "--headless", "--steps", &to.to_string(), "--input"])
            .arg(&input)
            .arg("--reload")
            .arg(format!("121={}", swapped.display()))
            .arg(project.join("game.toml"))
            .output()
            .unwrap();
        let printed = String::from_utf8_lossy(&run.stdout).into_owned();
        let desktop = printed
            .lines()
            .find_map(|line| line.strip_prefix("world checksum: "))
            .unwrap_or_else(|| panic!("{printed}{}", String::from_utf8_lossy(&run.stderr)));
        assert_eq!(checksum, desktop, "the world after step {to}");
    }
}
