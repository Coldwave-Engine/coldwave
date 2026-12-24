//! A room of sixteen: `fixtures/sixteen` (3D, twenty-four runners, a hundred crates) in a page
//! with a line of 40 ms each way, and fifteen `frost run --headless --join`, each looking round
//! at every step as a hand with a mouse does. Every checksum is one, and what a step costs the
//! page and what the page's line carries are printed (docs/multiplayer.md, "More than eight").
//! `FROST_WEB_TESTS=1 cargo test -p frost_cli --features relay --test web sixteen`.

use super::browser::*;
use super::page::Driven;
use super::relay::{confirmed, done, relay_behind, Running};

/// The players a room has: fewer to compare with (`FROST_SIXTEEN=8`).
fn players() -> usize {
    std::env::var("FROST_SIXTEEN").ok().and_then(|n| n.parse().ok()).unwrap_or(16)
}

/// `steps` steps of one player: turns that change at every step, runs, jumps and shots.
fn recorded(player: usize, steps: usize) -> String {
    let mut dice = player as u64 * 7919 + 1;
    let mut roll = |most: u64| {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (dice >> 33) % most
    };
    let mut rows = String::new();
    let (mut x, mut z, mut fire) = (0, 0, 0);
    for step in 0..steps {
        if step % 20 == 0 {
            (x, z, fire) = (roll(3) as i64 - 1, roll(3) as i64 - 1, roll(2));
        }
        let (look_x, look_y) = (roll(4000) as f64 / 500.0 - 4.0, roll(1000) as f64 / 500.0 - 1.0);
        let jump = u8::from(roll(60) == 0);
        rows += &format!(
            "    {{ player = {player}, steps = 1, move_x = {x}, move_z = {z}, look_x = {look_x}, look_y = {look_y}, jump = {jump}, fire = {fire} }},\n"
        );
    }
    rows
}

#[test]
fn sixteen_players_play_one_room_and_a_page_keeps_its_time() {
    if !web_allowed("sixteen_players_play_one_room_and_a_page_keeps_its_time") {
        return;
    }
    let folder = scratch("web_sixteen");
    let relay = relay_behind(&folder, "open", Duration::from_millis(40));
    let project = folder.join("sixteen");
    fs::create_dir_all(project.join("art")).unwrap();
    for file in ["scene.toml", "field.luau", "art/box.shape.toml", "art/runner.shape.toml"] {
        fs::copy(fixture("sixteen").join(file), project.join(file)).unwrap();
    }
    // The fixture without its replay, which is of its own recording, and with a longer one.
    let text = fs::read_to_string(fixture("sixteen").join("game.toml")).unwrap();
    let cut = |text: &str, from: &str, to: &str| {
        let from = text.find(from).unwrap();
        (text[..from].to_owned(), text[from + text[from..].find(to).unwrap()..].to_owned())
    };
    let (head, rest) = cut(&text, "replay = ", "\n[window]");
    let (rest, keys) = cut(&rest, "recording = ", "\n[input.keys]");
    let text = format!("{head}{rest}recording = \"hands.toml\"\n{keys}")
        .replace("wss://relay.example.com", &format!("ws://127.0.0.1:{}", relay.port))
        .replace("d29a82645cce993b4460e914f7083194b9929a0576f2532a8d1c3a320a788a6a", &relay.public);
    let game = project.join("game.toml");
    fs::write(&game, text).unwrap();
    let hands: String = (0..16).map(|player| recorded(player, 1500)).collect();
    fs::write(project.join("hands.toml"), format!("recording = [\n{hands}]\n")).unwrap();

    let site = folder.join("site");
    done(frost().env("FROST_NET_TEST", "1").args(["export", "web"]).arg(&game).arg("--out").arg(&site));
    let (served, _reports) = serve(site);
    let mut page = Driven::open(served, "gpu", "640x360", folder.join("chrome"));
    let began = Instant::now();
    while confirmed(&mut page).is_empty() {
        assert!(began.elapsed() < Duration::from_secs(30), "no seat: {:?}", page.said());
        std::thread::sleep(Duration::from_millis(50));
    }
    let room = page.run("return location.hash;").as_str().unwrap()[1..].to_owned();
    let others: Vec<(Running, PathBuf)> = (1..players())
        .map(|n| {
            let sums = folder.join(format!("sums-{n}.txt"));
            let one = frost()
                .args([
                    "run",
                    "--headless",
                    "--join",
                    &room,
                    "--seconds",
                    "24",
                    "--condition",
                    "40,5,0.01",
                    "--sums",
                ])
                .arg(&sums)
                .arg(&game)
                .stdout(fs::File::create(folder.join(format!("said-{n}.txt"))).unwrap())
                .stderr(fs::File::create(folder.join(format!("err-{n}.txt"))).unwrap())
                .spawn()
                .unwrap();
            (Running(one), sums)
        })
        .collect();
    let log = folder.join("relay.txt");
    let seated = || fs::read_to_string(&log).unwrap().matches("\"event\":\"seated\"").count();
    while seated() < players() {
        let all = || (1..players()).map(|n| fs::read_to_string(folder.join(format!("err-{n}.txt"))).unwrap());
        assert!(
            began.elapsed() < Duration::from_secs(40),
            "{} seated: {:?}",
            seated(),
            all().collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    println!("{} players seated {} ms after the page had its seat", players(), began.elapsed().as_millis());
    std::thread::sleep(Duration::from_secs(4));

    // Ten seconds of it, a key held now and then.
    let from = confirmed(&mut page).last().unwrap().0;
    let carried = relay.carried();
    page.run("frost.profile(true); return 0;");
    let measured = Instant::now();
    for n in 0..20 {
        page.key(n % 2 == 0, ("w", "KeyW", 87));
        std::thread::sleep(Duration::from_millis(500));
    }
    let taken = measured.elapsed().as_secs_f64();
    let now = relay.carried();
    let timings = page.run("var t = frost.timings(); return { ms: t.ms, steps: t.steps, fps: t.fps, gap: t.gap_ms, text: t.text };");
    let to = confirmed(&mut page).last().unwrap().0;
    println!(
        "a frame's work in the page: {} at {} frames a second\n{}",
        timings["ms"],
        timings["fps"],
        timings["text"].as_str().unwrap()
    );
    println!("steps {from} to {to} confirmed in {taken:.1} s");
    let hour = |bytes: u64| bytes as f64 / taken * 3600.0 / 1e6;
    println!(
        "the page's line, WebSocket and all: {:.1} MB an hour to the page ({:.0} bytes a step), {:.1} MB from it",
        hour(now.0 - carried.0),
        (now.0 - carried.0) as f64 / taken / 60.0,
        hour(now.1 - carried.1)
    );
    assert!((to - from) as f64 > 0.9 * 60.0 * taken - 60.0, "the page keeps its time");

    let page = confirmed(&mut page);
    let mut compared = 0;
    for (mut one, sums) in others {
        assert!(one.0.wait().unwrap().success(), "{sums:?}");
        let sums = fs::read_to_string(&sums).unwrap();
        let sums: Vec<&str> = sums.lines().collect();
        for (step, sum) in page.iter().filter(|(step, _)| *step <= sums.len() && !sums[step - 1].is_empty()) {
            assert_eq!(sum, sums[step - 1], "at step {step}");
            compared += 1;
        }
    }
    println!("{compared} checksums compared, every one the same");
    assert!(compared >= 10 * (players() - 1), "{compared}");
}
