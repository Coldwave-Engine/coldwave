//! Headless tests for what a script asks to be heard: `sound.*` and `music.*`.

use frost_core::{InputFrame, InputMap, Schema, SoundRequest, Value, World};
use frost_script::{ScriptError, ScriptHost};

/// A world with one entity, as the host's own tests have.
fn probe() -> World {
    let mut world = World::new();
    let component = world.declare(Schema::new("Probe").field("n", Value::F32(0.0))).unwrap();
    let entity = world.spawn();
    world.insert(entity, component).unwrap();
    world
}

fn step(host: &mut ScriptHost, world: &mut World) -> Result<(), ScriptError> {
    let map = InputMap::new();
    host.step(world, &InputFrame::new(1, &map), &map, 0.5)
}

#[test]
fn vary_draws_a_pitch_around_the_one_given_from_the_game_s_random_source() {
    let heard = |source: &str| {
        let mut world = probe();
        let mut host = ScriptHost::new();
        host.load("sounds", source).unwrap();
        step(&mut host, &mut world).unwrap();
        let pitches: Vec<f32> = host
            .take_sounds()
            .iter()
            .map(|request| match request {
                SoundRequest::Play { pitch, .. } => *pitch,
                other => panic!("{other:?}"),
            })
            .collect();
        (pitches, world.checksum())
    };
    let varied = r#"function step(dt)
        for i = 1, 40 do sound.play("hit.wav", { pitch = 2, vary = 0.1 }) end
        sound.play("hit.wav", { pitch = 4, vary = 1 })
        sound.play("hit.wav", { vary = 0 })
    end"#;
    let (pitches, moved) = heard(varied);
    let around = &pitches[..40];
    assert!(around.iter().all(|pitch| (1.8..=2.2).contains(pitch)), "{around:?}");
    let (low, high) =
        around.iter().fold((4.0f32, 0.0f32), |(low, high), pitch| (low.min(*pitch), high.max(*pitch)));
    assert!(low < 1.9 && high > 2.1, "40 draws spread over the range: {low} to {high}");
    assert!((0.25..=4.0).contains(&pitches[40]), "held to what a pitch may be: {}", pitches[40]);
    assert_eq!(pitches[41], 1.0);
    // The same game draws the same pitches; and the draw is the game's, so it moves
    // the random numbers after it, which a sound without `vary` does not.
    assert_eq!(heard(varied), (pitches, moved));
    let (_, still) = heard(r#"function step(dt) sound.play("hit.wav", { pitch = 2 }) end"#);
    let (_, unvaried) = heard("function step(dt) end");
    assert_eq!(still, unvaried);
    assert_ne!(moved, unvaried);
}

#[test]
fn sound_calls_are_written_down_in_order_and_leave_the_world_alone() {
    let mut world = probe();
    let mut host = ScriptHost::new();
    let source = r#"
        music.play("theme.wav", { volume = 0.5 })
        function step(dt)
            sound.play("hit.wav")
            sound.play("hit.wav", { volume = 0.25, pitch = 2 })
            sound.volume(0.75)
            sound.effects(0.5)
            sound.mono(true)
            sound.mono(false)
            music.stop()
            music.stop(1.5)
            music.pause()
            music.resume()
            music.volume(0.5)
            music.volume(0, 2.5)
        end
    "#;
    host.load("sounds", source).unwrap();
    let music = SoundRequest::Music { name: "theme.wav".into(), volume: 0.5 };
    assert_eq!(host.take_sounds(), [music], "asked at the top level, when the script loaded");

    let before = world.checksum();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.checksum(), before, "a request is not in the world");
    assert_eq!(
        host.take_sounds(),
        [
            SoundRequest::Play { name: "hit.wav".into(), volume: 1.0, pitch: 1.0, pan: 0.0, player: None },
            SoundRequest::Play { name: "hit.wav".into(), volume: 0.25, pitch: 2.0, pan: 0.0, player: None },
            SoundRequest::Volume(0.75),
            SoundRequest::EffectsVolume(0.5),
            SoundRequest::Mono(true),
            SoundRequest::Mono(false),
            SoundRequest::StopMusic { seconds: 0.0 },
            SoundRequest::StopMusic { seconds: 1.5 },
            SoundRequest::PauseMusic,
            SoundRequest::ResumeMusic,
            SoundRequest::MusicVolume { volume: 0.5, seconds: 0.0 },
            SoundRequest::MusicVolume { volume: 0.0, seconds: 2.5 },
        ]
    );
    assert_eq!(host.take_sounds(), [], "taken once");
}

#[test]
fn a_sound_call_with_a_value_out_of_range_or_a_misspelt_option_is_an_error() {
    let cases = [
        (
            "sound.play(\"a.wav\", { volume = 2 })",
            "`sound.play` was given a volume of 2, but a volume is a number from 0 to 1.",
        ),
        (
            "sound.play(\"a.wav\", { pitch = 0 })",
            "`sound.play` was given a pitch of 0, but a pitch is a number from 0.25 to 4.",
        ),
        (
            "sound.play(\"a.wav\", { volume = \"loud\" })",
            "`sound.play` needs its volume to be a number from 0 to 1.",
        ),
        (
            "sound.play(\"a.wav\", { vol = 1 })",
            "`sound.play` does not know the option `vol`. Its options are: volume, pitch, vary, at, x, near, far, player.",
        ),
        (
            "music.volume(1, 61)",
            "`music.volume` was given a time in seconds of 61, but a time in seconds is a number from 0 to 60.",
        ),
        (
            "music.volume()",
            "`music.volume` needs its volume to be a number from 0 to 1.",
        ),
        (
            "music.play(\"a.wav\", { pitch = 2 })",
            "`music.play` does not know the option `pitch`. Its options are: volume, crossfade.",
        ),
        (
            "sound.volume(-1)",
            "`sound.volume` was given a volume of -1, but a volume is a number from 0 to 1.",
        ),
        ("sound.volume()", "`sound.volume` needs its volume to be a number from 0 to 1."),
        (
            "sound.play(\"a.wav\", { vary = 2 })",
            "`sound.play` was given a vary of 2, but a vary is a number from 0 to 1.",
        ),
        (
            "sound.play(\"a.wav\", { at = 1, x = 2 })",
            "`sound.play` was given both `at` and `x`. Write one of them.",
        ),
        ("sound.play(\"a.wav\", { x = true })", "`sound.play` needs `x` to be a number."),
        ("sound.effects(2)", "`sound.effects` was given a volume of 2, but a volume is a number from 0 to 1."),
        ("sound.mono(1)", "`sound.mono` needs true or false: true sums everything heard to one channel"),
        ("sound.mono()", "`sound.mono` needs true or false"),
        ("for i = 1, 300 do sound.play(\"a.wav\") end", "more than 256 sounds and haptics were asked for in one step."),
    ];
    for (call, says) in cases {
        let mut world = probe();
        let mut host = ScriptHost::new();
        host.load("bad", &format!("function step(dt)\n  {call}\nend")).unwrap();
        let message = step(&mut host, &mut world).unwrap_err().to_string();
        assert!(message.starts_with("E0302 bad line 2: ") && message.contains(says), "{call}: {message}");
    }
}

#[test]
fn at_and_x_place_a_sound_left_to_right_against_the_camera_and_the_frame_s_width() {
    // What `sound.play` makes of its options in a frame 320 wide, in a world with or
    // without a camera at x = 1000 with a zoom of 2: a thing at x = 1040 and a title
    // on the screen at x = 80.
    let pans = |camera: bool, width: f32, options: &[&str]| -> Vec<f32> {
        let mut world = World::new();
        let place = Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0));
        let transform = world.declare(place).unwrap();
        let eye = world.declare(Schema::new("Camera").field("zoom", Value::F32(1.0))).unwrap();
        let screen = world.declare(Schema::new("Screen")).unwrap();
        let named = world.declare(Schema::new("Thing")).unwrap();
        let put = |world: &mut World, x: f32, with: &[frost_core::ComponentId]| {
            let entity = world.spawn();
            for component in [transform].iter().chain(with) {
                world.insert(entity, *component).unwrap();
            }
            world.set(entity, transform, "x", Value::F32(x)).unwrap();
            entity
        };
        if camera {
            let entity = put(&mut world, 1000.0, &[eye]);
            world.set(entity, eye, "zoom", Value::F32(2.0)).unwrap();
        }
        put(&mut world, 1040.0, &[named]);
        put(&mut world, 80.0, &[named, screen]);
        let bare = world.spawn();
        world.insert(bare, named).unwrap();
        let mut host = ScriptHost::new();
        host.set_frame(width, 0.0);
        let plays: Vec<String> =
            options.iter().map(|options| format!("sound.play(\"hit.wav\", {options})")).collect();
        let source = format!(
            "function step(dt)\n local things = {{}}\n for _, e in each(\"Thing\") do things[#things + 1] = e end\n local thing, title, bare = things[1], things[2], things[3]\n {}\nend",
            plays.join("\n")
        );
        host.load("sounds", &source).unwrap();
        step(&mut host, &mut world).unwrap();
        host.take_sounds()
            .iter()
            .map(|request| match request {
                SoundRequest::Play { pan, .. } => *pan,
                other => panic!("{other:?}"),
            })
            .collect()
    };
    let options = ["{}", "{ x = 1040 }", "{ at = thing }", "{ at = title }", "{ x = 900 }", "{ x = 5000 }"];
    // The camera sees 160 world units, 80 to a side of x = 1000. A thing on the screen
    // is placed in the frame, whatever the camera does.
    assert_eq!(pans(true, 320.0, &options), [0.0, 0.5, 0.5, -0.5, -1.0, 1.0]);
    // With no camera the world is the frame: its middle is x = 160.
    assert_eq!(pans(false, 320.0, &["{ x = 80 }", "{ at = title }", "{ x = 240 }"]), [-0.5, -0.5, 0.5]);
    // A host that was not told the frame's width has every sound in the middle.
    assert_eq!(pans(true, 0.0, &["{ x = 1040 }"]), [0.0]);

    let refused = |options: &str| {
        let caught = std::panic::catch_unwind(|| pans(true, 320.0, &[options]));
        caught.expect_err("it is refused")
    };
    for options in ["{ at = thing, x = 3 }", "{ at = bare }", "{ x = \"left\" }", "{ at = 12345 }"] {
        refused(options);
    }
}
