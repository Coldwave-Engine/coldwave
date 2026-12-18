//! The kit for C# brought from another engine, as a game gets it: `frost add kit`
//! writes it into the game's folder as libraries of its own, for a 2D game and a 3D one;
//! a thing seen through it reads and writes the engine's own fields; a coroutine is
//! refused with what to write; and the engine's fixture carries the very files.
use super::*;

/// A game in a folder of its own with one script, `go.cs`, and the kit added to it.
fn game(name: &str, project: &str, scene: &str, go: &str) -> std::path::PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    fs::write(&game, format!("{project}scene = \"s.toml\" # the one room\nscripts = [\"go.cs\"]\n")).unwrap();
    fs::write(folder.join("s.toml"), scene).unwrap();
    fs::write(folder.join("go.cs"), go).unwrap();
    let added = frost(&["add", "kit", game.to_str().unwrap()]);
    assert!(added.status.success(), "{}", text(&added.stderr));
    game
}

/// What the game's one script keeps after `steps` steps, by field.
fn kept(game: &Path, steps: u32) -> serde_json::Value {
    let output =
        frost(&["run", "--headless", "--steps", &steps.to_string(), "--state", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(output.status.success(), "{said}{}", text(&output.stderr));
    let state = said.lines().find_map(|line| line.strip_prefix("state: ")).expect(&said);
    serde_json::from_str::<serde_json::Value>(state).unwrap()["go.cs"].clone()
}

const SPACE: &str = "using Coldwave;
using Coldwave.Kit;

[State]
public struct Game
{
    public int Steps;
    public Vector3 Before, World, Local, Front, Scale, Moon, Back;
    public bool Shown, Refused, Late, Seen;
    public float Under;
}

public static class Go
{
    public static void Step(float dt, ref Game game)
    {
        ThingView ship = World.Find(\"ship\"), moon = World.Find(\"moon\"), speck = World.Find(\"speck\");
        game.Steps++;
        if (game.Steps == 1)
        {
            game.Before = ship.position;
            ship.SetPositionAndRotation(new Vector3(1f, 2f, 3f), Quaternion.Euler(0f, 90f, 0f));
            ship.localScale = new Vector3(1f, 1f, 1f);
            // A write lands when the step returns: the field read now is still the old one,
            // and the place in the world, which is asked of the engine, is the new one.
            game.Late = ship.localPosition.Equals(game.Before);
            game.Seen = ship.position.Equals(new Vector3(1f, 2f, 3f));
            moon.SetActive(false);
            moon.position = new Vector3(1f, 2f, 5f);
            try { speck.position = Vector3.zero; }
            catch (System.InvalidOperationException) { game.Refused = true; }
            speck.SetParent(\"\");
            return;
        }
        (game.World, game.Local, game.Front, game.Scale) = (ship.position, ship.localPosition, ship.forward, ship.localScale);
        // Under the turned ship: two metres along the world's z is two back along the ship's own x.
        (game.Moon, game.Back) = (moon.localPosition, moon.position);
        game.Shown = moon.activeSelf || !ship.activeSelf || !moon.parent.thing.Is(ship.thing) || !speck.parent.thing.IsNone;
        game.Under = ship.TransformPoint(Vector3.forward).x + ship.InverseTransformPoint(new Vector3(2f, 2f, 3f)).z;
    }
}
";

const SPACE_SCENE: &str = "[ship]\nTransform = { x = 5, y = 0, z = 0 }\nOpacity = {}\n\n[moon]\nParent = { of = \"ship\" }\nTransform = { x = 1 }\nOpacity = {}\n\n[big]\nTransform = { sx = 2 }\n\n[speck]\nParent = { of = \"big\" }\nTransform = {}\n";

#[test]
fn frost_add_kit_gives_a_3d_game_the_kit_and_a_thing_seen_through_it_is_the_engines_own_fields() {
    let game = game("frost_test_kit_3d", "space = \"3d\"\n", SPACE_SCENE, SPACE);
    let project = fs::read_to_string(&game).unwrap();
    // Named once, every other line and comment as it was; and each file is the engine's.
    let listed = "libraries = [\"kit/Mathf.cs\", \"kit/Vectors.cs\", \"kit/Quaternion.cs\", \"kit/Color.cs\", \"kit/Play.cs\", \"kit/View3D.cs\"]\n";
    assert_eq!(
        project,
        format!("space = \"3d\"\nscene = \"s.toml\" # the one room\n{listed}scripts = [\"go.cs\"]\n")
    );
    // Asked again, nothing is written: a file there is the game's own, also when changed.
    let mine = "// mine now\n";
    fs::write(game.with_file_name("kit/Color.cs"), mine).unwrap();
    let again = frost(&["add", "kit", game.to_str().unwrap()]);
    assert!(text(&again.stdout).starts_with("the kit is in game.toml already"), "{}", text(&again.stdout));
    assert_eq!(fs::read_to_string(game.with_file_name("kit/Color.cs")).unwrap(), mine);
    assert_eq!(fs::read_to_string(&game).unwrap(), project);
    fs::remove_file(game.with_file_name("kit/Color.cs")).unwrap();
    let back = frost(&["add", "kit", game.to_str().unwrap()]);
    assert!(
        text(&back.stdout).starts_with("added the kit to game.toml: 1 C# libraries"),
        "{}",
        text(&back.stdout)
    );

    let kept = kept(&game, 2);
    let three = |name: &str| ["x", "y", "z"].map(|part| kept[name][part].as_f64().unwrap());
    let near =
        |got: [f64; 3], want: [f64; 3]| got.iter().zip(want).all(|(got, want)| (got - want).abs() < 1e-5);
    assert_eq!(three("Before"), [5.0, 0.0, 0.0], "{kept}");
    assert_eq!(
        (three("World"), three("Local"), three("Scale")),
        ([1.0, 2.0, 3.0], [1.0, 2.0, 3.0], [1.0; 3])
    );
    assert!(near(three("Front"), [1.0, 0.0, 0.0]), "{kept}");
    assert!(near(three("Moon"), [-2.0, 0.0, 0.0]) && near(three("Back"), [1.0, 2.0, 5.0]), "{kept}");
    assert!(kept["Refused"] == true && kept["Late"] == true && kept["Seen"] == true, "{kept}");
    assert!(kept["Shown"] == false, "{kept}");
    // One metre before the ship is one along the world's x; and (2, 2, 3) is one before it.
    assert!((kept["Under"].as_f64().unwrap() - 3.0).abs() < 1e-5, "{kept}");
}

const FLAT: &str = "using Coldwave;
using Coldwave.Kit;

[State]
public struct Game
{
    public Vector3 Place, Scale;
    public float Angle, Turned;
    public Clock Clock;
}

public static class Go
{
    public static void Step(float dt, ref Game game)
    {
        Clock Time = game.Clock.Tick(dt);
        ThingView hero = World.Find(\"hero\");
        (game.Place, game.Scale, game.Angle, game.Turned) = (hero.position, hero.localScale, hero.localAngle, hero.rotation.eulerAngles.z);
        hero.Translate(Vector3.right * 60f * Time.deltaTime);
        hero.Rotate(10f);
        hero.localScale = Vector3.one * Mathf.Min(2f, Time.frameCount);
    }
}
";

#[test]
fn frost_add_kit_gives_a_2d_game_the_view_of_a_2d_thing() {
    let scene = "[hero]\nTransform = { x = 3, y = 4 }\nRotation = {}\nScale = {}\n";
    let game = game("frost_test_kit_2d", "", scene, FLAT);
    assert!(game.with_file_name("kit/View2D.cs").is_file() && !game.with_file_name("kit/View3D.cs").exists());
    let kept = kept(&game, 3);
    // What the third step read: two steps of a metre each, twenty degrees, twice the size.
    assert_eq!(
        (kept["Place"]["x"].as_f64(), kept["Place"]["y"].as_f64(), kept["Place"]["z"].as_f64()),
        (Some(5.0), Some(4.0), Some(0.0)),
        "{kept}"
    );
    assert_eq!(
        (kept["Angle"].as_f64(), kept["Scale"]["x"].as_f64(), kept["Scale"]["z"].as_f64()),
        (Some(20.0), Some(2.0), Some(1.0)),
        "{kept}"
    );
    assert!(
        (kept["Turned"].as_f64().unwrap() - 20.0).abs() < 1e-3 && kept["Clock"]["frameCount"] == 3,
        "{kept}"
    );
}

#[test]
fn a_coroutine_that_waits_for_what_the_world_cannot_keep_is_refused_and_a_missing_name_of_the_kit_says_how_to_get_it(
) {
    let coroutine = "using System.Collections;
using System.Collections.Generic;
using Coldwave;

public static class Go
{
    static IEnumerable<int> Three() { yield return 1; yield return 2; yield return 3; }
    static IEnumerator Open()
    {
        int waited = 0;
        while (waited++ < 30) yield return 5;
        yield break;
    }
    public static void Step(float dt)
    {
        foreach (int one in Three()) World.Print($\"{one}\");
        float x = Mathf.Sin(dt);
    }
}
";
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_kit_refused");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("game.toml"), "scene = \"s.toml\"\nscripts = [\"go.cs\"]\n").unwrap();
    fs::write(folder.join("s.toml"), "").unwrap();
    fs::write(folder.join("go.cs"), coroutine).unwrap();
    let output = frost(&["check", folder.join("game.toml").to_str().unwrap()]);
    let said = text(&output.stdout);
    // The engine's own refusal first, at the `yield` the world cannot keep, with what to write.
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 3, "{said}");
    assert!(
        lines[0].contains(
            "go.cs:11: E0309: the script did not compile: CW108: `yield return 5` in the coroutine `Open`"
        ),
        "{said}"
    );
    assert!(lines[0].contains("`Wait.Steps(n)` or `Wait.Seconds(s)`"), "{said}");
    assert!(
        lines[1].contains("go.cs:17:")
            && lines[1].contains("did you mean `Maths`?")
            && lines[1].contains("`frost add kit` and `using Coldwave.Kit;`: Mathf.Sin(a) as written"),
        "{said}"
    );
}

#[test]
fn the_fixture_game_carries_the_kit_as_frost_add_kit_writes_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (kit, fixture) = (root.join("crates/frost_script/dotnet/kit"), root.join("fixtures/csharp/kit/kit"));
    let mut held = 0;
    for file in fs::read_dir(&fixture).unwrap().flatten() {
        let name = file.file_name();
        assert_eq!(
            fs::read_to_string(file.path()).unwrap(),
            fs::read_to_string(kit.join(&name)).unwrap(),
            "fixtures/csharp/kit/kit/{} is not the engine's: copy it from crates/frost_script/dotnet/kit",
            name.to_string_lossy()
        );
        held += 1;
    }
    assert_eq!(held, 6);
}
