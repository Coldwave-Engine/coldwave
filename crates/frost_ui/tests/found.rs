//! What an outside tester's game found, each as the small scene that showed it.

mod bench;

use bench::*;
use frost_core::Value;
use frost_ui::Theme;

#[test]
fn an_empty_bar_draws_nothing_whatever_its_fill_is_drawn_with() {
    let mut bench = bench(Theme::default());
    let bar = bench.make(
        "bar",
        &["Node", "Anchor", "Bar"],
        &[
            ("Node.w", Value::F32(100.0)),
            ("Node.h", Value::F32(8.0)),
            ("Bar.value", Value::F32(0.5)),
            ("Bar.fill", text("fill")),
        ],
    );
    let fill = bench.make(
        "fill",
        &["Node", "Anchor", "Rect"],
        &[("Node.parent", text("bar")), ("Node.h", Value::F32(8.0)), ("Anchor.x", Value::F32(0.0))],
    );
    bench.step();
    assert_eq!((bench.number(fill, "Rect.w"), bench.seen(fill)), (50.0, 1.0));
    // At nothing the fill is hidden: its rectangle keeps the last width it was given,
    // and a sliced sprite of no width would still draw its borders.
    bench.set(bar, "Bar.value", Value::F32(0.0));
    bench.step();
    assert_eq!(bench.seen(fill), 0.0, "an empty bar shows no fill");
    bench.set(bar, "Bar.value", Value::F32(0.25));
    bench.step();
    assert_eq!((bench.number(fill, "Rect.w"), bench.seen(fill)), (25.0, 1.0));
}

#[test]
fn a_stick_pushed_two_ways_goes_the_way_it_is_pushed_further() {
    let mut bench = bench(Theme::default());
    bench.make(
        "col",
        &["Node", "Anchor", "Stack"],
        &[("Node.w", Value::F32(100.0)), ("Node.h", Value::F32(70.0))],
    );
    let child = |bench: &mut Bench, name: &str, kind: &str, order: i32| {
        bench.make(
            name,
            &["Node", kind],
            &[
                ("Node.parent", text("col")),
                ("Node.w", Value::F32(60.0)),
                ("Node.h", Value::F32(20.0)),
                ("Node.order", Value::I32(order)),
            ],
        )
    };
    let slider = child(&mut bench, "vol", "Slider", 1);
    bench.set(slider, "Slider.value", Value::F32(0.5));
    child(&mut bench, "a", "Button", 2);
    bench.step();
    let mut push = |x: f32, y: f32| {
        bench.hold(X, x);
        bench.hold(Y, y);
        let sent = bench.step();
        bench.hold(X, 0.0);
        bench.hold(Y, 0.0);
        bench.step();
        (sent, bench.number(slider, "Slider.value"))
    };
    // Mostly down: the focus moves and the slider stays.
    assert_eq!(push(-0.6, -1.0), (vec![sent("ui_moved", "a", None)], 0.5));
    assert_eq!(push(0.6, 1.0), (vec![sent("ui_moved", "vol", None)], 0.5));
    // Mostly left: the slider moves and the focus stays.
    assert_eq!(push(-1.0, -0.6).1, 0.4);
    // Not past half way: not pushed at all.
    assert_eq!(push(0.5, -0.5), (vec![], 0.4));
    assert_eq!(push(0.51, 0.0).1, 0.5);
}

#[test]
fn a_button_a_modal_node_shuts_out_is_at_rest() {
    let theme = Theme { normal: Some(1), focus: Some(2), pressed: Some(3), off: Some(4), locked: None };
    let mut bench = bench(theme);
    let button = |bench: &mut Bench, name: &str, parent: &str| {
        bench.make(
            name,
            &["Node", "Anchor", "Rect", "Button"],
            &[
                ("Node.parent", text(parent)),
                ("Node.w", Value::F32(60.0)),
                ("Node.h", Value::F32(20.0)),
                ("Button.event", text(name)),
            ],
        )
    };
    let a = button(&mut bench, "a", "");
    let modal = bench.make(
        "m",
        &["Node", "Anchor"],
        &[("Node.shown", Value::Bool(false)), ("Node.modal", Value::Bool(true))],
    );
    button(&mut bench, "b", "m");
    bench.step();
    assert_eq!(bench.get(a, "Rect.color"), Value::I32(2));
    // The accept that uses it opens the modal node, as a script would in that step.
    bench.hold(ACCEPT, 1.0);
    assert_eq!(bench.step(), vec![sent("a", "a", None)]);
    assert_eq!(bench.get(a, "Rect.color"), Value::I32(3), "pressed while it is held");
    bench.set(modal, "Node.shown", Value::Bool(true));
    bench.step();
    assert_eq!(bench.get(a, "Rect.color"), Value::I32(1), "shut out, and so at rest");
    bench.hold(ACCEPT, 0.0);
    bench.step();
    assert_eq!(bench.get(a, "Rect.color"), Value::I32(1));
}

#[test]
fn hiding_a_node_leaves_its_own_opacity_and_a_panel_s_fades_and_grows_what_is_in_it() {
    let mut bench = bench(Theme::default());
    let panel = bench.make(
        "panel",
        &["Node", "Anchor", "Rect", "Opacity", "Scale"],
        &[
            ("Node.w", Value::F32(100.0)),
            ("Node.h", Value::F32(60.0)),
            ("Node.shown", Value::Bool(false)),
            ("Opacity.alpha", Value::F32(0.5)),
        ],
    );
    let child = bench.make(
        "child",
        &["Node", "Anchor", "Rect", "Opacity"],
        &[
            ("Node.parent", text("panel")),
            ("Node.w", Value::F32(20.0)),
            ("Node.h", Value::F32(10.0)),
            ("Anchor.x", Value::F32(1.0)),
            ("Opacity.alpha", Value::F32(0.8)),
        ],
    );
    bench.step();
    let own = |bench: &Bench| (bench.number(panel, "Opacity.alpha"), bench.number(child, "Opacity.alpha"));
    assert_eq!((bench.seen(panel), bench.seen(child), own(&bench)), (0.0, 0.0, (0.5, 0.8)));
    // Shown, each has the opacity the scene gave it, and the child the panel's as well.
    bench.set(panel, "Node.shown", Value::Bool(true));
    bench.step();
    assert_eq!((bench.seen(panel), bench.seen(child), own(&bench)), (1.0, 0.5, (0.5, 0.8)));
    assert_eq!(bench.at(child), (200.0, 90.0), "its right edge on the panel's");
    // A panel twice as wide carries its child out with it, twice as wide too.
    bench.set(panel, "Scale.x", Value::F32(2.0));
    bench.step();
    assert_eq!(bench.at(child), (240.0, 90.0));
    assert_eq!((bench.number(child, "Inherit.x"), bench.number(child, "Inherit.y")), (2.0, 1.0));
    assert_eq!(bench.number(child, "Rect.w"), 20.0, "its own size is as it was");
    // A node that never needed one is given no `Inherit`.
    let alone = bench.make("alone", &["Node", "Anchor"], &[]);
    bench.step();
    assert!(!bench.world.has(alone, bench.id("Inherit")));
}

/// One step, and how many nodes it laid out.
fn laid(bench: &mut Bench) -> u64 {
    frost_profile::end_frame();
    bench.step();
    frost_profile::end_frame();
    let counters = frost_profile::last_frame().counters;
    counters.iter().find(|counter| counter.name == "ui.laid").map_or(0, |counter| counter.value)
}

#[test]
fn an_interface_nobody_wrote_to_is_not_laid_out_again() {
    let mut bench = bench(Theme::default());
    let [menu, start, options, _] = menu(&mut bench);
    // Something of the game that is no node: a thing with a place.
    let ball = bench.world.spawn();
    let transform = bench.id("Transform");
    bench.world.insert(ball, transform).unwrap();
    bench.settle();
    // Settled is laid out. A button takes the focus, which is kept beside the
    // components and moves no box.
    assert_eq!([laid(&mut bench), laid(&mut bench)], [0, 0]);

    // The game moves its ball every step: no node's business.
    bench.world.set(ball, transform, "x", Value::F32(3.0)).unwrap();
    assert_eq!(laid(&mut bench), 0);
    // A script widens a button, moves the menu, hides one: each is laid out, once.
    let was = bench.at(options);
    bench.set(start, "Node.h", Value::F32(50.0));
    assert_eq!(laid(&mut bench), 4);
    assert!(bench.at(options) != was);
    assert_eq!(laid(&mut bench), 0);
    bench.set(start, "Transform.x", Value::F32(1.0));
    assert_eq!(laid(&mut bench), 4);
    assert_eq!(bench.at(start).0, 160.0, "a stack's child is where the stack puts it");
    bench.set(menu, "Opacity.alpha", Value::F32(0.5));
    assert_eq!((laid(&mut bench), bench.seen(start)), (4, 0.5));
    assert_eq!(laid(&mut bench), 0);
    // A name given to something is a parent found or lost, and a despawn is a row gone.
    bench.world.name(ball, "ball").unwrap();
    assert_eq!(laid(&mut bench), 4);
    bench.world.despawn(ball);
    assert_eq!([laid(&mut bench), laid(&mut bench)], [4, 0]);
    // A world put back from a copy is another world.
    let kept = bench.world.clone();
    bench.step();
    bench.world = kept;
    assert_eq!([laid(&mut bench), laid(&mut bench)], [4, 0]);
}

#[test]
fn words_written_on_no_node_leave_the_interface_but_a_choice_s_label_does_not() {
    let mut bench = bench(Theme::default());
    menu(&mut bench);
    // A score over the world, written every step, and the label a choice writes its option into.
    let score = bench.make("score", &["Text"], &[("Text.text", text("0"))]);
    let size = bench.make(
        "size",
        &["Node", "Choice"],
        &[
            ("Node.parent", text("menu")),
            ("Node.w", Value::F32(80.0)),
            ("Node.h", Value::F32(30.0)),
            ("Choice.options", text("S|M")),
            ("Choice.label", text("size_words")),
        ],
    );
    let words = bench.make("size_words", &["Text"], &[]);
    bench.settle();
    assert_eq!([laid(&mut bench), laid(&mut bench)], [0, 0]);
    for points in ["10", "20", "30"] {
        bench.set(score, "Text.text", text(points));
        assert_eq!(laid(&mut bench), 0, "a number over the world is no node's");
    }
    // A label a script writes over is the interface's again: it writes the option back.
    bench.set(words, "Text.text", text("big"));
    assert_eq!(laid(&mut bench), 5);
    assert_eq!(bench.get(words, "Text.text"), text("S"));
    // Its option changed by a script is laid out too, as any write to a node.
    bench.set(size, "Choice.index", Value::I32(1));
    assert_eq!(laid(&mut bench), 5);
    assert_eq!(bench.get(words, "Text.text"), text("M"));
}
