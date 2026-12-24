//! A game played through `frost relay` by the real programs: a relay with a key of its
//! own and connect tokens required, on 127.0.0.1, and two `frost run --headless` peers
//! playing fixtures/duel through it for five seconds (300 steps), each player's input its
//! recording. Both must confirm every step with the same checksums. Then `frost relay
//! --check` against the same relay. Built only with the `relay` feature:
//! `cargo test -p frost_cli --features relay --test relay`.
#![cfg(feature = "relay")]

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

fn frost() -> Command {
    Command::new(env!("CARGO_BIN_EXE_frost"))
}

fn said(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// A program ended when dropped, however the test ends.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn two_frost_peers_play_duel_through_a_relay_to_one_checksum_at_every_step() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("relay-duel");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let key = folder.join("relay.key");
    said(&frost().args(["relay", "--new-key", "--out"]).arg(&key).output().unwrap());
    let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let address = format!("127.0.0.1:{port}");
    let config = folder.join("relay.env");
    std::fs::write(
        &config,
        format!(
            "FROST_RELAY_KEY_FILE={}\nFROST_RELAY_LISTEN={address}\nFROST_RELAY_GAMES=duel@*\n",
            key.display()
        ),
    )
    .unwrap();
    let relay = |args: &[&str]| -> String {
        said(&frost().arg("relay").arg("--config").arg(&config).args(args).output().unwrap())
    };
    let public = relay(&["--public-key"])
        .lines()
        .find_map(|line| line.strip_prefix("public key: ").map(str::to_owned))
        .expect("the public key");
    let _relay = Running(
        frost()
            .args(["relay", "--config"])
            .arg(&config)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    std::thread::sleep(std::time::Duration::from_millis(300));

    // The game's server mints a token to make a room, and one to join it once made.
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel/game.toml");
    let peer = |token: &str, end: &[&str], sums: &PathBuf| {
        frost()
            .args(["run", "--headless", "--relay", &address, "--relay-key", &public, "--token", token])
            .args(end)
            .args(["--seconds", "5", "--sums"])
            .arg(sums)
            .arg(&game)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let (host_sums, guest_sums) = (folder.join("host.txt"), folder.join("guest.txt"));
    let mut host = peer(&relay(&["token", "--game", "duel@0", "--own", "1,7"]), &["--host"], &host_sums);
    let mut first = String::new();
    BufReader::new(host.stdout.as_mut().unwrap()).read_line(&mut first).unwrap();
    let code = first
        .strip_prefix("room ")
        .and_then(|rest| rest.get(..6))
        .unwrap_or_else(|| panic!("the host's first line names its room: {first}"))
        .to_owned();
    let guest =
        peer(&relay(&["token", "--game", "duel@0", "--room", &code]), &["--join", &code], &guest_sums);
    let guest = said(&guest.wait_with_output().unwrap());
    let host = said(&host.wait_with_output().unwrap());
    println!("host: {first}{host}\nguest: {guest}");
    let (host_sums, guest_sums) =
        (std::fs::read_to_string(&host_sums).unwrap(), std::fs::read_to_string(&guest_sums).unwrap());
    assert!(host_sums.lines().count() >= 290, "nearly every step of 300 confirmed: {host}");
    let both = host_sums.lines().count().min(guest_sums.lines().count());
    assert!(both >= 290, "{guest}");
    assert_eq!(
        host_sums.lines().take(both).collect::<Vec<_>>(),
        guest_sums.lines().take(both).collect::<Vec<_>>(),
        "the two peers' checksums at every confirmed step"
    );

    // And the relay passes its own check.
    let checked = relay(&["--check", &address, "--game", "duel@0"]);
    assert_eq!(checked.lines().filter(|line| line.starts_with("ok")).count(), 6, "{checked}");
}
