//! `frost dev --web`: a saved script, scene or time asked for on standard input reaches an
//! open tab, and a save that does not compile reaches none.

use super::browser::*;

#[test]
fn a_saved_script_reaches_an_open_tab_and_a_broken_one_does_not() {
    if !web_allowed("a_saved_script_reaches_an_open_tab_and_a_broken_one_does_not") {
        return;
    }
    let folder = scratch("web_dev");
    let project = folder.join("project");
    fs::create_dir_all(&project).unwrap();
    for file in ["game.toml", "demo.toml", "demo.luau"] {
        fs::copy(fixtures().join(file), project.join(file)).unwrap();
    }
    let script = project.join("demo.luau");
    let original = fs::read_to_string(&script).unwrap();

    let mut dev = frost()
        .args(["dev", "--web", "--exit-after", "90"])
        .arg(project.join("game.toml"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut told = dev.stdin.take().unwrap();
    let mut printed = BufReader::new(dev.stdout.take().unwrap());
    let mut first = String::new();
    printed.read_line(&mut first).unwrap();
    let url = first
        .trim()
        .strip_prefix("serving ")
        .unwrap_or_else(|| panic!("frost dev printed: {first}"))
        .to_owned();

    let mut browser = Browser::open(&format!("{url}?size=960x540"), folder.join("chrome"));
    let console = browser.console();
    let wait_for = |start: &str| {
        let ends = Instant::now() + Duration::from_secs(30);
        loop {
            let left = ends.saturating_duration_since(Instant::now());
            match console.recv_timeout(left) {
                Ok(line) if line.starts_with(start) => return line,
                Ok(_) => {}
                Err(_) => panic!("the tab never printed a line starting with: {start}"),
            }
        }
    };
    wait_for("frost_player: playing game.toml");
    // Let the tab's socket open and the game run a little.
    std::thread::sleep(Duration::from_millis(1500));

    let saved = Instant::now();
    fs::write(&script, original.replace("jump_speed = 620", "jump_speed = 900")).unwrap();
    let reloaded = wait_for("frost_player: reloaded demo.luau at step ");
    println!("{reloaded}, {} ms after the save", saved.elapsed().as_millis());
    let step: u64 = reloaded.rsplit(' ').next().unwrap().parse().unwrap();
    assert!(step > 30, "the game was running, and went on: {reloaded}");

    // A save that does not compile is stopped at the server: the tab hears nothing.
    fs::write(&script, "function step(dt)\n  oops(\n").unwrap();
    std::thread::sleep(Duration::from_millis(700));
    assert!(console.try_recv().is_err(), "the tab was sent nothing");
    fs::write(&script, &original).unwrap();
    wait_for("frost_player: reloaded demo.luau at step ");

    // Time, in the protocol's words on standard input: pause, single steps, slow motion.
    let step_of = |line: String| line.rsplit(' ').next().unwrap().parse::<u64>().unwrap();
    writeln!(told, r#"{{"jsonrpc":"2.0","id":1,"method":"game.time","params":{{"rate":0}}}}"#).unwrap();
    let paused = step_of(wait_for("frost_player: rate 0 at step "));
    std::thread::sleep(Duration::from_millis(500));
    writeln!(told, r#"{{"jsonrpc":"2.0","id":2,"method":"game.step","params":{{"steps":3}}}}"#).unwrap();
    let stepped = step_of(wait_for("frost_player: stepped to step "));
    assert_eq!(stepped, paused + 3, "half a second passed and only the three steps ran");
    writeln!(told, r#"{{"jsonrpc":"2.0","id":3,"method":"game.time","params":{{"rate":0.25}}}}"#).unwrap();
    assert_eq!(step_of(wait_for("frost_player: rate 0.25 at step ")), stepped);
    std::thread::sleep(Duration::from_millis(2000));
    writeln!(told, r#"{{"jsonrpc":"2.0","id":4,"method":"game.time","params":{{"rate":1}}}}"#).unwrap();
    let slow = step_of(wait_for("frost_player: rate 1 at step ")) - stepped;
    println!("two seconds at a quarter speed ran {slow} steps");
    assert!((15..=45).contains(&slow), "about 30 steps in two seconds at a quarter speed, not 120: {slow}");
    // What is not about time, or is out of range, is refused here and sent to no tab.
    writeln!(told, r#"{{"jsonrpc":"2.0","id":5,"method":"game.time","params":{{"rate":9}}}}"#).unwrap();
    writeln!(told, r#"{{"jsonrpc":"2.0","id":6,"method":"world.entities"}}"#).unwrap();

    // A saved scene is fetched by the tab and handed to its engine, which loads the game
    // again from the files as they are now: no new page, no new download of the player.
    let scene = fs::read_to_string(project.join("demo.toml")).unwrap();
    fs::write(project.join("demo.toml"), scene.replace("x = 120, y = 118", "x = 400, y = 118")).unwrap();
    wait_for("frost_player: restarted, demo.toml changed");

    drop(browser);
    dev.kill().unwrap();
    let mut rest = String::new();
    printed.read_to_string(&mut rest).unwrap();
    let mut errors = String::new();
    dev.stderr.take().unwrap().read_to_string(&mut errors).unwrap();
    dev.wait().unwrap();
    assert_eq!(rest.matches("demo.luau: sent script.reload to 1 tab").count(), 2, "{rest}");
    assert!(rest.contains("demo.toml: sent files.changed to 1 tab"), "{rest}");
    assert_eq!(rest.matches("game.time: sent to 1 tab").count(), 3, "{rest}");
    assert!(rest.contains("game.step: sent to 1 tab"), "{rest}");
    assert!(
        errors.contains("frost dev: E0413") && errors.contains("must be 0 (paused) or from 0.1 to 4."),
        "{errors}"
    );
    assert!(errors.contains("frost dev: E0516: only game.time and game.step are taken here"), "{errors}");
    assert!(
        errors.contains("frost dev: demo.luau does not load, so the tabs keep what they have.\n  E0301"),
        "{errors}"
    );
}
