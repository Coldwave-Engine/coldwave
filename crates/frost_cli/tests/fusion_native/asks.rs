//! Which games Fusion compiles whole, and every question of the engine's library a step may
//! ask, asked by a game on .NET and by the same game as Fusion's machine code.

use super::*;

/// Every C# project of the engine's (`fixtures/csharp`, `demos`): `frost check` says of each
/// script which way an export takes it and why. Those Fusion compiles whole are exactly
/// [`WHOLE`], each exported as machine code above to the checksum .NET records; every other
/// is .NET's, as before, with the first method Fusion did not compile named.
#[test]
fn every_game_in_csharp_is_fusion_s_when_whole_and_dotnet_s_otherwise() {
    let mut projects: Vec<PathBuf> = Vec::new();
    for folder in ["fixtures/csharp", "demos"] {
        for entry in fs::read_dir(root().join(folder)).unwrap() {
            let game = entry.unwrap().path();
            for project in fs::read_dir(&game).into_iter().flatten() {
                let project = project.unwrap().path();
                let text = fs::read_to_string(&project).unwrap_or_default();
                if project.extension().is_some_and(|kind| kind == "toml")
                    && text.lines().any(|line| line.starts_with("scripts = ") && line.contains(".cs\""))
                {
                    projects.push(project);
                }
            }
        }
    }
    projects.sort();
    let mut whole = Vec::new();
    for project in &projects {
        let checked = frost(&["check", project.to_str().unwrap()], &[]);
        let said = text(&checked.stdout);
        let lines: Vec<&str> = said
            .lines()
            .filter(|line| {
                [".cs: Fusion's: ", ".cs: .NET's: ", ".cs: whole: "].iter().any(|way| line.contains(way))
            })
            .collect();
        assert!(!lines.is_empty(), "{}: no script's way: {said}", project.display());
        let from = project.strip_prefix(root()).unwrap().to_string_lossy().replace('\\', "/");
        if lines.iter().all(|line| line.contains("Fusion compiles all of it") && !line.contains("other C#")) {
            whole.push(from);
        } else {
            assert!(
                lines.iter().any(|line| line.contains(": .NET's: Fusion does not compile all of it: ")
                    && line.contains(" methods compile; `")),
                "{from}: {said}"
            );
        }
    }
    let mut held: Vec<String> = WHOLE.iter().map(|(game, ..)| game.to_string()).collect();
    held.sort();
    whole.sort();
    assert_eq!(whole, held, "the games Fusion compiles whole, against those exported above");
}

/// Two games that ask what no recorded game of the engine's asks (rays, a mass, a joint, a
/// push at a place, the ground, a pause, tags, a text's size, the frame's numbers, paths),
/// in 2D and in 3D, and write through properties with code of their own: each exported as
/// machine code plays to the run .NET gives the same C#. A question that answered nothing
/// would prove nothing, so each game counts which answered, and all did.
#[test]
fn every_question_a_step_asks_is_answered_in_machine_code_as_under_dotnet() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !machine() {
        return;
    }
    let games = [
        (
            "flat",
            include_str!("asks/flat.toml"),
            include_str!("asks/flat-scene.toml"),
            include_str!("asks/flat.cs"),
            16,
        ),
        (
            "deep",
            include_str!("asks/deep.toml"),
            include_str!("asks/deep-scene.toml"),
            include_str!("asks/deep.cs"),
            7,
        ),
    ];
    for (name, project, scene, script, questions) in games {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("frost_test_fusion_asks_{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        for (file, text) in [("game.toml", project), ("scene.toml", scene), ("asks.cs", script)] {
            fs::write(folder.join(file), text).unwrap();
        }
        let game = folder.join("game.toml");
        let (dotnet, told) = run_of(&game, 240);
        assert!(!told.contains("Fusion's machine code"), "{told}");
        let state = frost(&["run", "--headless", "--steps", "240", "--state", game.to_str().unwrap()], &[]);
        let state = text(&state.stdout);
        let all = (1u32 << questions) - 1;
        assert!(
            state.contains(&format!("\"Answered\":{all}")),
            "{name}: a question answered nothing: {state}"
        );
        let (out, said) =
            exported(game.to_str().unwrap(), &format!("asks_{name}"), &[("FROST_FUSION_NATIVE", "1")]);
        assert!(said.contains("Fusion compiled asks.cs to machine code"), "{said}");
        let (native, told) = run_of(&out.join("game/game.toml"), 240);
        assert!(told.contains("asks.cs ran as Fusion's machine code"), "{told}");
        assert_eq!(native, dotnet, "{name}: Fusion's machine code against .NET, the same run");
    }
}
