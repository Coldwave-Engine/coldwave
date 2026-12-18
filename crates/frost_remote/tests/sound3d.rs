//! Sound in a 3D game: `sound.play(name, { at = thing })` is heard from where the thing is
//! against the camera that sees: panned by the camera's own right, so a thing behind and
//! to the left is heard on the left whichever way the camera faces, and quieter with
//! distance: whole within `near`, nothing past `far`, evenly between (2 and 30 metres
//! unless `[sound]` or the play says). A 2D game is heard as it always was.

use std::path::Path;

use frost_core::SoundRequest;
use frost_remote::Session;

/// A WAV file: mono, 8 bits, 8000 samples a second, of this many samples.
fn wav_file(samples: u32) -> Vec<u8> {
    let mut file = b"RIFF".to_vec();
    file.extend((36 + samples).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(8000u32.to_le_bytes());
    file.extend(8000u32.to_le_bytes());
    file.extend(b"\x01\0\x08\0data");
    file.extend(samples.to_le_bytes());
    file.extend(vec![128; samples as usize]);
    file
}

/// A camera at the origin turned to look along +x (its right is then +z, y being up), and things at
/// places round it; the script plays `a.wav` at each named thing, once.
fn played(project_more: &str, script: &str) -> Vec<(f32, f32)> {
    let project = format!(
        "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"play.luau\"]\nsounds = [\"a.wav\"]\n{project_more}"
    );
    let scene = r#"
[eye]
Transform = { turn = { y = -90 } }
Camera = {}

[ahead]
Transform = { x = 5 }

[right]
Transform = { z = 5 }

[behind_left]
Transform = { x = -4, z = -4 }

[near]
Transform = { x = 1 }

[mid]
Transform = { x = 10 }

[twice]
Transform = { x = 20 }

[gone]
Transform = { x = 40 }
"#;
    let files = vec![
        ("game.toml".to_owned(), project.into_bytes()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
        ("play.luau".to_owned(), script.as_bytes().to_vec()),
        ("a.wav".to_owned(), wav_file(80)),
    ];
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    session.step().unwrap();
    session
        .sound_requests()
        .iter()
        .filter_map(|(_, request)| match request {
            SoundRequest::Play { volume, pan, .. } => Some((*volume, *pan)),
            _ => None,
        })
        .collect()
}

fn at_each(names: &[&str], more: &str) -> String {
    let plays: String = names
        .iter()
        .map(|name| format!("sound.play(\"a.wav\", {{ at = find(\"{name}\"){more} }})\n"))
        .collect();
    format!("function step(dt)\nif state.done then return end\nstate.done = true\n{plays}end\n")
}

#[test]
fn a_sound_is_panned_by_the_camera_s_right_and_not_by_the_world_s_x() {
    let heard = played("", &at_each(&["ahead", "right", "behind_left"], ""));
    let [(_, ahead), (_, right), (_, behind_left)] = heard[..] else { panic!("{heard:?}") };
    assert!(ahead.abs() < 1e-5, "straight ahead is the middle: {ahead}");
    assert!((right - 1.0).abs() < 1e-5, "the camera's right, which is the world's +z: {right}");
    // Behind and to the left of a camera looking along +x is -x and -z: its left.
    assert!(behind_left < -0.5, "behind and to the left is heard on the left: {behind_left}");
}

#[test]
fn a_sound_is_whole_within_near_quieter_twice_as_far_and_nothing_past_far() {
    let heard = played("", &at_each(&["near", "mid", "twice", "gone"], ", volume = 0.8"));
    let volumes: Vec<f32> = heard.iter().map(|(volume, _)| *volume).collect();
    assert_eq!(volumes[0], 0.8, "within 2 metres: as asked");
    assert!(volumes[1] > volumes[2] && volumes[2] > 0.0, "twice as far is quieter: {volumes:?}");
    assert!((volumes[1] - 0.8 * 20.0 / 28.0).abs() < 1e-5, "evenly from 2 to 30: {volumes:?}");
    assert_eq!(volumes[3], 0.0, "past 30 metres: nothing");

    // The game's own numbers, and a play's own over them.
    let game = played("\n[sound]\nnear = 10\nfar = 20\n", &at_each(&["mid", "twice"], ""));
    assert_eq!((game[0].0, game[1].0), (1.0, 0.0));
    let own = played("\n[sound]\nnear = 10\nfar = 20\n", &at_each(&["twice"], ", near = 1, far = 39"));
    assert!((own[0].0 - 0.5).abs() < 1e-5, "{own:?}");
}

#[test]
fn a_sound_with_no_place_and_a_2d_game_s_sounds_are_as_they_were() {
    let heard = played("", "function step(dt) sound.play(\"a.wav\", { volume = 0.5 }) end");
    assert_eq!(heard, [(0.5, 0.0)]);
    // A 2D game: by world x against the camera's x, on the frame's width, at full volume.
    let project = "scene = \"s.toml\"\nscripts = [\"play.luau\"]\nsounds = [\"a.wav\"]\n";
    let scene =
        "[eye]\nTransform = { x = 480, y = 270 }\nCamera = {}\n\n[far]\nTransform = { x = 3000, y = 270 }\n";
    let script = "function step(dt) sound.play(\"a.wav\", { at = find(\"far\") }) end";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
        ("play.luau".to_owned(), script.as_bytes().to_vec()),
        ("a.wav".to_owned(), wav_file(80)),
    ];
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    session.step().unwrap();
    let requests = session.sound_requests();
    assert!(
        matches!(requests[0].1, SoundRequest::Play { volume, pan, .. } if volume == 1.0 && pan == 1.0),
        "{requests:?}"
    );
}
