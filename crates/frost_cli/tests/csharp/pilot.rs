//! A pilot is a Luau script for a game in C# too: it reads the world and the fields of the
//! `[State]` struct from outside, and holds the game's inputs.

use std::fs;
use std::path::Path;

use super::{frost, text};

const PROJECT: &str = r#"scene = "s.toml"
scripts = ["main.cs"]
[components]
Hero = { room = 0 }
[input]
actions = ["go", "open"]
[input.keys]
go = "Right"
open = "Space"
[playtest]
pilot = "pilot.luau"
win = { state = "Room", op = ">=", value = 3 }
progress = [{ field = "Hero.room" }]
stuck = 60
"#;

const GAME: &str = r#"using Coldwave;

[State]
public struct Game
{
    public int Room;
    public double X;
}

public static class Main
{
    public static void Step(float dt, ref Game game)
    {
        game.X += Input.Get("go", 0);
        if (game.X >= 5 && Input.Held("open", 0))
        {
            game.Room++;
            game.X = 0;
            World.Set(World.Find("hero"), "Hero", "room", game.Room);
        }
    }
}
"#;

const PILOT: &str = r#"function step()
    local room = get(find("hero"), "Hero", "room")
    local game = script.state("main.cs")
    assert(game.Room == room)
    input.hold(if game.X < 5 then "go" else "open")
end
"#;

#[test]
fn a_game_in_csharp_is_played_by_a_pilot_in_luau() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_pilot");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let files =
        [("game.toml", PROJECT), ("s.toml", "[hero]\nHero = {}\n"), ("main.cs", GAME), ("pilot.luau", PILOT)];
    for (name, held) in files {
        fs::write(folder.join(name), held).unwrap();
    }
    let game = folder.join("game.toml");
    let game = game.to_str().unwrap();
    let won = frost(&["playtest", game]);
    let said = text(&won.stdout);
    assert!(
        said.starts_with("won at step 18: state.Room is 3. pilot.luau played it.\n"),
        "{said}{}",
        text(&won.stderr)
    );
    let recordings = folder.join(".frost/playtest");
    let again = frost(&["test", game, "--recordings", recordings.to_str().unwrap()]);
    assert!(again.status.success(), "{}{}", text(&again.stdout), text(&again.stderr));
    // A door that never opens: the sixth step of five.
    fs::write(folder.join("main.cs"), GAME.replace("game.X >= 5", "game.X > 5")).unwrap();
    let stuck = frost(&["playtest", game]);
    let said = text(&stuck.stdout);
    assert_eq!(stuck.status.code(), Some(1), "{said}{}", text(&stuck.stderr));
    assert!(said.starts_with("stuck at step 60: nothing of progress changed for 60 steps. Hero.room stood at 0 since the start."), "{said}");
}
