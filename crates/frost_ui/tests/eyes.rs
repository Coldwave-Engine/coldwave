//! The interface of a game for several players, each node for whom its `For` says: every
//! machine lays them all out and comes to one world.

mod bench;

use bench::*;
use frost_core::{PlayerId, Schema, Value};
use frost_ui::Theme;

/// A bench with what a camera is and whose a thing is.
fn shared() -> Bench {
    let mut bench = bench(Theme::default());
    bench.world.declare(Schema::new("Camera").field("zoom", Value::F32(1.0))).unwrap();
    bench.world.declare(frost_core::for_schema()).unwrap();
    bench
}

#[test]
fn a_node_on_a_thing_is_where_the_camera_of_the_player_it_is_for_sees_that_thing() {
    let mut bench = shared();
    let at = |x: f32, y: f32| [("Transform.x", Value::F32(x)), ("Transform.y", Value::F32(y))];
    let hero = bench.make("hero", &[], &at(200.0, 90.0));
    let screen = bench.id("Screen");
    assert!(bench.world.remove(hero, screen), "it is in the world, not on the frame");
    // Player 0 looks from the frame's own middle, player 1 from the hero's right, twice as near.
    for (player, x, zoom) in [(0, 160.0, 1.0), (1, 260.0, 2.0)] {
        let eye = bench.make(&format!("eye-{player}"), &["Camera", "For"], &at(x, 90.0));
        bench.set(eye, "Camera.zoom", Value::F32(zoom));
        bench.set(eye, "For.player", Value::I32(player));
    }
    let name = |bench: &mut Bench, name: &str, field: &str, player: i32| {
        let node = bench.make(name, &["Node", "Anchor", "Text", "For"], &[("Anchor.to", text("hero"))]);
        bench.set(node, field, Value::I32(player));
        node
    };
    let names = [
        name(&mut bench, "for-0", "For.player", 0),
        name(&mut bench, "for-1", "For.player", 1),
        // Several see these: they are where player 0's camera sees the hero.
        name(&mut bench, "but-0", "For.except", 0),
        name(&mut bench, "for-all", "For.player", -1),
    ];
    bench.step();
    assert_eq!(names.map(|node| bench.at(node)), [(200.0, 90.0), (40.0, 90.0), (200.0, 90.0), (200.0, 90.0)]);

    // One player's camera moves: only what is placed through it does.
    let eye = bench.world.named("eye-1").unwrap();
    bench.set(eye, "Transform.x", Value::F32(230.0));
    bench.step();
    assert_eq!(
        names.map(|node| bench.at(node)),
        [(200.0, 90.0), (100.0, 90.0), (200.0, 90.0), (200.0, 90.0)]
    );
}

/// Player `player`'s value for an action of the bench.
fn hold(bench: &mut Bench, player: u8, action: usize, value: f32) {
    bench.input.set(PlayerId(player), bench.actions[action], value);
}

/// Player 1's pointer at a place in frame units.
fn point(bench: &mut Bench, x: f32, y: f32) {
    hold(bench, 1, 5, x / 320.0 * 2.0 - 1.0);
    hold(bench, 1, 6, y / 180.0 * 2.0 - 1.0);
}

/// A step's events by name, and whose press the interface took.
fn step(bench: &mut Bench) -> (Vec<String>, u16) {
    bench.world.clear_events();
    let taken = bench.ui.step(&mut bench.world, &bench.input, &mut measure).unwrap();
    let sent = bench.world.new_events().iter();
    (sent.map(|event| bench.world.event_name(event.id).to_owned()).collect(), taken)
}

/// The nodes with player 0's and player 1's focus.
fn focused(bench: &mut Bench) -> [String; 2] {
    [0, 1].map(|player| {
        let tree = bench.ui.tree(&bench.world, PlayerId(player), &mut measure).unwrap();
        let node = tree.iter().find(|branch| branch.focused).map(|branch| branch.entity);
        node.and_then(|node| bench.world.name_of(node)).unwrap_or("nothing").to_owned()
    })
}

#[test]
fn each_player_uses_the_nodes_for_them_with_a_pointer_and_a_focus_of_their_own() {
    let mut bench = shared();
    // Two bags at one place, one for each player, each of two buttons, one over the other.
    for player in [0, 1] {
        let bag = format!("bag-{player}");
        let node = bench.make(&bag, &["Node", "Anchor", "For"], &[("Node.w", Value::F32(80.0))]);
        bench.set(node, "Node.h", Value::F32(80.0));
        bench.set(node, "For.player", Value::I32(player));
        for (name, dy) in [("eat", 20.0), ("drop", -20.0)] {
            bench.button(&format!("{name}-{player}"), &bag, &[("Anchor.dy", Value::F32(dy))]);
        }
    }
    let quiet: Vec<String> = Vec::new();
    assert_eq!(step(&mut bench), (quiet.clone(), 0));
    assert_eq!(focused(&mut bench), ["eat-0", "eat-1"]);

    // Player 1's keys move player 1's focus and use what has it.
    hold(&mut bench, 1, Y, -1.0);
    assert_eq!(step(&mut bench).0, ["ui_moved"]);
    hold(&mut bench, 1, Y, 0.0);
    hold(&mut bench, 1, ACCEPT, 1.0);
    assert_eq!(step(&mut bench).0, ["drop-1"]);
    hold(&mut bench, 1, ACCEPT, 0.0);
    step(&mut bench);
    assert_eq!(focused(&mut bench), ["eat-0", "drop-1"]);

    // And their pointer presses their button where player 0's lies too: the press is theirs.
    point(&mut bench, 160.0, 110.0);
    hold(&mut bench, 1, PRESS, 1.0);
    assert_eq!(step(&mut bench), (vec!["ui_moved".to_owned()], 2));
    hold(&mut bench, 1, PRESS, 0.0);
    assert_eq!(step(&mut bench), (vec!["eat-1".to_owned()], 0));
    assert_eq!(focused(&mut bench), ["eat-0", "eat-1"]);

    // A menu that keeps the interface to itself keeps its own player's alone.
    let bag = bench.world.named("bag-1").unwrap();
    bench.set(bag, "Node.modal", Value::Bool(true));
    hold(&mut bench, 0, ACCEPT, 1.0);
    hold(&mut bench, 0, PRESS, 1.0);
    hold(&mut bench, 1, PRESS, 1.0);
    point(&mut bench, 5.0, 5.0);
    assert_eq!(step(&mut bench), (vec!["eat-0".to_owned()], 2), "player 0 pressed beside every node");

    // A script that asks for a node moves its player's focus and no other's.
    let node = bench.world.named("drop-0").unwrap();
    frost_core::ask_focus(&mut bench.world, node);
    bench.settle();
    assert_eq!(focused(&mut bench), ["drop-0", "eat-1"]);
}

#[test]
fn what_several_players_see_answers_player_0_and_a_pointer_nobody_moved_is_nowhere() {
    let mut bench = shared();
    // In the very middle of the frame, where a pointer that was never moved reads.
    let both = bench.button("vote", "", &[]);
    let own = bench.button("mine", "", &[]);
    for (node, field) in [(both, "For.except"), (own, "For.player")] {
        let whose = bench.id("For");
        bench.world.insert(node, whose).unwrap();
        bench.set(node, field, Value::I32(1));
    }
    hold(&mut bench, 1, PRESS, 1.0);
    assert_eq!(step(&mut bench), (vec![], 0));
    hold(&mut bench, 1, PRESS, 0.0);
    assert_eq!(step(&mut bench), (vec![], 0), "player 1 has a button to press and no pointer");
    bench.point(160.0, 90.0);
    bench.hold(PRESS, 1.0);
    assert_eq!(step(&mut bench).1, 1);
    bench.hold(PRESS, 0.0);
    assert_eq!(step(&mut bench).0, ["vote"]);
}
