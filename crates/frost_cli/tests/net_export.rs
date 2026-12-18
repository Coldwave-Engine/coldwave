//! A shipped game and the network: `frost export desktop` gives the player the `net`
//! feature for a game with a `[net]` table and only then, and two exported Duel players
//! play each other on 127.0.0.1 with no window.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A player started by a test, ended when the test is, however it ends: one left playing
/// after a test failed would print into a pipe nobody reads.
struct Ends(std::process::Child);

impl std::ops::Deref for Ends {
    type Target = std::process::Child;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for Ends {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A sentence only the network code holds: what a dropped peer is told.
const MARK: &str = "the others played on without you";
/// A sentence only the player's test flags hold: what `--condition` is to look like.
const TESTS_MARK: &str = "LATENCY_MS,JITTER_MS,LOSS";

fn holds(bytes: &[u8], mark: &str) -> bool {
    bytes.windows(mark.len()).any(|window| window == mark.as_bytes())
}

/// Exports a fixture for this system, with its recording, and answers the player and
/// what `frost export` said. `testing`: with the player's test flags (`--keys`, `--sums`,
/// `--condition`, `--menu`: the `net-test` feature), which a game ships without.
fn export(game: &str, folder: &str, recording: bool, testing: bool) -> (PathBuf, String) {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
    let _ = std::fs::remove_dir_all(&out);
    let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
    command.args(["export", "desktop"]).arg(root().join("fixtures").join(game)).arg("--out").arg(&out);
    if recording {
        command.arg("--recording");
    }
    if testing {
        command.env("FROST_NET_TEST", "1");
    }
    let done = command.output().unwrap();
    let said = String::from_utf8_lossy(&done.stderr).into_owned();
    assert!(done.status.success(), "{said}");
    // The player is named by the project's `title` (Pong's is "Pong"), or its folder: on a
    // disk that tells cases apart, `pong` is not Pong's player.
    let project = std::fs::read_to_string(root().join("fixtures").join(game)).unwrap();
    let title =
        project.lines().find_map(|line| Some(line.strip_prefix("title = ")?.trim_matches('"').to_owned()));
    let name = title.unwrap_or_else(|| {
        Path::new(game).parent().unwrap().file_name().unwrap().to_string_lossy().into_owned()
    });
    (out.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)), said)
}

#[test]
fn a_game_with_a_net_table_ships_the_network_and_one_without_ships_none() {
    let (duel, said) = export("duel/game.toml", "net_export_duel", false, false);
    assert!(said.contains(",net)"), "the player of a game with [net] is built with the network: {said}");
    assert!(holds(&std::fs::read(&duel).unwrap(), MARK), "and holds its code");
    // The flags that make a link worse or a run a test's are not in a game that ships.
    assert!(!holds(&std::fs::read(&duel).unwrap(), TESTS_MARK), "and none of the test flags' code");
    for flag in ["--keys", "--sums", "--condition", "--menu"] {
        let mut args = vec!["--join", "127.0.0.1:9", "--for", "1", flag];
        if flag != "--keys" {
            args.push(if flag == "--condition" { "30,10,0.1" } else { "x.toml" });
        }
        let ran = Command::new(&duel).args(&args).output().unwrap();
        let said = String::from_utf8_lossy(&ran.stderr);
        assert!(
            !ran.status.success() && said.contains(&format!("E0801: `{flag}` is not an option")),
            "{flag}: {said}"
        );
    }
    // A player whose standard output nobody reads any more (a program that stopped
    // reading, a test that ended) ends quietly: no panic for a line it could not write.
    let picture = Path::new(env!("CARGO_TARGET_TMPDIR")).join("net_export_unread.png");
    let mut unread = Command::new(&duel)
        .args(["--picture-at", "2", "--out"])
        .arg(&picture)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(unread.stdout.take());
    let ended = unread.wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&ended.stderr).into_owned();
    if said.contains("E0201") {
        println!("SKIPPED the unread player's picture: this machine has no graphics adapter (E0201)");
    } else {
        assert!(ended.status.success() && !said.contains("panicked"), "{said}");
    }
    let (pong, said) = export("pong/game.toml", "net_export_pong", false, false);
    assert!(!said.contains(",net"), "{said}");
    assert!(!holds(&std::fs::read(&pong).unwrap(), MARK), "a game without [net] ships no network code");
}

/// Two exported Duel players, `--host` and `--join`, play 60 s with no window under
/// 30 ms +-10 and 10% loss each way: every confirmed step's checksum equal on both and
/// to the recording's played by `frost` alone.
#[test]
#[ignore = "real time: 60 s of play, by hand in a release build"]
fn two_exported_players_play_each_other_for_a_minute() {
    let mut error = f64::INFINITY;
    for _ in 0..3 {
        error = error.min(two_exported_players_play_each_other_for_a_minute_sample());
        if error < 0.5 {
            break;
        }
    }
    assert!(error < 0.5, "60 s of play, best of at most 3: {error} s from real time");
}

fn two_exported_players_play_each_other_for_a_minute_sample() -> f64 {
    let (player, _) = export("duel/game.toml", "net_export_pair", true, true);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("net_export_pair_sums");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let sums = [folder.join("host.txt"), folder.join("peer.txt")];
    let args = |sums: &Path| {
        ["--for", "60", "--condition", "30,10,0.1", "--sums", sums.to_str().unwrap()]
            .map(str::to_owned)
            .to_vec()
    };
    let mut host = Ends(
        Command::new(&player).args(args(&sums[0])).arg("--host").stdout(Stdio::piped()).spawn().unwrap(),
    );
    let mut said = BufReader::new(host.stdout.take().unwrap());
    let mut first = String::new();
    while !first.starts_with("hosting at ") {
        first.clear();
        assert!(said.read_line(&mut first).unwrap() > 0, "the host printed no address");
    }
    let address = first.trim().strip_prefix("hosting at ").unwrap().to_owned();
    let peer = Command::new(&player).args(args(&sums[1])).args(["--join", &address]).output().unwrap();
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut said, &mut rest).unwrap();
    assert!(host.wait().unwrap().success());
    assert!(peer.status.success(), "{}", String::from_utf8_lossy(&peer.stderr));
    let peer_said = String::from_utf8_lossy(&peer.stdout).into_owned();
    println!("host:\n{rest}peer:\n{peer_said}");
    let mut error = 0.0_f64;
    for said in [&rest, &peer_said] {
        let line = said.lines().find(|line| line.contains(" steps in ")).unwrap();
        let took: f64 = line.split(" steps in ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
        assert!(took.is_finite(), "{line}");
        error = error.max((took - 60.0).abs());
        assert!(line.ends_with("3600 confirmed"), "{line}");
    }
    let read =
        |file: &Path| std::fs::read_to_string(file).unwrap().lines().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(read(&sums[0]).len(), 3600);
    assert_eq!(read(&sums[0]), read(&sums[1]), "the two players' checksums at every confirmed step");
    assert_eq!(read(&sums[0]), alone(3600), "and the recording's, played alone");
    error
}

/// Duel's recording played alone by `frost`, step by step: the checksum after each step.
fn alone(steps: u64) -> Vec<String> {
    let mut serve = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", root().join("fixtures/duel/game.toml").to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = serve.stdin.take().unwrap();
    let mut output = BufReader::new(serve.stdout.take().unwrap());
    let mut alone = Vec::new();
    for step in 1..=steps {
        use std::io::Write;
        writeln!(input, r#"{{"jsonrpc":"2.0","id":{step},"method":"game.seek","params":{{"step":{step}}}}}"#)
            .unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        let reply: serde_json::Value = serde_json::from_str(&line).unwrap();
        alone.push(reply["result"]["checksum"].as_str().unwrap().to_owned());
    }
    drop(input);
    serve.wait().unwrap();
    alone
}

/// Two exported players of Duel with its own menu (`lobby.toml`), no window, each walked
/// through its menu by a recording (`host.toml`: HOST; `join.toml`: down to JOIN), into a
/// 30 s game under 30 ms +-10 and 10% loss each way: every confirmed step's checksum equal
/// on both and to Duel's recording played alone, from step 0 of the court.
#[test]
#[ignore = "real time: a menu and 30 s of play, by hand in a release build"]
fn two_exported_players_walk_their_menus_into_a_game_together() {
    let mut error = f64::INFINITY;
    for _ in 0..3 {
        error = error.min(two_exported_players_walk_their_menus_into_a_game_together_sample());
        if error < 0.5 {
            break;
        }
    }
    assert!(error < 0.5, "30 s of play, best of at most 3: {error} s from real time");
}

fn two_exported_players_walk_their_menus_into_a_game_together_sample() -> f64 {
    let (player, said) = export("duel/lobby.toml", "net_export_lobby", true, true);
    assert!(said.contains(",net,net-test)"), "{said}");
    // The address the menus host and join at, when they name none: a free port.
    let project = player.with_file_name("game").join("game.toml");
    let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let text = std::fs::read_to_string(&project).unwrap();
    assert!(text.contains("address = \"127.0.0.1:7170\""), "{text}");
    std::fs::write(&project, text.replace("127.0.0.1:7170", &format!("127.0.0.1:{port}"))).unwrap();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("net_export_lobby_sums");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let sums = [folder.join("host.txt"), folder.join("peer.txt")];
    let args = |menu: &str, sums: &Path| {
        let menu = root().join("fixtures/duel").join(menu);
        let menu = menu.to_str().unwrap().to_owned();
        let sums = sums.to_str().unwrap().to_owned();
        ["--for", "30", "--condition", "30,10,0.1", "--menu", &menu, "--sums", &sums]
            .map(str::to_owned)
            .to_vec()
    };
    let mut host =
        Ends(Command::new(&player).args(args("host.toml", &sums[0])).stdout(Stdio::piped()).spawn().unwrap());
    let mut said = BufReader::new(host.stdout.take().unwrap());
    let mut first = String::new();
    while !first.starts_with("hosting at ") {
        first.clear();
        assert!(said.read_line(&mut first).unwrap() > 0, "the host's menu never hosted");
    }
    assert_eq!(first.trim(), format!("hosting at 127.0.0.1:{port}"));
    let peer = Command::new(&player).args(args("join.toml", &sums[1])).output().unwrap();
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut said, &mut rest).unwrap();
    assert!(host.wait().unwrap().success());
    assert!(peer.status.success(), "{}", String::from_utf8_lossy(&peer.stderr));
    let peer_said = String::from_utf8_lossy(&peer.stdout).into_owned();
    println!("host:\n{rest}peer:\n{peer_said}");
    assert!(
        rest.contains("joined as player 1") && peer_said.contains("joined as player 2"),
        "{rest}{peer_said}"
    );
    let mut error = 0.0_f64;
    for said in [&rest, &peer_said] {
        let line = said.lines().find(|line| line.contains(" steps in ")).unwrap();
        let took: f64 = line.split(" steps in ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
        assert!(took.is_finite(), "{line}");
        error = error.max((took - 30.0).abs());
        assert!(line.ends_with("1800 confirmed"), "{line}");
    }
    let read =
        |file: &Path| std::fs::read_to_string(file).unwrap().lines().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(read(&sums[0]).len(), 1800);
    assert_eq!(read(&sums[0]), read(&sums[1]), "the two players' checksums at every confirmed step");
    assert_eq!(read(&sums[0]), alone(1800), "and Duel's recording's, played alone");
    error
}

/// Two exported players of Duel with its menu, the host's game beginning with the host
/// alone (`[net] begin_with = 1`, written into the export's copy): the second's menu joins
/// the game under way, and that player, killed as a crash kills it and dropped by the host,
/// is started again and its menu's JOIN takes its seat back with the token it kept beside
/// its saves (each player's HOME is a folder of this test's). Under 30 ms +-10 and 10% loss
/// each way; the one that came back holds the host's checksum at every step from its moment.
#[test]
#[ignore = "real time: about a minute of play, by hand in a release build"]
fn an_exported_player_joins_late_by_its_menu_and_after_a_crash_takes_its_seat_back() {
    let (player, said) = export("duel/lobby.toml", "net_export_rejoin", true, true);
    assert!(said.contains(",net,net-test)"), "{said}");
    let project = player.with_file_name("game").join("game.toml");
    let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let text = std::fs::read_to_string(&project).unwrap();
    let text = text.replace("127.0.0.1:7170", &format!("127.0.0.1:{port}"));
    std::fs::write(
        &project,
        text.replace("start = \"court.toml\"", "start = \"court.toml\"\nbegin_with = 1"),
    )
    .unwrap();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("net_export_rejoin_runs");
    let _ = std::fs::remove_dir_all(&folder);
    let (host_home, peer_home) = (folder.join("host-home"), folder.join("peer-home"));
    std::fs::create_dir_all(&host_home).unwrap();
    std::fs::create_dir_all(&peer_home).unwrap();
    let sums = [folder.join("host.txt"), folder.join("peer.txt")];
    let start = |menu: &str, home: &Path, sums: &Path| {
        let menu = root().join("fixtures/duel").join(menu);
        Command::new(&player)
            .args(["--for", "40", "--condition", "30,10,0.1", "--menu"])
            .arg(menu)
            .arg("--sums")
            .arg(sums)
            .env("HOME", home)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let mut host = Ends(start("host.toml", &host_home, &sums[0]));
    let mut said = BufReader::new(host.stdout.take().unwrap());
    let mut first = String::new();
    while !first.starts_with("hosting at ") {
        first.clear();
        assert!(said.read_line(&mut first).unwrap() > 0, "the host's menu never hosted");
    }
    // The first: joins late, plays a while, and is killed.
    let mut late = Ends(start("join.toml", &peer_home, &folder.join("killed.txt")));
    let mut late_said = BufReader::new(late.stdout.take().unwrap());
    let mut line = String::new();
    while !line.starts_with("joined as player 2") {
        line.clear();
        assert!(late_said.read_line(&mut line).unwrap() > 0, "the late joiner never joined");
    }
    std::thread::sleep(std::time::Duration::from_secs(5));
    // Beside the game's saves, wherever this system keeps them under HOME.
    fn find(folder: &Path) -> Option<PathBuf> {
        std::fs::read_dir(folder).ok()?.flatten().find_map(|entry| match entry.path() {
            path if path.is_dir() => find(&path),
            path => (path.file_name()? == "net-seat.toml").then_some(path),
        })
    }
    let kept = find(&peer_home).map(std::fs::read_to_string);
    late.kill().unwrap();
    late.wait().unwrap();
    let kept = kept.expect("the joiner kept its seat beside its saves").unwrap();
    assert!(kept.contains(&format!("127.0.0.1:{port}")) && kept.contains("token = "), "{kept}");
    // Dropped by the host after its 10 s; then the same player, started again.
    std::thread::sleep(std::time::Duration::from_secs(12));
    let back = start("join.toml", &peer_home, &sums[1]);
    let back = back.wait_with_output().unwrap();
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut said, &mut rest).unwrap();
    assert!(host.wait().unwrap().success(), "{rest}");
    assert!(back.status.success(), "{}", String::from_utf8_lossy(&back.stdout));
    let back_said = String::from_utf8_lossy(&back.stdout).into_owned();
    println!("host:\n{rest}back:\n{back_said}");
    assert!(back_said.contains("joined as player 2"), "{back_said}");
    let read =
        |file: &Path| std::fs::read_to_string(file).unwrap().lines().map(str::to_owned).collect::<Vec<_>>();
    let (all, came_back) = (read(&sums[0]), read(&sums[1]));
    assert_eq!(all.len(), 2400);
    assert!(came_back.len() >= 600 && came_back.len() < 2400, "{} steps from its moment", came_back.len());
    assert_eq!(
        came_back[..],
        all[all.len() - came_back.len()..],
        "the one back, the host's checksum at every step"
    );
}
