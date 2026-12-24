//! Where the focus goes: along a grid and out of it, back to where it was, to the node
//! a script names, and onto a node that is locked.

mod bench;

use bench::*;
use frost_core::{PlayerId, Value};
use frost_ui::Theme;

/// The tester's screen: a grid of three by two buttons, and one button under it.
fn courts(bench: &mut Bench, off: &[&str]) {
    bench.make(
        "grid",
        &["Node", "Anchor", "Grid"],
        &[
            ("Node.w", Value::F32(200.0)),
            ("Node.h", Value::F32(90.0)),
            ("Anchor.dy", Value::F32(20.0)),
            ("Grid.columns", Value::I32(3)),
            ("Grid.row", Value::F32(40.0)),
            ("Grid.gap", Value::F32(4.0)),
        ],
    );
    for cell in 1..=6 {
        let name = format!("c{cell}");
        let off = Value::Bool(off.contains(&name.as_str()));
        bench.button(&name, "grid", &[("Node.order", Value::I32(cell)), ("Button.off", off)]);
    }
    bench.button("done", "", &[("Anchor.y", Value::F32(0.0)), ("Anchor.dy", Value::F32(14.0))]);
    bench.step();
}

const RIGHT: (usize, f32) = (X, 1.0);
const LEFT: (usize, f32) = (X, -1.0);
const UP: (usize, f32) = (Y, 1.0);
const DOWN: (usize, f32) = (Y, -1.0);

/// Where the focus is after each of some taps, from where it is now.
fn walk(bench: &mut Bench, taps: &[(usize, f32)]) -> String {
    let mut seen = vec![bench.focus()];
    for (action, value) in taps {
        bench.tap(*action, *value);
        seen.push(bench.focus());
    }
    seen.join(" ")
}

#[test]
fn a_grid_is_walked_along_its_rows_and_columns_and_left_only_by_an_edge_with_something_beyond() {
    let fresh = |off: &[&str], to: &[(usize, f32)]| {
        let mut bench = bench(Theme::default());
        courts(&mut bench, off);
        walk(&mut bench, to);
        bench
    };
    let from = |start: &[(usize, f32)], taps: &[(usize, f32)]| walk(&mut fresh(&[], start), taps);
    // Along a row and no further: nothing is beyond its ends.
    assert_eq!(from(&[], &[RIGHT; 4]), "c1 c2 c3 c3 c3");
    assert_eq!(from(&[], &[LEFT; 2]), "c1 c1 c1");
    // Down a column, out to the button under the grid, and no further.
    assert_eq!(from(&[], &[DOWN; 4]), "c1 c4 done done done");
    assert_eq!(from(&[], &[UP; 3]), "c1 c1 c1 c1");
    assert_eq!(from(&[RIGHT], &[DOWN; 3]), "c2 c5 done done");
    // Up is the way back: to the cell that was left, not the one straight above.
    assert_eq!(from(&[RIGHT, RIGHT], &[DOWN, DOWN, DOWN, UP, UP, UP]), "c3 c6 done done c6 c3 c3");
    // A button under the middle of the grid has nothing beside it.
    assert_eq!(from(&[DOWN, DOWN], &[LEFT, RIGHT, UP]), "done done done c4");
    // A cell that is off is passed over, and the way back is the way that was come.
    let off = |start: &[(usize, f32)], taps: &[(usize, f32)]| walk(&mut fresh(&["c5"], start), taps);
    assert_eq!(off(&[RIGHT], &[DOWN, DOWN, UP, UP]), "c2 done done c2 c2");
    assert_eq!(off(&[DOWN], &[RIGHT, LEFT]), "c4 c6 c4");
}

#[test]
fn a_stack_goes_round_a_node_names_its_neighbour_and_anything_else_stays() {
    let mut bench = bench(Theme::default());
    bench.make(
        "col",
        &["Node", "Anchor", "Stack"],
        &[("Node.w", Value::F32(80.0)), ("Node.h", Value::F32(70.0)), ("Anchor.x", Value::F32(0.0))],
    );
    for (order, name) in ["a", "b", "c"].into_iter().enumerate() {
        bench.button(name, "col", &[("Node.order", Value::I32(order as i32))]);
    }
    // Under the stack and a little to its right, and off for now.
    let place =
        [("Anchor.x", Value::F32(0.0)), ("Anchor.y", Value::F32(0.0)), ("Anchor.dx", Value::F32(70.0))];
    let far = bench.button("far", "", &place);
    bench.set(far, "Button.off", Value::Bool(true));
    bench.step();
    // A stack that runs down goes round, both ways; across it there is nothing.
    assert_eq!(walk(&mut bench, &[DOWN, DOWN, DOWN, UP, UP]), "a b c a c b");
    assert_eq!(walk(&mut bench, &[LEFT, RIGHT]), "b b b");
    // With a node below it the stack's end leads there and not round; that node is
    // further below `c` than beside it, so it is not to the right of anything.
    bench.set(far, "Button.off", Value::Bool(false));
    assert_eq!(walk(&mut bench, &[RIGHT, DOWN, RIGHT, DOWN]), "b b c c far");
    assert_eq!(walk(&mut bench, &[DOWN, LEFT, UP]), "far far far c");
    // A node that names its neighbour goes there, whatever lies that way; a name that
    // is no node's is no neighbour.
    bench.set(far, "Node.up", text("a"));
    bench.set(far, "Node.left", text("nobody"));
    assert_eq!(walk(&mut bench, &[DOWN, LEFT, UP, DOWN]), "c far far a b");
}

#[test]
fn the_focus_comes_back_to_a_screen_where_it_left_and_a_modal_node_opens_as_new() {
    let mut bench = bench(Theme::default());
    bench.ui.start_at("play");
    let screen = |bench: &mut Bench, name: &str, modal: bool, shown: bool| {
        bench.make(
            name,
            &["Node", "Anchor", "Stack"],
            &[
                ("Node.w", Value::F32(80.0)),
                ("Node.h", Value::F32(70.0)),
                ("Node.modal", Value::Bool(modal)),
                ("Node.shown", Value::Bool(shown)),
            ],
        )
    };
    let title = screen(&mut bench, "title", false, true);
    bench.button("options", "title", &[("Node.order", Value::I32(1))]);
    bench.button("play", "title", &[("Node.order", Value::I32(2))]);
    bench.button("credits", "title", &[("Node.order", Value::I32(3))]);
    let settings = screen(&mut bench, "settings", false, false);
    bench.button("music", "settings", &[]);
    let ask = screen(&mut bench, "ask", true, false);
    bench.button("no", "ask", &[("Node.order", Value::I32(1))]);
    bench.button("yes", "ask", &[("Node.order", Value::I32(2))]);
    // Laid out and not yet stepped, the node the project names has the focus.
    bench.settle();
    assert_eq!(bench.focus(), "play");
    let show = |bench: &mut Bench, node, shown: bool| bench.set(node, "Node.shown", Value::Bool(shown));

    // To the settings from CREDITS and back: the title has the focus where it left it.
    assert_eq!(walk(&mut bench, &[DOWN]), "play credits");
    show(&mut bench, title, false);
    show(&mut bench, settings, true);
    bench.settle();
    assert_eq!(bench.focus(), "music", "in the step a script showed it");
    show(&mut bench, settings, false);
    show(&mut bench, title, true);
    bench.settle();
    assert_eq!(bench.focus(), "credits");

    // A question over the title: it opens on its first node, and closed, the focus is
    // back on the node that opened it.
    show(&mut bench, ask, true);
    bench.settle();
    assert_eq!(walk(&mut bench, &[DOWN]), "no yes");
    show(&mut bench, ask, false);
    bench.settle();
    assert_eq!(bench.focus(), "credits");
    // Opened again it is new: not where it was left.
    show(&mut bench, ask, true);
    bench.settle();
    assert_eq!(bench.focus(), "no");
}

#[test]
fn a_script_names_the_node_that_has_the_focus_and_what_is_held_then_does_not_use_it() {
    let mut bench = bench(Theme::default());
    let menu = bench.make(
        "menu",
        &["Node", "Anchor", "Stack"],
        &[("Node.w", Value::F32(80.0)), ("Node.h", Value::F32(70.0)), ("Node.shown", Value::Bool(false))],
    );
    bench.button("a", "menu", &[("Node.order", Value::I32(1))]);
    let b = bench.button("b", "menu", &[("Node.order", Value::I32(2))]);
    let off = bench.button("c", "menu", &[("Node.order", Value::I32(3)), ("Button.off", Value::Bool(true))]);
    bench.step();
    assert_eq!(bench.focus(), "nothing");
    // The step a script shows the menu in, with accept held, and asks for `b`.
    bench.hold(ACCEPT, 1.0);
    bench.step();
    bench.set(menu, "Node.shown", Value::Bool(true));
    frost_core::ask_focus(&mut bench.world, b);
    bench.settle();
    assert_eq!(bench.focus(), "b");
    assert_eq!(bench.step(), [], "accept was not pressed for it");
    bench.hold(ACCEPT, 0.0);
    bench.step();
    assert_eq!(bench.tap(ACCEPT, 1.0), [sent("b", "b", None)]);
    // A node that cannot have it is not given it, and the asking does not wait.
    frost_core::ask_focus(&mut bench.world, off);
    bench.settle();
    bench.set(off, "Button.off", Value::Bool(false));
    bench.settle();
    assert_eq!(bench.focus(), "b");
}

#[test]
fn a_locked_node_takes_the_focus_and_says_so_when_it_is_asked_to_do_what_it_does() {
    let theme = Theme { normal: Some(1), focus: Some(2), pressed: Some(3), off: Some(4), locked: Some(5) };
    let mut bench = bench(theme);
    bench.make(
        "col",
        &["Node", "Anchor", "Stack"],
        &[("Node.w", Value::F32(80.0)), ("Node.h", Value::F32(70.0))],
    );
    let open = bench.button("open", "col", &[("Node.order", Value::I32(1))]);
    let shut =
        bench.button("shut", "col", &[("Node.order", Value::I32(2)), ("Node.locked", Value::Bool(true))]);
    let level = bench.make(
        "level",
        &["Node", "Slider", "Rect"],
        &[
            ("Node.parent", text("col")),
            ("Node.order", Value::I32(3)),
            ("Node.w", Value::F32(60.0)),
            ("Node.h", Value::F32(10.0)),
            ("Node.locked", Value::Bool(true)),
            ("Slider.value", Value::F32(0.5)),
            ("Slider.event", text("level")),
        ],
    );
    bench.step();
    let colours = |bench: &Bench| [open, shut, level].map(|node| bench.get(node, "Rect.color"));
    assert_eq!(colours(&bench), [2, 5, 5].map(Value::I32));
    // The focus goes onto it like any other, and accept is refused.
    assert_eq!(bench.tap(Y, -1.0), [sent("ui_moved", "shut", None)]);
    assert_eq!(colours(&bench), [1, 2, 5].map(Value::I32));
    assert_eq!(bench.tap(ACCEPT, 1.0), [sent("ui_locked", "shut", None)]);
    // The pointer is refused where it would have used it: as it lets go.
    let (x, y) = bench.at(shut);
    bench.point(x, y);
    bench.hold(PRESS, 1.0);
    assert_eq!(bench.step(), []);
    bench.hold(PRESS, 0.0);
    assert_eq!(bench.step(), [sent("ui_locked", "shut", None)]);
    // A locked slider does not move: not by a direction, not by the pointer.
    bench.tap(Y, -1.0);
    assert_eq!(bench.tap(X, 1.0), [sent("ui_locked", "level", None)]);
    let (x, y) = bench.at(level);
    bench.point(x + 20.0, y);
    bench.hold(PRESS, 1.0);
    assert_eq!(bench.step(), [sent("ui_locked", "level", None)]);
    assert_eq!(bench.step(), [], "said once for a press");
    bench.hold(PRESS, 0.0);
    bench.step();
    assert_eq!(bench.number(level, "Slider.value"), 0.5);
    // Unlocked, it is used.
    bench.set(shut, "Node.locked", Value::Bool(false));
    bench.tap(Y, 1.0);
    assert_eq!(bench.tap(ACCEPT, 1.0), [sent("shut", "shut", None)]);
}

#[test]
fn the_tree_says_what_is_off_what_is_locked_what_a_node_reads_and_which_modal_node_has_the_interface() {
    let mut bench = bench(Theme::default());
    bench.button("a", "", &[("Button.off", Value::Bool(true))]);
    let ask = bench.make("ask", &["Node", "Anchor"], &[("Node.modal", Value::Bool(true))]);
    bench.make(
        "b",
        &["Node", "Anchor", "Button", "Text"],
        &[("Node.parent", text("ask")), ("Node.locked", Value::Bool(true)), ("Text.text", text("BUY"))],
    );
    bench.make(
        "size",
        &["Node", "Anchor", "Choice"],
        &[("Node.parent", text("ask")), ("Choice.options", text("S|M")), ("Choice.label", text("words"))],
    );
    bench.make("words", &["Text"], &[]);
    bench.step();
    let tree = bench.ui.tree(&bench.world, PlayerId(0), &mut measure).unwrap();
    let read = |name: &str| {
        let branch = tree.iter().find(|branch| bench.world.name_of(branch.entity) == Some(name)).unwrap();
        (branch.off, branch.locked, branch.text.clone())
    };
    assert_eq!(read("a"), (true, false, None));
    assert_eq!(read("b"), (false, true, Some("BUY".to_owned())));
    assert_eq!(read("size"), (false, false, Some("S".to_owned())));
    assert_eq!(read("ask"), (false, false, None));
    assert_eq!(bench.ui.modal(&bench.world, PlayerId(0)), Some(ask));
    bench.set(ask, "Node.shown", Value::Bool(false));
    bench.ui.tree(&bench.world, PlayerId(0), &mut measure).unwrap();
    assert_eq!(bench.ui.modal(&bench.world, PlayerId(0)), None);
}
