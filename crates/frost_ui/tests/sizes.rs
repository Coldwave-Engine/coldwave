//! Sizes nobody wrote: a text as big as its words, a stack as big as what is in it, a
//! child that fills what it is given. And what the pointer goes through, and a panel
//! turned with what is in it.

mod bench;

use bench::*;
use frost_core::{Schema, Value};
use frost_ui::{Theme, UiError};

fn f(number: f32) -> Value {
    Value::F32(number)
}

#[test]
fn a_text_with_no_size_has_the_box_its_words_are_drawn_in() {
    let mut bench = bench(Theme::default());
    // Eight units in from the top left corner: the words' corner, not their middle.
    let place = [("Anchor.x", f(0.0)), ("Anchor.y", f(1.0)), ("Anchor.dx", f(8.0)), ("Anchor.dy", f(-8.0))];
    let mut fields = vec![("Text.text", text("SCORE\n12"))];
    fields.extend_from_slice(&place);
    let score = bench.make("score", &["Node", "Anchor", "Text"], &fields);
    bench.step();
    // Five letters of 6 and two lines of 10, as the bench's renderer says.
    assert_eq!(bench.boxed("score"), [8.0, 152.0, 30.0, 20.0]);
    assert_eq!(bench.at(score), (23.0, 162.0), "placed by its middle, as it is drawn");
    // Drawn from its left end, it is placed by its left end, and the box is the same.
    bench.set(score, "Text.align", f(0.0));
    bench.step();
    assert_eq!((bench.boxed("score"), bench.at(score)), ([8.0, 152.0, 30.0, 20.0], (8.0, 162.0)));
    // The box follows the words, and a size that is given is kept.
    bench.set(score, "Text.text", text("7"));
    bench.set(score, "Node.h", f(40.0));
    bench.step();
    assert_eq!(bench.boxed("score"), [8.0, 132.0, 6.0, 40.0]);
    bench.set(score, "Node.min_w", f(20.0));
    bench.step();
    assert_eq!(bench.boxed("score")[2], 20.0, "never under its least");
}

#[test]
fn a_stack_or_a_grid_with_no_size_is_as_big_as_what_is_in_it() {
    let mut bench = bench(Theme::default());
    let stack = [("Stack.gap", f(4.0)), ("Stack.pad", f(3.0)), ("Anchor.x", f(0.0)), ("Anchor.y", f(0.0))];
    let menu = bench.make("menu", &["Node", "Anchor", "Stack", "Rect"], &stack);
    bench.make("name", &["Node", "Text"], &[("Node.parent", text("menu")), ("Text.text", text("PAUSED"))]);
    bench.button("a", "menu", &[("Node.order", Value::I32(1))]);
    let b = bench.button("b", "menu", &[("Node.order", Value::I32(2)), ("Node.w", f(90.0))]);
    bench.step();
    // As wide as its widest and as high as all three with two gaps, and the pad round.
    assert_eq!(bench.boxed("menu"), [0.0, 0.0, 96.0, 64.0]);
    assert_eq!(bench.boxed("name"), [30.0, 51.0, 36.0, 10.0]);
    assert_eq!(bench.boxed("a"), [18.0, 27.0, 60.0, 20.0]);
    assert_eq!(bench.number(menu, "Rect.w"), 96.0, "and its rectangle is drawn that size");
    // One hidden: the stack closes up round the rest.
    bench.set(b, "Node.shown", Value::Bool(false));
    bench.step();
    assert_eq!(bench.boxed("menu"), [0.0, 0.0, 66.0, 40.0]);
    // A size that is given is kept, each way on its own.
    bench.set(menu, "Node.w", f(200.0));
    bench.step();
    assert_eq!(bench.boxed("menu"), [0.0, 0.0, 200.0, 40.0]);
    // A row of two such stacks in a stack: it fits them as they fit theirs.
    bench.set(menu, "Node.parent", text("row"));
    bench.set(menu, "Node.w", f(0.0));
    bench.make("row", &["Node", "Anchor", "Stack"], &[("Stack.dir", text("right")), ("Stack.gap", f(10.0))]);
    bench.make("side", &["Node", "Stack"], &[("Node.parent", text("row")), ("Node.order", Value::I32(1))]);
    bench.button("c", "side", &[]);
    bench.step();
    assert_eq!(bench.boxed("row")[2..], [66.0 + 10.0 + 60.0, 40.0]);

    // A grid: as wide as its columns of the widest cell, as high as its rows.
    let grid =
        [("Grid.columns", Value::I32(2)), ("Grid.row", f(30.0)), ("Grid.gap", f(4.0)), ("Grid.pad", f(1.0))];
    bench.make("grid", &["Node", "Anchor", "Grid"], &grid);
    for name in ["g1", "g2", "g3"] {
        bench.button(name, "grid", &[]);
    }
    bench.step();
    assert_eq!(bench.boxed("grid")[2..], [60.0 * 2.0 + 4.0 + 2.0, 30.0 * 2.0 + 4.0 + 2.0]);
}

#[test]
fn a_stretched_child_fills_its_stack_across_and_shares_what_is_left_along() {
    let mut bench = bench(Theme::default());
    let column = [("Node.w", f(100.0)), ("Node.h", f(120.0)), ("Stack.gap", f(4.0)), ("Stack.pad", f(5.0))];
    bench.make("col", &["Node", "Anchor", "Stack"], &column);
    let a =
        bench.button("a", "col", &[("Node.order", Value::I32(1)), ("Anchor.stretch_x", Value::Bool(true))]);
    let b = bench.button("b", "col", &[("Node.order", Value::I32(2))]);
    let c = bench.button("c", "col", &[("Node.order", Value::I32(3))]);
    bench.step();
    // Across: from pad to pad. Not stretched: its own width, as before.
    let left = 160.0 - 50.0;
    assert_eq!(bench.boxed("a"), [left + 5.0, 150.0 - 5.0 - 20.0, 90.0, 20.0]);
    assert_eq!(bench.boxed("b")[2], 60.0);
    assert_eq!(bench.number(a, "Rect.w"), 90.0);
    // Along: `b` takes what the other two and the gaps leave, and `c` is under it.
    bench.set(b, "Anchor.stretch_y", Value::Bool(true));
    bench.step();
    assert_eq!(bench.boxed("b")[3], 110.0 - 40.0 - 8.0);
    assert_eq!(bench.boxed("c")[1], 30.0 + 5.0, "at the bottom, the pad clear");
    // Two that share have half each; with nothing left they have nothing.
    bench.set(c, "Anchor.stretch_y", Value::Bool(true));
    bench.step();
    assert_eq!((bench.boxed("b")[3], bench.boxed("c")[3]), (41.0, 41.0));
    bench.set(a, "Node.h", f(200.0));
    bench.step();
    assert_eq!(bench.boxed("b")[3], 0.0);
    // A stack with no size of its own is as wide as the widest that is not stretched.
    for (node, field) in [(b, "Anchor.stretch_y"), (c, "Anchor.stretch_y")] {
        bench.set(node, field, Value::Bool(false));
    }
    let col = bench.world.named("col").unwrap();
    bench.set(col, "Node.w", f(0.0));
    bench.set(c, "Node.w", f(70.0));
    bench.step();
    assert_eq!((bench.boxed("col")[2], bench.boxed("a")[2]), (80.0, 70.0));

    // In a grid a stretched child is as wide, or as high, as its cell.
    let grid = [("Node.w", f(100.0)), ("Grid.columns", Value::I32(2)), ("Grid.row", f(30.0))];
    bench.make("grid", &["Node", "Anchor", "Grid"], &grid);
    let wide = [("Anchor.stretch_x", Value::Bool(true)), ("Anchor.stretch_y", Value::Bool(true))];
    bench.button("cell", "grid", &wide);
    bench.step();
    assert_eq!(bench.boxed("cell")[2..], [50.0, 30.0]);
}

#[test]
fn the_pointer_goes_through_a_node_that_says_so() {
    let mut bench = bench(Theme::default());
    let backdrop = [("Anchor.stretch_x", Value::Bool(true)), ("Anchor.stretch_y", Value::Bool(true))];
    let dim = bench.make("dim", &["Node", "Anchor", "Rect"], &backdrop);
    let go = bench.button("go", "", &[]);
    let press = |bench: &mut Bench, x: f32, y: f32| {
        bench.point(x, y);
        bench.hold(PRESS, 1.0);
        let taken = bench.ui.step(&mut bench.world, &bench.input, &mut measure).unwrap();
        bench.hold(PRESS, 0.0);
        bench.world.clear_events();
        bench.ui.step(&mut bench.world, &bench.input, &mut measure).unwrap();
        (taken, bench.world.new_events().len())
    };
    // A backdrop is a box like any other: a press on it is the interface's.
    bench.step();
    assert_eq!(press(&mut bench, 10.0, 10.0), (true, 0));
    // One the pointer goes through leaves the press to the game; the button on it is
    // still a button.
    bench.set(dim, "Node.pointer", Value::Bool(false));
    assert_eq!(press(&mut bench, 10.0, 10.0), (false, 0));
    assert_eq!(press(&mut bench, 160.0, 90.0), (true, 1));
    // A button the pointer goes through is the keys' alone.
    bench.set(go, "Node.pointer", Value::Bool(false));
    assert_eq!(press(&mut bench, 160.0, 90.0), (false, 0));
    assert_eq!(bench.tap(ACCEPT, 1.0), [sent("go", "go", None)]);
}

#[test]
fn a_fill_keeps_its_own_inset_clear_at_both_ends_and_a_label_reads_the_value() {
    let mut bench = bench(Theme::default());
    let slider = [
        ("Node.w", f(100.0)),
        ("Node.h", f(10.0)),
        ("Slider.value", f(0.5)),
        ("Slider.fill", text("fill")),
        ("Slider.label", text("says")),
    ];
    let level = bench.make("level", &["Node", "Anchor", "Slider"], &slider);
    let inset =
        [("Node.parent", text("level")), ("Node.h", f(6.0)), ("Anchor.x", f(0.0)), ("Anchor.dx", f(2.0))];
    bench.make("fill", &["Node", "Anchor", "Rect"], &inset);
    let says = bench.make("says", &["Text"], &[]);
    bench.step();
    // Two units clear at the left, and at the right when it is full.
    assert_eq!(bench.boxed("fill"), [112.0, 87.0, 48.0, 6.0]);
    assert_eq!(bench.get(says, "Text.text"), text("0.5"), "as many decimals as its step");
    bench.set(level, "Slider.value", f(1.0));
    bench.step();
    assert_eq!(bench.boxed("fill"), [112.0, 87.0, 96.0, 6.0]);
    assert_eq!(bench.get(says, "Text.text"), text("1.0"));
    for (step, value, reads) in [(5.0, 35.0, "35"), (0.25, 0.75, "0.75"), (0.0, 0.5, "0.50")] {
        bench.set(level, "Slider.max", f(100.0));
        bench.set(level, "Slider.step", f(step));
        bench.set(level, "Slider.value", f(value));
        bench.step();
        assert_eq!(bench.get(says, "Text.text"), text(reads));
    }
    // A label that is not a text is said.
    bench.set(level, "Slider.label", text("fill"));
    let error = bench.ui.step(&mut bench.world, &bench.input, &mut measure).unwrap_err();
    assert!(error.to_string().starts_with("E1305: the `Slider.label` of `level` names \"fill\""), "{error}");
}

#[test]
fn a_tween_of_the_place_of_a_node_the_interface_places_is_refused() {
    let mut bench = bench(Theme::default());
    let tween = Schema::new("Tween")
        .field("slot", Value::I32(0))
        .field("generation", Value::I32(0))
        .field("component", text(""))
        .field("field", text(""));
    bench.world.declare(tween).unwrap();
    let free = bench.make("free", &["Node"], &[]);
    let panel = bench.make("panel", &["Node", "Anchor"], &[]);
    let aim = |bench: &mut Bench, at: frost_core::Entity, component: &str| {
        let tween = bench.world.named("t").unwrap_or_else(|| bench.make("t", &["Tween"], &[]));
        bench.set(tween, "Tween.slot", Value::I32(at.index() as i32));
        bench.set(tween, "Tween.generation", Value::I32(at.generation() as i32));
        bench.set(tween, "Tween.component", text(component));
        bench.set(tween, "Tween.field", text("y"));
        bench.ui.settle(&mut bench.world, &mut measure)
    };
    // A node the interface does not place is the game's to move, and so is any other
    // component of one it does.
    assert_eq!(aim(&mut bench, free, "Transform"), Ok(()));
    assert_eq!(aim(&mut bench, panel, "Scale"), Ok(()));
    let error = aim(&mut bench, panel, "Transform").unwrap_err();
    assert_eq!(error, UiError::Tweened { node: "`panel`".into(), field: "y".into() });
    assert_eq!(error.to_string(), "E1306: a tween moves the `Transform.y` of `panel`, and the interface puts that node where its `Anchor`, or the stack or grid it is in, says: the tween would do nothing. Tween its `Anchor.dx` or `Anchor.dy` to slide it, or its `Scale` or `Opacity`.");
}

#[test]
fn a_turned_panel_carries_what_is_in_it_round_and_is_pressed_where_it_stands() {
    let mut bench = bench(Theme::default());
    let size = |w: f32, h: f32| [("Node.w", Value::F32(w)), ("Node.h", Value::F32(h))];
    let panel = bench.make("panel", &["Node", "Anchor", "Rect"], &size(100.0, 60.0));
    // A button on the panel's right edge, and a stamp on the button turned again.
    let mut fields = size(20.0, 10.0).to_vec();
    fields.extend([
        ("Node.parent", text("panel")),
        ("Anchor.x", Value::F32(1.0)),
        ("Button.event", text("go")),
    ]);
    let button = bench.make("button", &["Node", "Anchor", "Rect", "Button"], &fields);
    let stamp = bench.make(
        "stamp",
        &["Node", "Anchor", "Rect"],
        &[
            ("Node.parent", text("button")),
            ("Node.turn", Value::F32(30.0)),
            ("Node.pointer", Value::Bool(false)),
        ],
    );
    bench.step();
    assert_eq!(bench.at(button), (200.0, 90.0));
    assert!(!bench.world.has(button, bench.id("Inherit")), "nothing turned, nothing written");

    // A quarter turn anticlockwise: the panel's right edge is now its top.
    bench.set(panel, "Node.turn", Value::F32(90.0));
    bench.step();
    let near =
        |(x, y): (f32, f32), (to_x, to_y): (f32, f32)| (x - to_x).abs() < 1e-3 && (y - to_y).abs() < 1e-3;
    assert!(near(bench.at(button), (160.0, 130.0)), "{:?}", bench.at(button));
    assert_eq!(bench.at(panel), (160.0, 90.0), "about its own middle");
    let turn = |bench: &Bench, node| bench.number(node, "Inherit.turn");
    assert_eq!((turn(&bench, panel), turn(&bench, button), turn(&bench, stamp)), (90.0, 90.0, 120.0));
    assert_eq!(bench.number(button, "Rect.w"), 20.0, "its size is as it was");

    // The button stands on end: nine units above its middle is on it, nine beside is not.
    let press = |bench: &mut Bench, x: f32, y: f32| {
        bench.point(x, y);
        bench.step();
        bench.hold(PRESS, 1.0);
        bench.step();
        bench.hold(PRESS, 0.0);
        bench.step().iter().any(|(name, about, _)| (name.as_str(), about.as_str()) == ("go", "button"))
    };
    assert!(!press(&mut bench, 169.0, 130.0));
    assert!(press(&mut bench, 160.0, 139.0));

    // Level again, it is where it was.
    bench.point(0.0, 0.0);
    bench.set(panel, "Node.turn", Value::F32(0.0));
    bench.step();
    assert_eq!(bench.at(button), (200.0, 90.0));
    assert_eq!(turn(&bench, button), 0.0);
}
