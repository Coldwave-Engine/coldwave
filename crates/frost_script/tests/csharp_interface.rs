//! Both script hosts receive the same metrics and last-device binding labels.
#![cfg(feature = "dotnet")]
use frost_core::{InputFrame, InputKey, InputMap, PlayerId, TextMeasure, World};
use frost_script::{CsharpHost, ScriptHost};
use std::rc::Rc;

struct Metrics;
impl TextMeasure for Metrics {
    fn measure(&self, text: &str, style: &str) -> Option<(f32, f32)> {
        (style == "body").then_some((text.chars().count() as f32 * 7.0, 12.0))
    }
}

#[test]
fn measure_and_keys_are_the_same_in_both_languages() {
    let mut map = InputMap::new();
    map.declare("attack");
    let bindings = ["Space", "PadA"]
        .into_iter()
        .map(|key| InputKey {
            player: PlayerId(0),
            action: "attack".into(),
            key: key.into(),
            pad: key == "PadA",
        })
        .collect::<Vec<_>>();
    let mut cs = CsharpHost::new();
    cs.set_measure(Rc::new(Metrics));
    cs.set_bindings(bindings.clone());
    cs.load(
        "label.cs",
        r#"
using Coldwave;
[State] public struct Label { public double Width, Height, Count, Pad; }
public static class Game {
    public static void Step(float dt, ref Label s) {
        var size = Ui.Measure("hello", "body");
        s.Width = size.Width; s.Height = size.Height;
        var keys = Input.Keys("attack");
        s.Count = keys.Length; s.Pad = keys[0] == "PadA" ? 1 : 0;
    }
}"#,
    )
    .unwrap();
    let mut lua = ScriptHost::new();
    lua.set_measure(Rc::new(Metrics));
    lua.set_bindings(bindings);
    lua.load(
        "label.luau",
        r#"
function step(dt)
    state.Width, state.Height = ui.measure("hello", "body")
    local keys = input.keys("attack")
    state.Count = #keys
    state.Pad = if keys[1] == "PadA" then 1 else 0
end
"#,
    )
    .unwrap();
    let (mut one, mut two) = (World::new(), World::new());
    cs.settle(&mut one).unwrap();
    lua.keep(&mut two).unwrap();
    let mut frame = InputFrame::new(1, &map);
    for pad in [false, true, false] {
        frame.set_pad(PlayerId(0), pad);
        cs.play(&mut one, &frame, &map, 1.0 / 60.0).unwrap();
        lua.step(&mut two, &frame, &map, 1.0 / 60.0).unwrap();
        assert_eq!(one.state("label.cs"), two.state("label.luau"));
    }
}

#[test]
fn a_capture_asked_and_granted_is_the_same_in_both_languages() {
    let mut map = InputMap::new();
    map.declare("look");
    let mut cs = CsharpHost::new();
    cs.load(
        "look.cs",
        r#"
using Coldwave;
[State] public struct Look { public double Held, Person; }
public static class Game {
    public static void Step(float dt, ref Look s) {
        Input.Capture(0, Input.Get("look") > 0.5f);
        s.Held = Input.Captured(0) ? 1 : 0;
        s.Person = Input.Person(0) ? 1 : 0;
    }
}"#,
    )
    .unwrap();
    let mut lua = ScriptHost::new();
    lua.load(
        "look.luau",
        r#"
function step(dt)
    input.capture(0, input.get("look") > 0.5)
    state.Held = if input.captured(0) then 1 else 0
    state.Person = if input.person(0) then 1 else 0
end
"#,
    )
    .unwrap();
    let (mut one, mut two) = (World::new(), World::new());
    cs.settle(&mut one).unwrap();
    lua.keep(&mut two).unwrap();
    let look = map.action("look").unwrap();
    let mut frame = InputFrame::new(1, &map);
    for (pressed, granted) in [(true, false), (true, true), (false, true), (false, false)] {
        frame.set(PlayerId(0), look, if pressed { 1.0 } else { 0.0 });
        frame.set_captured(PlayerId(0), granted);
        frame.set_person(PlayerId(0), pressed != granted);
        cs.play(&mut one, &frame, &map, 1.0 / 60.0).unwrap();
        lua.step(&mut two, &frame, &map, 1.0 / 60.0).unwrap();
        assert_eq!(one.state("look.cs"), two.state("look.luau"));
        assert_eq!((one.captures(PlayerId(0)), two.captures(PlayerId(0))), (pressed, pressed));
        assert_eq!(
            one.checksum_of(|part| part == frost_core::Part::Captures),
            two.checksum_of(|part| part == frost_core::Part::Captures)
        );
    }
}

/// `frame.fps` and `frame.scale` from Luau and C#: each reads what the host was told,
/// asks for another, reads that, and refuses what is no cap and no scale. Neither host
/// writes any of it into the world.
#[test]
fn the_cap_and_the_scale_are_read_and_asked_the_same_in_both_languages() {
    let map = InputMap::new();
    let mut cs = CsharpHost::new();
    cs.load(
        "shown.cs",
        r#"
using Coldwave;
[State] public struct Shown { public double Was, Now, Size, Sized; public bool None, Low; }
public static class Game {
    public static void Step(float dt, ref Shown s) {
        s.Was = Frame.Fps(); s.Now = Frame.Fps(30);
        s.Size = Frame.Scale(); s.Sized = Frame.Scale(0.75f);
        s.None = Frame.Tier() == null; s.Low = Frame.Tier("low") == "low" && Frame.Tier() == "low";
        Frame.Fps(30); Frame.Scale(0.75f);
    }
}"#,
    )
    .unwrap();
    let mut lua = ScriptHost::new();
    lua.load(
        "shown.luau",
        r#"
function step(dt)
    state.Was, state.Now = frame.fps(), frame.fps(30)
    state.Size, state.Sized = frame.scale(), frame.scale(0.75)
    state.None, state.Low = frame.tier() == nil, frame.tier("low") == "low" and frame.tier() == "low"
    frame.fps(30) frame.scale(0.75)
end
"#,
    )
    .unwrap();
    let told = frost_core::Display { fps: 60, scale: 1.0, tier: 0 };
    cs.set_display(told);
    lua.set_display(told);
    let tiers = vec![("low".to_owned(), frost_core::Display { fps: 20, scale: 0.5, tier: 1 })];
    cs.set_tiers(tiers.clone());
    lua.set_tiers(tiers);
    let (mut one, mut two) = (World::new(), World::new());
    cs.settle(&mut one).unwrap();
    lua.keep(&mut two).unwrap();
    let frame = InputFrame::new(1, &map);
    for step in 0..2 {
        cs.play(&mut one, &frame, &map, 1.0 / 60.0).unwrap();
        lua.step(&mut two, &frame, &map, 1.0 / 60.0).unwrap();
        assert_eq!(one.state("shown.cs"), two.state("shown.luau"), "step {step}");
        let asked = frost_core::Display { fps: 30, scale: 0.75, tier: 1 };
        assert_eq!((cs.displayed(), lua.displayed()), (asked, asked), "what each host hands on");
    }
    let number = |world: &World, key: &str| match world.state("shown.luau") {
        Some(frost_core::Data::Table(pairs)) => pairs
            .iter()
            .find(|(name, _)| *name == frost_core::DataKey::Text(key.into()))
            .map(|(_, value)| value.clone()),
        _ => None,
    };
    assert_eq!(
        number(&two, "Was"),
        Some(frost_core::Data::Number(30.0)),
        "the second step reads the first's"
    );
    assert_eq!(number(&two, "Sized"), Some(frost_core::Data::Number(0.75)));

    for (source, said) in [
        ("Frame.Fps(241);", "Frame.Fps needs a whole number of pictures a second from 1 to 240"),
        ("Frame.Scale(0.4f);", "Frame.Scale needs a scale from 0.5"),
        (
            "Frame.Tier(\"low\");",
            "Frame.Tier needs a tier of the project file's `[tiers]` (); this is \"low\"",
        ),
    ] {
        let mut wrong = CsharpHost::new();
        let text = format!("using Coldwave;\npublic static class Wrong\n{{\n    public static void Step(float dt) {{ {source} }}\n}}\n");
        wrong.load("wrong.cs", &text).unwrap();
        let mut world = World::new();
        wrong.settle(&mut world).unwrap();
        let failed = wrong.play(&mut world, &frame, &map, 1.0 / 60.0).unwrap_err().to_string();
        assert!(failed.contains(said), "{failed}");
        assert_eq!(wrong.displayed(), frost_core::Display::default(), "a refusal asks nothing");
    }
}
