//! A game's own C# unit tests (docs/guide/guides/csharp-testing.md): `frost add tests`
//! writes an xUnit project into `tests/`, `frost test` runs it with `dotnet test` beside the
//! game's recorded run and says both on the game's line, and a test's Fusion parity mode
//! finds a class that Fusion plays otherwise than .NET, at the step it first differs.
use super::*;

/// One mote, moved by a marked class. `plant` adds a line only .NET's build compiles
/// (`FROST_JIT` is defined for it and not for Fusion), so from step 31 the two differ.
fn drift(plant: bool) -> String {
    let planted = match plant {
        true => "#if FROST_JIT\n            if (transform.X[row] > 60) transform.X[row] += 0.5f;\n#endif\n",
        false => "",
    };
    format!(
        "using Coldwave;\n[FusionCompile] public static class Drift\n{{\n    public static void Step(float dt, MoteColumns mote, TransformColumns transform)\n    {{\n        for (int i = 0; i < mote.Rows; i++)\n        {{\n            int row = transform.Row(mote.Slot(i));\n            transform.X[row] += mote.Speed[i];\n{planted}        }}\n    }}\n}}\n"
    )
}

const TESTS: &str = "public class DriftTests
{
    [Fact]
    public void The_mote_is_at_ten_after_five_steps()
    {
        using var game = Game.Load(\"game.toml\");
        game.Step(5);
        Assert.Equal(10, game.Get(game.Find(\"mote\"), \"Transform\", \"x\"));
        Assert.True(game.Find(\"nobody\").IsNone);
    }

    [Fact]
    public void Held_input_and_a_spawned_thing_are_the_game_s()
    {
        using var game = Game.Load(\"game.toml\");
        Thing other = game.Spawn(\"other\", \"Transform\", \"Mote\");
        game.Step(3);
        Assert.Equal(3, game.Get(other, \"Transform\", \"x\"));
        Assert.Equal(2, game.With(\"Mote\").Length);
    }

    [Fact]
    public void Fusion_drifts_as_dotnet_does()
    {
        using var game = Game.Load(\"game.toml\", fusion: true);
        game.Step(60);
    }
}
";

const FAILING: &str = "public class Wrong
{
    [Fact]
    public void The_mote_is_at_eleven()
    {
        using var game = Game.Load(\"game.toml\");
        game.Step(5);
        Assert.Equal(11, game.Get(game.Find(\"mote\"), \"Transform\", \"x\"));
    }
}
";

/// Where the .NET SDK on the path is installed, as `DOTNET_ROOT` names it: the folder above
/// the runtimes `dotnet --list-runtimes` lists.
fn sdk_root() -> std::path::PathBuf {
    let listed = Command::new("dotnet").arg("--list-runtimes").output().expect("the .NET SDK is on the path");
    let text = String::from_utf8_lossy(&listed.stdout).into_owned();
    let line = text.lines().rfind(|line| line.starts_with("Microsoft.NETCore.App ")).unwrap();
    let folder = Path::new(line.split_once('[').unwrap().1.trim_end_matches(']'));
    folder.parent().and_then(Path::parent).unwrap().to_owned()
}

#[test]
fn a_game_s_unit_tests_run_beside_its_recorded_run_and_hold_fusion_to_dotnet() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_unit_tests");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    fs::write(&game, "scene = \"s.toml\"\nscripts = [\"drift.cs\"]\n[components]\nMote = { speed = 1.0 }\n")
        .unwrap();
    fs::write(folder.join("s.toml"), "[mote]\nTransform = { x = 0, y = 0 }\nMote = { speed = 2.0 }\n")
        .unwrap();
    fs::write(folder.join("drift.cs"), drift(false)).unwrap();

    // `frost add tests` writes the project; a second time it leaves the game's own files and
    // writes the client, which is the engine's, again.
    let added = frost(&["add", "tests", game.to_str().unwrap()]);
    assert!(added.status.success(), "{}", text(&added.stderr));
    for file in ["Tests.csproj", "GameTests.cs", "Coldwave.Testing.cs", ".gitignore"] {
        assert!(folder.join("tests").join(file).is_file(), "{file}: {}", text(&added.stdout));
    }
    fs::write(folder.join("tests/GameTests.cs"), TESTS).unwrap();
    fs::write(folder.join("tests/Coldwave.Testing.cs"), "an old client").unwrap();
    assert!(frost(&["add", "tests", game.to_str().unwrap()]).status.success());
    assert_eq!(fs::read_to_string(folder.join("tests/GameTests.cs")).unwrap(), TESTS);
    assert!(fs::read_to_string(folder.join("tests/Coldwave.Testing.cs"))
        .unwrap()
        .contains("namespace Coldwave.Testing"));

    // Passing: the game's line says its tests, and `--json` counts them. Run with the SDK
    // given by `DOTNET_ROOT` alone and no `dotnet` on the path, as a person whose SDK is not
    // on it (and the release's proof) runs them: `dotnet test` is the SDK's `frost` compiles with.
    // wasm2c, which the Fusion parity test wants, stays found where it was.
    let path: Vec<_> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
    let named = std::env::var_os("FROST_WASM2C").is_some();
    if let Some(wasm2c) =
        path.iter().map(|folder| folder.join("wasm2c")).find(|file| !named && file.is_file())
    {
        command.env("FROST_WASM2C", wasm2c);
    }
    let without = path.iter().filter(|folder| !folder.join("dotnet").exists());
    let output = command
        .args(["test", game.to_str().unwrap()])
        .env("FROST_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache"))
        .env("PATH", std::env::join_paths(without).unwrap())
        .env("DOTNET_ROOT", sdk_root())
        .output()
        .expect("the frost binary runs");
    let said = text(&output.stdout);
    if said.contains("wasm2c") {
        return eprintln!("skipping C# unit tests' Fusion parity: {said}");
    }
    assert!(output.status.success(), "{said}{}", text(&output.stderr));
    assert!(
        said.contains(
            "game.toml: no recorded run: nothing to replay (no `replay` in the project); 3 C# tests passed\n"
        ),
        "{said}"
    );
    let output = frost(&["test", "--json", game.to_str().unwrap()]);
    let line: serde_json::Value = serde_json::from_str(text(&output.stdout).trim()).unwrap();
    assert_eq!(
        line["runs"][0]["csharp_tests"],
        serde_json::json!({"passed": 3, "failed": 0, "failures": []})
    );

    // A test that fails, and a class Fusion plays otherwise than .NET: the game fails, and
    // each failure is said under its line, the second at the step and value it first differs.
    fs::write(folder.join("tests/Wrong.cs"), FAILING).unwrap();
    fs::write(folder.join("drift.cs"), drift(true)).unwrap();
    let output = frost(&["test", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(!output.status.success(), "{said}");
    assert!(
        said.contains(
            "game.toml: FAILED: nothing to replay (no `replay` in the project); 2 C# tests of 4 failed\n"
        ),
        "{said}"
    );
    assert!(said.contains("  C# test: Wrong.The_mote_is_at_eleven: Assert.Equal() Failure: Values differ Expected: 11 Actual:   10\n"), "{said}");
    assert!(
        said.contains("  C# test: DriftTests.Fusion_drifts_as_dotnet_does: Coldwave.Testing.FusionDiffers : after step 31 the game through Fusion is not the game under .NET: Transform.x of mote (e0.0) is 62.0 through Fusion and 62.5 under .NET\n"),
        "{said}"
    );

    // A test that reads the machine's clock is refused as a script would be (CW105), with
    // what to write instead: it would pass on one run and fail on the next.
    fs::remove_file(folder.join("tests/Wrong.cs")).unwrap();
    let clocked = "public class Clocked\n{\n    [Fact]\n    public void Waits() => Assert.True(DateTime.Now.Year > 2000);\n}\n";
    fs::write(folder.join("tests/Clocked.cs"), clocked).unwrap();
    let output = frost(&["test", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(!output.status.success(), "{said}");
    assert!(said.contains("; the C# tests in "), "{said}");
    assert!(
        said.contains("Clocked.cs(4,40): error CW105: `DateTime.Now` reads the machine's clock"),
        "{said}"
    );
    let _ = fs::remove_dir_all(&folder);
}

/// The engine's games with unit tests carry the client `frost add tests` writes, byte for
/// byte: it is the engine's file, written again when the engine changes it.
#[test]
fn the_engine_s_games_carry_the_testing_client_as_frost_writes_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let client =
        fs::read_to_string(root.join("crates/frost_script/dotnet/testing/Coldwave.Testing.cs")).unwrap();
    for game in ["fixtures/csharp/vigil", "fixtures/csharp/embers", "docs/examples/swirl-cs"] {
        let copy = fs::read_to_string(root.join(game).join("tests/Coldwave.Testing.cs")).unwrap();
        assert!(
            copy == client,
            "{game}/tests/Coldwave.Testing.cs is not the engine's: run `frost add tests` there"
        );
    }
}
