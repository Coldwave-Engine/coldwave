//! An engine call's error caught on a phone: a player built with the `ship` profile ended the program when a
//! script's `pcall` caught an error an engine call raised ("panic in a function that cannot
//! unwind"), on the iPhone simulator and the Android emulator alike. `tests/shipped.rs`
//! holds the desktop player; this game is played by the iOS and the Android test, in the
//! simulator or the emulator they already have up.

use super::*;

/// What the game prints once every `pcall` caught what it was given.
pub(super) const CAUGHT: &str = "caught all five";

/// The five kinds of error the game catches, the same as `tests/shipped.rs` catches.
const SCRIPT: &str = r#"
local function caught(what, f)
    local ok, message = pcall(f)
    assert(not ok and message ~= nil, what .. " was not caught")
end
function on_scene(name)
    caught("error()", function() error("mine") end)
    caught("assert", function() assert(false, "mine") end)
    caught("a tuning name there is none of", function() return tuning.missing end)
    caught("a wrong argument", function() math.sin({}) end)
    caught("a coroutine", function() coroutine.wrap(function() return tuning.missing end)() end)
    print("caught all five")
end
function step(dt) end
"#;

/// The game, written into the test's scratch folder and exported for `target`.
pub(super) fn exported(target: &str) -> Exported {
    let folder = scratch(&format!("{target}_caught"));
    // Not `game`: the app holds the player, named after this folder, beside its `game/`.
    let game = folder.join("caught");
    fs::create_dir_all(&game).unwrap();
    fs::write(game.join("game.toml"), "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n").unwrap();
    fs::write(game.join("s.toml"), "").unwrap();
    fs::write(game.join("go.luau"), SCRIPT).unwrap();
    let id = export(target, &game.join("game.toml"), &folder.join("out"), &[]);
    let end = if target == "ios" { "app" } else { "apk" };
    let app = fs::read_dir(folder.join("out")).unwrap().flatten().map(|entry| entry.path());
    let app = app.into_iter().find(|path| path.extension().is_some_and(|found| found == end)).unwrap();
    Exported { name: "caught", folder, app, id, held: None }
}
