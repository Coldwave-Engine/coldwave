//! Headless tests for a buzz in the player's hand: `haptic.play` and `haptic.on`, and in C#
//! `Haptic.Play` and `Haptic.On`.

use std::cell::Cell;
use std::rc::Rc;

use frost_core::{Haptic, InputFrame, InputMap, Schema, SoundRequest, Value, World};
use frost_script::{ScriptError, ScriptHost};

/// The six kinds, as the calls name them, in the error of one that is none.
const KINDS: &str = "The kinds are: light, medium, heavy, success, warning, error.";

/// A world with one entity.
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
fn the_six_kinds_are_written_down_in_order_beside_the_sounds_and_leave_the_world_alone() {
    let mut world = probe();
    let mut host = ScriptHost::new();
    let source = r#"function step(dt)
        for _, kind in { "light", "medium", "heavy", "success", "warning", "error" } do haptic.play(kind) end
        sound.play("hit.wav")
    end"#;
    host.load("buzz", source).unwrap();
    let before = world.checksum();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.checksum(), before, "a request is not in the world");
    let hit = SoundRequest::Play { name: "hit.wav".into(), volume: 1.0, pitch: 1.0, pan: 0.0, player: None };
    let asked: Vec<_> =
        Haptic::ALL.into_iter().map(|kind| SoundRequest::Haptic(kind, None)).chain([hit]).collect();
    assert_eq!(host.take_sounds(), asked);
    assert_eq!(host.take_sounds(), [], "taken once");
}

#[test]
fn a_kind_there_is_not_is_an_error_that_lists_the_six_even_while_haptics_are_off() {
    let cases = [
        (
            "haptic.play(\"meduim\")",
            "`haptic.play` does not know the kind \"meduim\". Did you mean \"medium\"? ",
        ),
        ("haptic.play(\"explosion\")", "`haptic.play` does not know the kind \"explosion\". "),
        ("haptic.play(0.5)", "`haptic.play` does not know the kind \"0.5\". "),
        ("haptic.play()", "`haptic.play` does not know the kind \"nil\". "),
        (
            "haptic.on(false) haptic.play(\"explosion\")",
            "`haptic.play` does not know the kind \"explosion\". ",
        ),
    ];
    for (call, says) in cases {
        let mut world = probe();
        let mut host = ScriptHost::new();
        host.load("bad", &format!("function step(dt)\n  {call}\nend")).unwrap();
        let message = step(&mut host, &mut world).unwrap_err().to_string();
        assert!(message.starts_with(&format!("E0302 bad line 2: {says}{KINDS}")), "{call}: {message}");
    }
    let mut world = probe();
    let mut host = ScriptHost::new();
    host.load("bad", "function step(dt)\n  haptic.on(1)\nend").unwrap();
    let message = step(&mut host, &mut world).unwrap_err().to_string();
    assert!(
        message.starts_with("E0302 bad line 2: `haptic.on` needs true or false, or nothing"),
        "{message}"
    );
}

#[test]
fn turned_off_a_game_asks_for_no_haptic_until_they_are_on_again() {
    let mut world = probe();
    let mut host = ScriptHost::new();
    let source = r#"function step(dt)
        assert(haptic.on() == true, "on as a game starts")
        haptic.play("light")
        assert(haptic.on(false) == false and haptic.on() == false)
        haptic.play("heavy")
        assert(haptic.on(true) == true)
        haptic.play("error")
    end"#;
    host.load("switch", source).unwrap();
    step(&mut host, &mut world).unwrap();
    let asked = [Haptic::Light, Haptic::Error].map(|kind| SoundRequest::Haptic(kind, None));
    assert_eq!(host.take_sounds(), asked);
}

#[test]
fn hosts_given_one_switch_turn_each_other_s_haptics_off() {
    let off = Rc::new(Cell::new(false));
    let (mut one, mut other) = (ScriptHost::new(), ScriptHost::new());
    one.set_haptics(off.clone());
    other.set_haptics(off.clone());
    one.load("menu", "function step(dt) haptic.on(false) end").unwrap();
    other.load("play", "function step(dt) haptic.play(\"light\") end").unwrap();
    let mut world = probe();
    step(&mut other, &mut world).unwrap();
    assert_eq!(other.take_sounds().len(), 1);
    step(&mut one, &mut world).unwrap();
    step(&mut other, &mut world).unwrap();
    assert_eq!((other.take_sounds().len(), off.get()), (0, true));
}

/// Built and run only with the `dotnet` feature, on a machine that has the .NET SDK.
#[cfg(feature = "dotnet")]
#[test]
fn csharp_asks_for_the_same_and_turns_the_switch_a_luau_script_reads() {
    let source = r#"
using Coldwave;

public static class Buzz
{
    public static void Step(float dt)
    {
        if (!Haptic.On()) throw new System.Exception("off");
        foreach (string kind in new[] { "light", "medium", "heavy", "success", "warning", "error" }) Haptic.Play(kind);
        if (Haptic.On(false)) throw new System.Exception("on");
        Haptic.Play("light");
    }
}
"#;
    let off = Rc::new(Cell::new(false));
    let mut world = probe();
    let mut host = frost_script::CsharpHost::new();
    host.set_haptics(off.clone());
    host.load("buzz.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    let before = world.checksum();
    host.step(&mut world, 0.5).unwrap();
    assert_eq!(world.checksum(), before, "a request is not in the world");
    assert_eq!(host.take_sounds(), Haptic::ALL.map(|kind| SoundRequest::Haptic(kind, None)));
    let mut luau = ScriptHost::new();
    luau.set_haptics(off);
    luau.load("reads", "function step(dt) assert(haptic.on() == false) end").unwrap();
    step(&mut luau, &mut world).unwrap();

    let source = "using Coldwave;\npublic static class Wrong\n{\n    public static void Step(float dt) => Haptic.Play(\"buzz\");\n}\n";
    let mut host = frost_script::CsharpHost::new();
    host.load("wrong.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    let message = host.step(&mut world, 0.5).unwrap_err().to_string();
    assert!(
        message.starts_with(&format!(
            "E0302 wrong.cs line 4: `Haptic.Play` does not know the kind \"buzz\". {KINDS}"
        )),
        "{message}"
    );
}

#[cfg(feature = "dotnet")]
#[test]
fn a_csharp_script_names_the_one_player_a_sound_a_loop_or_a_buzz_is_for() {
    let source = r#"
using Coldwave;

public static class Hit
{
    public static void Step(float dt)
    {
        Sound.Play("hit.wav", player: 0);
        Sound.Play("hit.wav");
        Sound.Loop("hit.wav", player: 1);
        Sound.Loop("hit.wav", cutoff: 380);
        Haptic.Play("medium", player: 0);
        Haptic.Play("medium");
        Sound.Play("hit.wav", player: 2);
    }
}
"#;
    let mut world = probe();
    let mut host = frost_script::CsharpHost::new();
    host.load("hit.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    let map = InputMap::new();
    let said = host.play(&mut world, &InputFrame::new(2, &map), &map, 0.5).unwrap_err().to_string();
    assert!(said.contains("hit.cs line 14") && said.contains("there is no player 2"), "{said}");
    let whose: Vec<_> = host.take_sounds().iter().map(SoundRequest::player).collect();
    let [one, other] = [0, 1].map(|player| Some(frost_core::PlayerId(player)));
    assert_eq!(whose, [one, None, other, None, one, None]);
}
