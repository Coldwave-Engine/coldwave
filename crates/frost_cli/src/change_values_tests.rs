use frost_remote::Folders;
use std::fs;
use std::path::Path;

/// What this thread counted under a name in the frame just ended: the counters are the
/// thread's own, so tests beside this one add nothing to it.
fn counted(name: &str) -> u64 {
    frost_profile::last_frame().counters.iter().filter(|c| c.name == name).map(|c| c.value).sum()
}

#[test]
fn passing_together_takes_no_field_snapshots_and_replays_nothing() {
    let root = frost_platform::test_folder().join(format!("frost-count-comparison-{}", std::process::id()));
    fs::create_dir_all(root.join("a")).unwrap();
    fs::create_dir_all(root.join("b")).unwrap();
    let game = root.join("game.toml");
    fs::write(&game, "scene = \"s.toml\"\nreplay = { steps = 20, checksum = \"0000000000000000\" }\n")
        .unwrap();
    fs::write(root.join("s.toml"), "[ball]\nTransform = { x = 0 }\n").unwrap();
    let folders = Folders { folder: Some(root.join("b")), with: vec![root.join("a")], ..Folders::default() };
    frost_profile::end_frame();
    let answer = crate::over::tested(&game, &mut [], &folders).unwrap();
    frost_profile::end_frame();
    let (snapshots, replays) = (counted("change.snapshots"), counted("change.replays"));
    fs::remove_dir_all(root).unwrap();
    assert_eq!(answer["passes"], true, "{answer}");
    assert_eq!(snapshots, 0, "a passing together test must not snapshot component fields");
    assert_eq!(replays, 0, "a passing together test must not play any run again");
}

#[test]
#[ignore = "release measurement of the largest fixture recording"]
fn measure_breaker_together() {
    let root = frost_platform::test_folder().join(format!("frost-measure-comparison-{}", std::process::id()));
    fs::create_dir_all(root.join("a")).unwrap();
    fs::create_dir_all(root.join("b")).unwrap();
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/breaker/game.toml");
    for together in [false, true] {
        let folders = Folders {
            folder: Some(root.join("b")),
            with: if together { vec![root.join("a")] } else { vec![] },
            ..Folders::default()
        };
        let start = std::time::Instant::now();
        let answer = crate::over::tested(&game, &mut [], &folders).unwrap();
        assert_eq!(answer["passes"], true, "{answer}");
        eprintln!("Breaker 7236 steps with={together}: {} ms", start.elapsed().as_millis());
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn failing_together_samples_only_the_reported_field_in_its_five_step_window() {
    let root = frost_platform::test_folder().join(format!("frost-count-failure-{}", std::process::id()));
    for folder in ["a", "b"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    let game = root.join("game.toml");
    fs::write(
        &game,
        "scene = 's.toml'\nscripts = ['main.luau']\nreplay = { steps = 20, checksum = '0000000000000000' }\n",
    )
    .unwrap();
    let scene: String = (0..100).map(|n| format!("[ball{n}]\nTransform = {{ x = 0, y = 0 }}\n")).collect();
    fs::write(root.join("s.toml"), scene).unwrap();
    fs::write(root.join("main.luau"), "function step(dt) state.n = (state.n or 0) + 1 end").unwrap();
    fs::write(root.join("b/main.luau"), "function step(dt) state.n = (state.n or 0) + 1 if state.n == 7 then set(find('ball0'), 'Transform', 'x', 1) end end").unwrap();
    let folders = Folders { folder: Some(root.join("b")), with: vec![root.join("a")], ..Folders::default() };
    frost_profile::end_frame();
    let answer = crate::over::tested(&game, &mut [], &folders).unwrap();
    frost_profile::end_frame();
    let (snapshots, replays) = (counted("change.snapshots"), counted("change.replays"));
    fs::remove_dir_all(root).unwrap();
    assert_eq!(answer["differs"]["step"], 7, "{answer}");
    assert_eq!(snapshots, 15, "five samples of one field, for two alone runs and together");
    assert_eq!(replays, 3, "each alone and together is played again once");
    assert_eq!(answer["differs"]["comparison"]["extra_steps"], 21);
}
