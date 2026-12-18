//! Moved out of tests/csharp.rs unchanged when the rename's longer names pushed it past
//! 1000 lines.

use super::*;

/// C#'s `Sound.Play` places a sound in a 3D game as Luau's does: by the seeing camera's
/// right and by distance, with the game's `[sound]` and a play's own `near` and `far`.
/// The same plays in each language are the same requests, number for number.
#[test]
fn a_sound_in_a_3d_game_is_heard_from_the_same_place_in_csharp_as_in_luau() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_sound3d_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let mut wav = b"RIFF".to_vec();
    wav.extend(116u32.to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend(8000u32.to_le_bytes());
    wav.extend(8000u32.to_le_bytes());
    wav.extend(b"\x01\0\x08\0data");
    wav.extend(80u32.to_le_bytes());
    wav.extend([128u8; 80]);
    fs::write(folder.join("a.wav"), wav).unwrap();
    let scene = "[eye]\nTransform = { x = 1, turn = { y = -60 } }\nCamera = {}\n\n[one]\nTransform = { x = -3, y = 1, z = 4 }\n\n[two]\nTransform = { x = 9, z = -12 }\n";
    fs::write(folder.join("s.toml"), scene).unwrap();
    let luau = "function step(dt)\n    if state.done then return end\n    state.done = true\n    sound.play(\"a.wav\", { at = find(\"one\"), volume = 0.7 })\n    sound.play(\"a.wav\", { at = find(\"two\"), near = 1, far = 25 })\nend\n";
    fs::write(folder.join("play.luau"), luau).unwrap();
    let cs = "using Coldwave;\n\n[State]\npublic struct Played\n{\n    public bool Done;\n}\n\npublic static class Player\n{\n    public static void Step(float dt, ref Played played)\n    {\n        if (played.Done) return;\n        played.Done = true;\n        Sound.Play(\"a.wav\", at: World.Find(\"one\"), volume: 0.7);\n        Sound.Play(\"a.wav\", at: World.Find(\"two\"), near: 1, far: 25);\n    }\n}\n";
    fs::write(folder.join("play.cs"), cs).unwrap();
    let heard = |script: &str| {
        let project = format!(
            "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"{script}\"]\nsounds = [\"a.wav\"]\n\n[sound]\nnear = 3\nfar = 20\n"
        );
        let game = folder.join(format!("{script}.toml"));
        fs::write(&game, project).unwrap();
        let output = frost(&["run", "--headless", "--steps", "2", "--sounds", game.to_str().unwrap()]);
        let said = text(&output.stdout);
        assert!(output.status.success(), "{said}{}", text(&output.stderr));
        said.lines().filter(|line| line.contains("a.wav")).map(str::to_owned).collect::<Vec<_>>()
    };
    let (luau, csharp) = (heard("play.luau"), heard("play.cs"));
    assert_eq!(luau.len(), 2, "{luau:?}");
    assert_eq!(luau, csharp);
}
