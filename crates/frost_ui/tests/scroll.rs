//! Views: a node with a `Scroll` moves what it places, kept to how far that reaches, shows
//! and is pressed only inside its box, and follows the focus.

mod bench;

use bench::*;
use frost_core::Value;
use frost_ui::Theme;

fn f(number: f32) -> Value {
    Value::F32(number)
}

/// A view of 100 by 50 in the middle of the frame, ten buttons of 20 high stacked in it.
fn list(bench: &mut Bench) -> frost_core::Entity {
    let view = bench.make(
        "list",
        &["Node", "Anchor", "Stack", "Scroll"],
        &[("Node.w", f(100.0)), ("Node.h", f(50.0))],
    );
    for row in 1..=10 {
        bench.button(&format!("r{row}"), "list", &[("Node.order", Value::I32(row))]);
    }
    view
}

#[test]
fn a_view_moves_what_it_holds_as_far_as_that_reaches_and_clips_it_to_its_box() {
    let mut bench = bench(Theme::default());
    let view = list(&mut bench);
    bench.step();
    let r1 = bench.world.named("r1").unwrap();
    // The first row at the top of the view (whose top is at 115), and clipped to it.
    assert_eq!(bench.at(r1), (160.0, 105.0));
    let clip =
        ["clip_x", "clip_y", "clip_w", "clip_h"].map(|field| bench.number(r1, &format!("Inherit.{field}")));
    assert_eq!(clip, [160.0, 90.0, 100.0, 50.0]);
    assert!(!bench.world.has(view, bench.id("Inherit")), "the view itself is in none");

    // Thirty units down the list: the first row is out of sight, and a press there finds
    // nothing, while the third is pressed where it now stands.
    bench.set(view, "Scroll.y", f(30.0));
    bench.step();
    assert_eq!(bench.at(r1), (160.0, 135.0));
    let press = |bench: &mut Bench, x: f32, y: f32| {
        bench.point(x, y);
        bench.step();
        bench.hold(PRESS, 1.0);
        bench.step();
        bench.hold(PRESS, 0.0);
        let sent = bench.step();
        sent.into_iter().find(|(name, ..)| name.starts_with('r')).map(|(name, ..)| name)
    };
    assert_eq!(press(&mut bench, 160.0, 120.0), None, "the first row, outside the view");
    assert_eq!(press(&mut bench, 160.0, 100.0), Some("r3".to_owned()));

    // Past the end, it stops at the last row: 200 units of rows in 50.
    bench.set(view, "Scroll.y", f(1000.0));
    bench.step();
    assert_eq!(bench.number(view, "Scroll.y"), 150.0, "the field says where it stands");
    let r10 = bench.world.named("r10").unwrap();
    assert_eq!(bench.at(r10), (160.0, 75.0));
    // Across, it does not move: its axis is up and down.
    bench.set(view, "Scroll.x", f(20.0));
    bench.step();
    assert_eq!(bench.number(view, "Scroll.x"), 0.0);
}

#[test]
fn the_focus_moved_out_of_sight_brings_its_node_into_the_view() {
    let mut bench = bench(Theme::default());
    let view = list(&mut bench);
    bench.step();
    assert_eq!(bench.focus(), "r1");
    for _ in 0..3 {
        bench.tap(Y, -1.0);
    }
    // The fourth row's bottom was 30 below the view's: the view moved that far, no more.
    assert_eq!(bench.focus(), "r4");
    assert_eq!(bench.number(view, "Scroll.y"), 30.0);
    // And back up to the first, which the view shows again from the top.
    for _ in 0..3 {
        bench.tap(Y, 1.0);
    }
    assert_eq!(bench.focus(), "r1");
    assert_eq!(bench.number(view, "Scroll.y"), 0.0);
}
