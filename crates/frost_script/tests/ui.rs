//! `ui.focus`: the host leaves a script's request in the world, where the interface
//! finds it. The host knows no interface.

use frost_core::{Data, DataKey, InputFrame, InputMap, World, UI_FOCUS};
use frost_script::ScriptHost;

#[test]
fn a_script_asks_for_the_focus_by_leaving_the_node_in_the_world() {
    let mut world = World::new();
    let (first, node) = (world.spawn(), world.spawn());
    world.despawn(first);
    world.name(node, "resume").unwrap();
    let map = InputMap::new();
    let step =
        |host: &mut ScriptHost, world: &mut World| host.step(world, &InputFrame::new(1, &map), &map, 0.5);
    let mut host = ScriptHost::new();
    host.load("test", "function step() end").unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.state(UI_FOCUS), None, "a game that never asks keeps nothing");

    host.reload("test", "function step() ui.focus(find('resume')) end").unwrap();
    step(&mut host, &mut world).unwrap();
    let part = |at: f64, number: u32| (DataKey::Number(at), Data::Number(f64::from(number)));
    let asked = Data::Table(vec![part(0.0, node.index()), part(1.0, node.generation())]);
    assert_eq!(world.state(UI_FOCUS), Some(&asked), "its slot and its generation");

    // The frame's size is what the host was told.
    host.set_frame(320.0, 180.0);
    host.reload("test", "function step() local w, h = frame.size() assert(w == 320 and h == 180) end")
        .unwrap();
    step(&mut host, &mut world).unwrap();

    host.reload("test", "function step() ui.focus('resume') end").unwrap();
    let error = step(&mut host, &mut world).unwrap_err().to_string();
    assert!(error.contains("`ui.focus` needs an entity"), "{error}");
}

/// `frame.fps` and `frame.scale` read what the game asks of the display and ask for
/// another; none of it is the world's, so the checksum is the one of a game that never
/// asked.
#[test]
fn a_script_reads_and_asks_the_cap_and_the_scale_and_the_world_holds_neither() {
    let map = InputMap::new();
    let step =
        |host: &mut ScriptHost, world: &mut World| host.step(world, &InputFrame::new(1, &map), &map, 0.5);
    let (mut world, mut plain) = (World::new(), World::new());
    let mut host = ScriptHost::new();
    host.set_display(frost_core::Display { fps: 60, scale: 1.0, tier: 0 });
    host.load("test", "function step() assert(frame.fps() == 60 and frame.scale() == 1) end").unwrap();
    step(&mut host, &mut world).unwrap();
    step(&mut host, &mut plain).unwrap();
    host.reload(
        "test",
        "function step() assert(frame.fps(30) == 30 and frame.fps() == 30) assert(frame.scale(0.5) == 0.5) end",
    )
    .unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(host.displayed(), frost_core::Display { fps: 30, scale: 0.5, tier: 0 });
    assert_eq!(world.checksum(), plain.checksum(), "asking the display for something changes no world");
    host.reload("test", "function step() frame.fps(0) end").unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(host.displayed().fps, 0, "0 is as many as the display shows");

    for (wrong, said) in [
        ("frame.fps(241)", "`frame.fps` needs a whole number of pictures a second from 1 to 240"),
        ("frame.fps(29.97)", "`frame.fps` needs a whole number"),
        ("frame.fps('30')", "`frame.fps` needs a whole number"),
        ("frame.scale(0.25)", "`frame.scale` needs a scale from 0.5"),
        ("frame.scale(2)", "`frame.scale` needs a scale from 0.5"),
    ] {
        host.reload("test", &format!("function step() {wrong} end")).unwrap();
        let error = step(&mut host, &mut world).unwrap_err().to_string();
        assert!(error.contains(said), "{wrong}: {error}");
        assert_eq!(
            host.displayed(),
            frost_core::Display { fps: 0, scale: 0.5, tier: 0 },
            "a refusal asks nothing"
        );
    }
    // At a script's top level there is no game yet to ask for.
    let mut early = ScriptHost::new();
    assert!(early.load("early", "frame.fps(30)").is_err());
}

/// `frame.tier` asks for all a tier of the project file writes at once and answers its
/// name; a name the file has not is an error that lists those it has.
#[test]
fn a_script_asks_for_a_tier_by_name_and_reads_its_name_back() {
    let map = InputMap::new();
    let mut world = World::new();
    let mut host = ScriptHost::new();
    let low = frost_core::Display { fps: 30, scale: 0.5, tier: 1 };
    let high = frost_core::Display { fps: 0, scale: 1.0, tier: 2 };
    host.set_tiers(vec![("low".to_owned(), low), ("high".to_owned(), high)]);
    let mut run = |host: &mut ScriptHost, body: &str| {
        host.reload("test", &format!("function step() {body} end")).map_err(|error| error.to_string())?;
        host.step(&mut world, &InputFrame::new(1, &map), &map, 0.5).map_err(|error| error.to_string())
    };
    host.load("test", "function step() end").unwrap();
    run(&mut host, "assert(frame.tier() == nil)").unwrap();
    run(&mut host, "assert(frame.tier('low') == 'low' and frame.fps() == 30 and frame.scale() == 0.5)")
        .unwrap();
    assert_eq!(host.displayed(), low);
    // A cap asked after it changes that number and leaves the tier.
    run(&mut host, "frame.fps(60) assert(frame.tier() == 'low')").unwrap();
    assert_eq!(host.displayed(), frost_core::Display { fps: 60, ..low });
    run(&mut host, "assert(frame.tier('high') == 'high')").unwrap();
    assert_eq!(host.displayed(), high);
    let said = run(&mut host, "frame.tier('medium')").unwrap_err();
    assert!(
        said.contains(
            "`frame.tier` needs a tier of the project file's `[tiers]` (low, high); this is \"medium\""
        ),
        "{said}"
    );
    let said = run(&mut host, "frame.tier(3)").unwrap_err();
    assert!(said.contains("(low, high); this is \"3\""), "{said}");
    assert_eq!(host.displayed(), high, "a refusal asks nothing");
}
