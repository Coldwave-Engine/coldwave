//! `frost run`'s own tests: how its command line is read and what it says.
use super::*;

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn a_full_command_line_is_read_in_any_order() {
    let line = "--shot out.png game.toml --steps 360 --shot 90=a=b.png --reload 150=new/demo.luau --frames out --every 30 --to 300 --input run.toml --sounds --wav a.wav --state --record a.jsonl --saves kept --size 640x360 --frame 1060x540 --player 1 --headless --shot 0=start.png --overlay physics --set tuning.jump=280 --set a.b=-0.5 --beside ref.png";
    let options = parse(&args(line)).unwrap();
    assert_eq!(
        options,
        Options {
            steps: 360,
            shots: vec![
                (None, "out.png".into()),
                (Some(90), "a=b.png".into()),
                (Some(0), "start.png".into())
            ],
            frames: Some("out".into()),
            overlay: true,
            span: (1, Some(300), 30),
            input: Some("run.toml".into()),
            reload: Some((150, "new/demo.luau".into())),
            set: vec![("jump".into(), "280".into()), ("a.b".into(), "-0.5".into())],
            beside: Some("ref.png".into()),
            compare: None,
            sounds: true,
            wav: Some("a.wav".into()),
            state: true,
            record: Some("a.jsonl".into()),
            saves: Some("kept".into()),
            size: Some((640, 360)),
            frame: Some((1060, 540)),
            player: PlayerId(1),
            touch: false,
            safe: Vec::new(),
            splash: None,
            game: "game.toml".into()
        }
    );
    let plain = parse(&args("--headless --steps 0 level.toml")).unwrap();
    assert_eq!((plain.steps, plain.shots, plain.frames, plain.reload), (0, vec![], None, None));
    assert_eq!((plain.span, plain.input), ((1, None, 1), None));
    // A file name with `=` in it and no step before it is still a file name.
    let odd = parse(&args("--headless --steps 1 --shot a=b.png level.toml")).unwrap();
    assert_eq!(odd.shots, [(None, PathBuf::from("a=b.png"))]);
    assert_eq!(plain.player, PlayerId(0), "player 0 is shown until another is asked for");
    assert!(!plain.sounds, "sounds are printed only when asked for");
    assert_eq!((plain.record, plain.wav), (None, None));
    let flipped =
        parse(&args("--headless --steps 9 --shot a.png --compare tuning.fog=0.5 level.toml")).unwrap();
    assert_eq!(flipped.compare, Some(("fog".into(), "0.5".into())));
}

#[test]
fn every_bad_command_line_is_a_usage_error_that_says_what_to_add() {
    let cases = [
        ("--steps 3 level.toml", "Add `--headless`"),
        ("--headless level.toml", "Add `--steps N`"),
        ("--headless --steps 3", "Add the path of a project file or a scene"),
        ("--headless --steps 3 --reload 150 a.toml", "`--reload 150` is not a step from 1 and a script file"),
        ("--headless --steps 3 --reload 0=a.luau a.toml", "Write it like `--reload 150=demo.luau`"),
        ("--headless --steps 3 --reload soon=a.luau a.toml", "`--reload soon=a.luau` is not a step"),
        ("--headless --steps 3 --reload 5= a.toml", "`--reload 5=` is not a step"),
        ("--headless --steps many level.toml", "`--steps many` is not a whole number"),
        ("--headless --steps 3 --size 640 a.toml", "`--size 640` is not a picture's size"),
        ("--headless --steps 3 --size 0x90 a.toml", "like `--size 640x360`"),
        ("--headless --steps 3 --frame 640 a.toml", "`--frame 640` is not a frame's size"),
        ("--headless --steps 3 --frame 9x5000 a.toml", "like `--frame 640x360`"),
        ("--headless --steps -1 level.toml", "`--steps -1` is not a whole number"),
        ("--headless level.toml --steps", "`--steps` needs a number of steps after it"),
        ("--headless --steps 3 level.toml --shot", "`--shot` needs a PNG file name after it"),
        ("--headless --steps 3 --fast level.toml", "`--fast` is not an option"),
        ("--headless --steps 3 --every 2 level.toml", "Add `--frames DIR`"),
        ("--headless --steps 3 --shot a.png --overlay joints level.toml", "The one overlay is `physics`"),
        ("--headless --steps 3 --overlay physics level.toml", "Add `--shot FILE.png` or `--frames DIR`"),
        ("--headless --steps 3 --beside ref.png level.toml", "Add `--shot FILE.png`"),
        ("--headless --steps 3 --shot a.png --compare fog level.toml", "Write it like `--compare jump=280`"),
        ("--headless --steps 3 --shot a.png --compare fog=1 --frames out level.toml", "with a plain run"),
        (
            "--headless --steps 3 --frames out --every 0 level.toml",
            "`--every 0` is not a whole number from 1",
        ),
        (
            "--headless --steps 3 --shot 4=late.png level.toml",
            "`--shot 4=late.png` is after the last step, 3",
        ),
        ("--headless --steps 3 level.toml --input", "`--input` needs a recording file name after it"),
        ("--headless --steps 3 a.toml b.toml", "`b.toml` is a second game"),
    ];
    for (line, says) in cases {
        let message = parse(&args(line)).unwrap_err().to_string();
        assert!(message.starts_with("E0501: ") && message.contains(says), "{line}: {message}");
        assert!(message.ends_with(USAGE), "{message}");
    }
}

#[test]
fn frame_files_sort_in_step_order() {
    assert_eq!(frame_name(1), "frame_00001.png");
    assert_eq!(frame_name(360), "frame_00360.png");
    assert!(frame_name(99) < frame_name(100));
}

#[test]
fn errors_start_with_their_own_code_or_the_code_of_what_failed() {
    let write = RunError::Write { path: "a.png".into(), reason: "full".into() };
    assert!(write.to_string().starts_with("E0503: cannot write a.png (full)."));
    let read = RunError::from(RemoteError::Read { path: "a.toml".into(), reason: "gone".into() });
    assert!(read.to_string().starts_with("E0401: cannot read a.toml (gone)."));
    let connection = RunError::Connection("broken pipe".into());
    assert!(connection.to_string().starts_with("E0508: the connection to the client broke (broken pipe)."));
}

#[test]
fn a_run_with_no_graphics_adapter_goes_on_and_says_so_once_after() {
    let none =
        || RunError::Game(RemoteError::Gfx(frost_gfx::GfxError::NoAdapter { reason: "none here".into() }));
    let mut blind = None;
    assert!(pictured(Err(none()), &mut blind).is_ok());
    assert!(pictured(Err(none()), &mut blind).is_ok());
    assert!(
        blind.as_ref().is_some_and(|error| error.to_string().contains("no graphics adapter")),
        "{blind:?}"
    );
    // Any other failure of a picture still stops the run.
    let unwritable = RunError::Write { path: "x.png".into(), reason: "no room".into() };
    assert!(pictured(Err(unwritable), &mut None).is_err());
}
