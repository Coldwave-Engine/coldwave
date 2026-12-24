//! The interface on a bare world: no renderer, no scripts, only the components.

mod bench;

use bench::*;
use frost_core::{Entity, PlayerId, Value, World};
use frost_ui::{Controls, Theme, Ui, UiError, DIRECTIONS};

#[test]
fn the_reference_lists_every_field_and_every_direction() {
    let mut world = World::new();
    Ui::new(&mut world, (1.0, 1.0), Controls::default(), Theme::default()).unwrap();
    let mut declared = Vec::new();
    for component in world.components() {
        let schema = world.schema(component);
        // A line for what the component is, its field cell empty, then a line a field.
        declared.push(format!("`{}` | | | ", schema.name()));
        for field in schema.fields() {
            let (kind, default) = match &field.default {
                Value::F32(number) => ("number", number.to_string()),
                Value::F64(number) => ("number", number.to_string()),
                Value::I32(number) => ("whole number", number.to_string()),
                Value::U32(number) => ("whole number", number.to_string()),
                Value::Bool(flag) => ("true or false", flag.to_string()),
                Value::Str(text) => ("text", format!("`\"{text}\"`")),
            };
            declared.push(format!("`{}` | `{}` | {kind} | {default}", schema.name(), field.name));
        }
    }
    let cells = |line: &str| line.split('|').take(4).map(str::trim).collect::<Vec<_>>().join(" | ");
    let declared: Vec<String> = declared.iter().map(|line| cells(line)).collect();
    let table: Vec<String> = frost_ui::REFERENCE
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| cells(&line[1..]))
        .collect();
    assert_eq!(table, declared, "every field, with its type and default, in the order declared");
    for direction in DIRECTIONS {
        assert!(
            frost_ui::REFERENCE.contains(&format!("`\"{direction}\"`")),
            "{direction} is not in the reference"
        );
    }
}

#[test]
fn nodes_are_placed_by_anchors_stacks_and_grids_and_sized_where_they_are_drawn() {
    let mut bench = bench(Theme::default());
    let [menu, start, options, quit] = menu(&mut bench);
    // A node in nothing, anchored eight units in from the frame's top right corner.
    let corner = bench.make(
        "corner",
        &["Node", "Anchor"],
        &[
            ("Node.w", Value::F32(20.0)),
            ("Node.h", Value::F32(10.0)),
            ("Anchor.x", Value::F32(1.0)),
            ("Anchor.y", Value::F32(1.0)),
            ("Anchor.dx", Value::F32(-8.0)),
            ("Anchor.dy", Value::F32(-8.0)),
        ],
    );
    // A node with no anchor in a node with no stack stays where it was put.
    let loose =
        bench.make("loose", &["Node"], &[("Node.parent", text("corner")), ("Transform.x", Value::F32(7.0))]);
    bench.ui.settle(&mut bench.world, &mut measure).unwrap();

    assert_eq!(bench.at(menu), (160.0, 90.0), "the middle of the frame");
    // Down from the top edge at 140: 30 high each, 5 between, in the middle across.
    assert_eq!(
        [bench.at(start), bench.at(options), bench.at(quit)],
        [(160.0, 125.0), (160.0, 90.0), (160.0, 55.0)]
    );
    assert_eq!(bench.at(corner), (302.0, 167.0));
    assert_eq!(bench.at(loose), (7.0, 0.0));
    assert_eq!((bench.number(start, "Rect.w"), bench.number(start, "Rect.h")), (80.0, 30.0));

    // The other three directions, padded, and held to one side across.
    for (dir, places) in [
        ("up", [(154.0, 59.0), (154.0, 94.0), (154.0, 129.0)]),
        ("right", [(154.0, 59.0), (239.0, 59.0), (324.0, 59.0)]),
        ("left", [(166.0, 59.0), (81.0, 59.0), (-4.0, 59.0)]),
    ] {
        bench.set(menu, "Stack.dir", text(dir));
        bench.set(menu, "Stack.pad", Value::F32(4.0));
        bench.set(menu, "Stack.align", Value::F32(0.0));
        bench.ui.settle(&mut bench.world, &mut measure).unwrap();
        assert_eq!([bench.at(start), bench.at(options), bench.at(quit)], places, "{dir}");
    }
    // A node that is not shown takes no room, and is hidden.
    bench.set(menu, "Stack.dir", text("down"));
    bench.set(options, "Node.shown", Value::Bool(false));
    bench.ui.settle(&mut bench.world, &mut measure).unwrap();
    assert_eq!([bench.at(start).1, bench.at(quit).1], [121.0, 86.0]);
    assert_eq!([start, options, quit].map(|node| bench.seen(node)), [1.0, 0.0, 1.0]);

    // A grid of two columns: cells of 40 by 30 with 4 between, 8 in from the edges.
    let grid = bench.make(
        "grid",
        &["Node", "Anchor", "Grid"],
        &[
            ("Node.w", Value::F32(100.0)),
            ("Node.h", Value::F32(80.0)),
            ("Anchor.x", Value::F32(0.0)),
            ("Anchor.y", Value::F32(0.0)),
            ("Grid.row", Value::F32(30.0)),
            ("Grid.gap", Value::F32(4.0)),
            ("Grid.pad", Value::F32(8.0)),
        ],
    );
    let cells: Vec<Entity> = (0..3)
        .map(|at| bench.make(&format!("cell{at}"), &["Node"], &[("Node.parent", text("grid"))]))
        .collect();
    bench.ui.settle(&mut bench.world, &mut measure).unwrap();
    assert_eq!(bench.at(grid), (50.0, 40.0), "its bottom left corner on the frame's");
    assert_eq!(
        cells.iter().map(|cell| bench.at(*cell)).collect::<Vec<_>>(),
        [(28.0, 57.0), (72.0, 57.0), (28.0, 23.0)]
    );
}

#[test]
fn directions_move_the_focus_accept_uses_it_and_a_held_direction_counts_again() {
    let mut bench = bench(Theme {
        normal: Some(0x111111),
        focus: Some(0xffcc00),
        pressed: Some(0xffffff),
        off: Some(0x333333),
        locked: None,
    });
    let [_, start, options, quit] = menu(&mut bench);
    let colours = |bench: &Bench| [start, options, quit].map(|node| bench.get(node, "Rect.color"));
    let (plain, lit) = (Value::I32(0x111111), Value::I32(0xffcc00));

    // The first usable node takes the focus, and nobody is told: no person moved it.
    assert_eq!(bench.step(), []);
    assert_eq!(colours(&bench), [lit.clone(), plain.clone(), plain.clone()]);
    assert_eq!(bench.tap(Y, -1.0), [sent("ui_moved", "options", None)]);
    assert_eq!(colours(&bench), [plain.clone(), lit.clone(), plain.clone()]);

    // Accept uses it once however long it is held, and shows it pressed meanwhile.
    bench.hold(ACCEPT, 1.0);
    assert_eq!(bench.step(), [sent("options", "options", None)]);
    assert_eq!(bench.get(options, "Rect.color"), Value::I32(0xffffff));
    assert_eq!(bench.step(), []);
    bench.hold(ACCEPT, 0.0);
    assert_eq!(bench.tap(BACK, 1.0), [sent("ui_back", "options", None)]);

    // Held down: at once, again after 24 steps, then every 7, going round at the end.
    bench.hold(Y, -1.0);
    let moved: Vec<(usize, String)> =
        (0..40).flat_map(|step| bench.step().into_iter().map(move |(_, about, _)| (step, about))).collect();
    let expected = [(0, "quit"), (24, "start"), (31, "options"), (38, "quit")];
    assert_eq!(moved, expected.map(|(step, about)| (step, about.to_owned())));
    bench.hold(Y, 0.0);
    // Up from the bottom one; a button that is off is passed over and takes its colour.
    bench.set(options, "Button.off", Value::Bool(true));
    assert_eq!(bench.tap(Y, 1.0), [sent("ui_moved", "start", None)]);
    assert_eq!(colours(&bench), [lit, Value::I32(0x333333), plain]);
    // Sideways there is nothing: the focus stays.
    assert_eq!(bench.tap(X, 1.0), []);
}

#[test]
fn a_hidden_menu_uses_nothing_and_a_menu_shown_while_a_button_is_held_is_not_used_by_it() {
    let mut bench = bench(Theme::default());
    let [menu, start, ..] = menu(&mut bench);
    bench.set(menu, "Node.shown", Value::Bool(false));
    bench.step();
    let before = bench.world.checksum();
    assert_eq!(bench.tap(ACCEPT, 1.0), []);
    assert_eq!(bench.tap(Y, -1.0), []);
    assert_eq!(bench.seen(start), 0.0, "hidden with the menu it is in");
    assert_eq!(bench.world.checksum(), before, "nothing was kept: there was nothing to use");

    // Shown in a step in which accept is already down: that press is not the menu's.
    bench.hold(ACCEPT, 1.0);
    bench.step();
    bench.set(menu, "Node.shown", Value::Bool(true));
    assert_eq!(bench.step(), []);
    assert_eq!(bench.seen(start), 1.0);
    bench.hold(ACCEPT, 0.0);
    bench.step();
    assert_eq!(bench.tap(ACCEPT, 1.0), [sent("start", "start", None)]);

    // The same input over a copy of the world steps the same way: the focus is in it.
    let mut copy = bench.world.clone();
    bench.hold(Y, -1.0);
    bench.ui.step(&mut copy, &bench.input, &mut measure).unwrap();
    bench.step();
    assert_eq!(copy.checksum(), bench.world.checksum());
}

#[test]
fn a_slider_and_a_choice_are_moved_by_directions_and_show_their_values() {
    let mut bench = bench(Theme::default());
    let size = [("Node.w", Value::F32(100.0)), ("Node.h", Value::F32(10.0))];
    let volume = bench.make("volume", &["Node", "Slider", "Rect"], &size);
    for (field, value) in [("value", 0.5), ("max", 1.0), ("step", 0.25)] {
        bench.set(volume, &format!("Slider.{field}"), Value::F32(value));
    }
    bench.set(volume, "Slider.event", text("volume"));
    bench.set(volume, "Slider.fill", text("bar"));
    bench.set(volume, "Transform.x", Value::F32(100.0));
    bench.set(volume, "Transform.y", Value::F32(100.0));
    let bar = bench.make(
        "bar",
        &["Node", "Anchor", "Rect"],
        &[("Node.parent", text("volume")), ("Node.h", Value::F32(10.0)), ("Anchor.x", Value::F32(0.0))],
    );
    let quality = bench.make("quality", &["Node", "Choice", "Text"], &size);
    bench.set(quality, "Choice.options", text("Low|Medium|High"));
    bench.set(quality, "Choice.event", text("quality"));
    bench.set(quality, "Transform.x", Value::F32(100.0));
    bench.set(quality, "Transform.y", Value::F32(60.0));

    bench.ui.settle(&mut bench.world, &mut measure).unwrap();
    // Half full: the bar is half the slider's width, its left edge on the slider's.
    assert_eq!((bench.number(bar, "Rect.w"), bench.at(bar)), (50.0, (75.0, 100.0)));
    assert_eq!(bench.get(quality, "Text.text"), text("Low"));

    assert_eq!(bench.tap(X, 1.0), [sent("volume", "volume", Some(Value::F32(0.75)))]);
    assert_eq!(bench.number(bar, "Rect.w"), 75.0, "shown in the step it changed");
    bench.tap(X, 1.0);
    assert_eq!(bench.tap(X, 1.0), [], "it is at its end");
    assert_eq!(bench.number(volume, "Slider.value"), 1.0);
    assert_eq!(bench.tap(ACCEPT, 1.0), [], "accept does nothing to a slider");

    assert_eq!(bench.tap(Y, -1.0), [sent("ui_moved", "quality", None)]);
    assert_eq!(bench.tap(X, -1.0), [sent("quality", "quality", Some(Value::I32(2)))]);
    assert_eq!(bench.get(quality, "Text.text"), text("High"));
    assert_eq!(bench.tap(ACCEPT, 1.0), [sent("quality", "quality", Some(Value::I32(0)))]);
    // A script's own write is shown at the next step and sends nothing.
    bench.set(quality, "Choice.index", Value::I32(1));
    assert_eq!(bench.step(), []);
    assert_eq!(bench.get(quality, "Text.text"), text("Medium"));
}

#[test]
fn the_pointer_takes_the_focus_presses_buttons_and_drags_a_slider() {
    let mut bench = bench(Theme::default());
    let [_, start, _, quit] = menu(&mut bench);
    let slider = bench.make(
        "slider",
        &["Node", "Slider"],
        &[
            ("Node.w", Value::F32(100.0)),
            ("Node.h", Value::F32(10.0)),
            ("Node.focus", Value::Bool(false)),
            ("Slider.step", Value::F32(0.0)),
        ],
    );
    bench.set(slider, "Transform.x", Value::F32(60.0));
    bench.set(slider, "Transform.y", Value::F32(20.0));
    bench.step();

    // Onto the bottom button: it takes the focus. Resting there says nothing more.
    let (x, y) = bench.at(quit);
    bench.point(x + 30.0, y - 10.0);
    assert_eq!(bench.step(), [sent("ui_moved", "quit", None)]);
    assert_eq!(bench.step(), []);
    // A press takes hold of it, and letting go on it uses it, once.
    bench.hold(PRESS, 1.0);
    assert_eq!(bench.step(), []);
    assert_eq!(bench.step(), []);
    bench.hold(PRESS, 0.0);
    assert_eq!(bench.step(), [sent("quit", "quit", None)]);
    assert_eq!(bench.step(), []);
    // Slid off before it is let go, it is not used; slid back on, it is.
    bench.hold(PRESS, 1.0);
    bench.step();
    bench.point(x + 30.0, y + 60.0);
    bench.step();
    bench.hold(PRESS, 0.0);
    assert_eq!(bench.step(), [], "let go off the button");
    bench.point(x + 30.0, y - 10.0);
    bench.hold(PRESS, 1.0);
    bench.step();
    bench.point(x + 500.0, y);
    bench.step();
    bench.point(x, y);
    bench.step();
    bench.hold(PRESS, 0.0);
    assert_eq!(bench.step(), [sent("quit", "quit", None)], "off and back on");
    // A press that began elsewhere and is let go on it does not use it.
    bench.point(5.0, 175.0);
    bench.hold(PRESS, 1.0);
    bench.step();
    bench.point(x, y);
    bench.step();
    bench.hold(PRESS, 0.0);
    assert_eq!(bench.step(), []);
    // Keys go on from where the pointer left the focus.
    assert_eq!(bench.tap(Y, 1.0), [sent("ui_moved", "options", None)]);

    // A slider that keys cannot reach is still the pointer's: pressed at a quarter of
    // its length, dragged past its end, and let go.
    bench.point(35.0, 20.0);
    assert_eq!(bench.step(), [], "the focus stays where it was");
    bench.hold(PRESS, 1.0);
    bench.step();
    assert_eq!(bench.number(slider, "Slider.value"), 0.25);
    bench.point(500.0, 90.0);
    bench.step();
    assert_eq!(bench.number(slider, "Slider.value"), 1.0, "it follows the pointer off itself");
    bench.hold(PRESS, 0.0);
    bench.point(10.0, 20.0);
    bench.step();
    assert_eq!(bench.number(slider, "Slider.value"), 1.0, "let go");

    // An entity that is not on the screen is not found by the pointer.
    let screen = bench.id("Screen");
    bench.world.remove(start, screen);
    let (x, y) = bench.at(start);
    bench.point(x, y);
    bench.hold(PRESS, 1.0);
    assert_eq!(bench.step(), []);
}

#[test]
fn a_toggle_switches_a_bar_fills_and_an_anchor_stretches_no_smaller_than_the_least_size() {
    let mut bench = bench(Theme::default());
    let toggle = bench.make(
        "sound",
        &["Node", "Toggle"],
        &[("Toggle.event", text("sound")), ("Toggle.mark", text("tick")), ("Toggle.on", Value::Bool(true))],
    );
    let tick = bench.make("tick", &["Node", "Rect", "Opacity"], &[("Node.parent", text("sound"))]);
    let bar = bench.make(
        "health",
        &["Node", "Bar", "Anchor"],
        &[
            ("Node.h", Value::F32(8.0)),
            ("Node.min_w", Value::F32(300.0)),
            ("Anchor.stretch_x", Value::Bool(true)),
            ("Anchor.dx", Value::F32(20.0)),
            ("Anchor.y", Value::F32(1.0)),
            ("Bar.max", Value::F32(50.0)),
            ("Bar.value", Value::F32(25.0)),
            ("Bar.fill", text("health_fill")),
        ],
    );
    let fill = bench.make("health_fill", &["Node", "Rect"], &[("Node.parent", text("health"))]);
    let back = bench.make(
        "backdrop",
        &["Node", "Anchor", "Rect"],
        &[("Anchor.stretch_x", Value::Bool(true)), ("Anchor.stretch_y", Value::Bool(true))],
    );
    bench.ui.settle(&mut bench.world, &mut measure).unwrap();
    assert_eq!((bench.number(back, "Rect.w"), bench.number(back, "Rect.h")), (320.0, 180.0));
    assert_eq!(bench.at(back), (160.0, 90.0));
    // 320 less 20 at each side is 280, and the bar is never under 300.
    assert_eq!(bench.at(bar), (160.0, 176.0));
    assert_eq!(bench.number(fill, "Node.w"), 150.0, "half full");
    bench.set(bar, "Node.min_w", Value::F32(0.0));
    bench.set(bar, "Bar.value", Value::F32(50.0));
    bench.step();
    assert_eq!(bench.number(fill, "Node.w"), 280.0, "full, at the stretched width");
    assert_eq!(bench.seen(tick), 1.0);

    // Accept switches the toggle, and its mark goes with it.
    assert_eq!(bench.tap(ACCEPT, 1.0), [sent("sound", "sound", Some(Value::Bool(false)))]);
    assert_eq!(bench.get(toggle, "Toggle.on"), Value::Bool(false));
    assert_eq!(bench.seen(tick), 0.0);
    assert_eq!(bench.tap(ACCEPT, 1.0), [sent("sound", "sound", Some(Value::Bool(true)))]);
    assert_eq!(bench.seen(tick), 1.0);

    // What the tree says of all this, with no picture.
    let tree = bench.ui.tree(&bench.world, PlayerId(0), &mut measure).unwrap();
    let of = |entity| tree.iter().find(|branch| branch.entity == entity).unwrap();
    assert_eq!(tree.len(), 5);
    assert_eq!(
        (of(toggle).kind, &of(toggle).value, of(toggle).focused),
        ("toggle", &Some(Value::Bool(true)), true)
    );
    assert_eq!((of(bar).kind, &of(bar).value, of(bar).size), ("bar", &Some(Value::F32(50.0)), (280.0, 8.0)));
    assert_eq!((of(fill).kind, of(fill).parent, of(fill).focused), ("box", Some(bar), false));
    assert_eq!((of(back).at, of(back).size, of(back).shown), ((160.0, 90.0), (320.0, 180.0), true));
}

#[test]
fn a_modal_node_keeps_the_interface_and_back_sends_what_the_nearest_node_names() {
    let mut bench = bench(Theme::default());
    let [menu, ..] = menu(&mut bench);
    bench.ui.start_at("options");
    bench.step();
    // The project's start node, not the highest; and with no node naming a way back,
    // the engine's own event.
    assert_eq!(bench.tap(ACCEPT, 1.0), [sent("options", "options", None)]);
    assert_eq!(bench.tap(BACK, 1.0), [sent("ui_back", "options", None)]);
    bench.set(menu, "Node.back", text("leave"));
    assert_eq!(bench.tap(BACK, 1.0), [sent("leave", "menu", None)]);

    // A pause menu over it: only what is in it can be used.
    let pause = bench.make(
        "pause",
        &["Node", "Anchor", "Stack", "Opacity"],
        &[
            ("Node.w", Value::F32(60.0)),
            ("Node.h", Value::F32(40.0)),
            ("Node.modal", Value::Bool(true)),
            ("Node.back", text("resume")),
            ("Anchor.y", Value::F32(0.0)),
        ],
    );
    let resume = bench.make(
        "resume",
        &["Node", "Button", "Rect", "Opacity"],
        &[
            ("Node.parent", text("pause")),
            ("Node.w", Value::F32(50.0)),
            ("Node.h", Value::F32(30.0)),
            ("Button.event", text("resume")),
        ],
    );
    assert_eq!(bench.step(), []);
    assert_eq!(bench.tap(Y, 1.0), [], "nowhere to go: the buttons behind are not reached");
    assert_eq!(bench.tap(ACCEPT, 1.0), [sent("resume", "resume", None)]);
    assert_eq!(bench.tap(BACK, 1.0), [sent("resume", "pause", None)]);
    // The pointer on a button behind it: not used, and the press is still the interface's.
    let (x, y) = bench.at(bench.world.named("start").unwrap());
    bench.point(x, y);
    bench.hold(PRESS, 1.0);
    assert_eq!(bench.step(), []);
    assert_eq!(bench.ui.step(&mut bench.world, &bench.input, &mut measure).unwrap(), 1);
    bench.hold(PRESS, 0.0);
    bench.step();

    // Hidden again, the focus starts over where the project says.
    bench.set(pause, "Node.shown", Value::Bool(false));
    bench.step();
    assert_eq!(bench.seen(resume), 0.0);
    assert_eq!(bench.tap(ACCEPT, 1.0), [sent("options", "options", None)]);
}

#[test]
fn a_press_that_begins_on_a_node_is_the_interface_s_until_it_is_let_go() {
    let mut bench = bench(Theme::default());
    // A panel nobody uses, in the middle of the frame, and nothing else.
    let panel = bench.make(
        "panel",
        &["Node", "Anchor", "Rect"],
        &[("Node.w", Value::F32(100.0)), ("Node.h", Value::F32(50.0))],
    );
    let label = bench.make("label", &["Node", "Text"], &[]);
    bench.set(label, "Transform.x", Value::F32(20.0));
    bench.set(label, "Transform.y", Value::F32(20.0));
    let step = |bench: &mut Bench| bench.ui.step(&mut bench.world, &bench.input, &mut measure).unwrap();
    assert_eq!(step(&mut bench), 0);
    let before = bench.world.checksum();
    assert_eq!(step(&mut bench), 0);
    assert_eq!(bench.world.checksum(), before, "an interface nobody uses keeps nothing");

    // Off every box, the press is the game's: on bare frame, and on a node with no size.
    bench.hold(PRESS, 1.0);
    assert_eq!(step(&mut bench), 0);
    bench.point(20.0, 20.0);
    assert_eq!(step(&mut bench), 0);
    // Dragged onto the panel it is still the game's: it did not begin there.
    bench.point(160.0, 90.0);
    assert_eq!(step(&mut bench), 0);
    bench.hold(PRESS, 0.0);
    assert_eq!(step(&mut bench), 0);

    // Begun on the panel it is the interface's, off the panel too, until it is let go.
    bench.hold(PRESS, 1.0);
    assert_eq!(step(&mut bench), 1);
    bench.point(10.0, 10.0);
    assert_eq!(step(&mut bench), 1);
    bench.hold(PRESS, 0.0);
    assert_eq!(step(&mut bench), 0);
    bench.hold(PRESS, 1.0);
    assert_eq!(step(&mut bench), 0, "a new press, off the panel");
    bench.hold(PRESS, 0.0);
    step(&mut bench);

    // A hidden panel takes nothing.
    bench.set(panel, "Node.shown", Value::Bool(false));
    bench.point(160.0, 90.0);
    bench.hold(PRESS, 1.0);
    assert_eq!(step(&mut bench), 0);
}

#[test]
fn what_is_wrong_with_a_tree_stops_the_step_and_says_what_to_do() {
    let wrong = |build: &dyn Fn(&mut Bench)| -> UiError {
        let mut bench = bench(Theme::default());
        build(&mut bench);
        bench.ui.step(&mut bench.world, &bench.input, &mut measure).unwrap_err()
    };
    let orphan = wrong(&|bench| {
        bench.make("a", &["Node"], &[("Node.parent", text("nobody"))]);
    });
    assert_eq!(orphan.to_string(), "E1301: the `Node` of `a` has the parent \"nobody\", and no entity has that name. Name an entity that has a `Node`, or leave `parent` empty for a node that is in nothing.");
    let plain = wrong(&|bench| {
        bench.make("box", &[], &[]);
        bench.make("a", &["Node"], &[("Node.parent", text("box"))]);
    });
    assert!(plain
        .to_string()
        .starts_with("E1301: the `Node` of `a` has the parent \"box\", which has no `Node`"));
    let circle = wrong(&|bench| {
        bench.make("a", &["Node"], &[("Node.parent", text("b"))]);
        bench.make("b", &["Node"], &[("Node.parent", text("a"))]);
    });
    assert_eq!(circle.code(), "E1302");
    let sideways = wrong(&|bench| {
        bench.make("a", &["Node", "Stack"], &[("Stack.dir", text("across"))]);
        bench.make("b", &["Node"], &[("Node.parent", text("a"))]);
    });
    assert_eq!(sideways.to_string(), "E1304: the `Stack` of `a` has the direction \"across\", which is not one. The directions: down, up, right, left.");
    let empty = wrong(&|bench| {
        bench.make("a", &["Node", "Slider"], &[("Slider.fill", text("bar"))]);
    });
    assert_eq!(empty.to_string(), "E1305: the `Slider.fill` of `a` names \"bar\", and no entity with a `Node` has that name. Name one that has, or leave `Slider.fill` empty.");
    let wordless = wrong(&|bench| {
        bench.make("words", &["Node"], &[]);
        bench.make("a", &["Node", "Choice"], &[("Choice.label", text("words"))]);
    });
    assert_eq!((wordless.code(), wordless.to_string().contains("with a `Text`")), ("E1305", true));

    // A hidden node that draws nothing needs nothing to hide it.
    let mut bench = bench(Theme::default());
    bench.make("a", &["Node"], &[("Node.shown", Value::Bool(false))]);
    assert_eq!(bench.step(), []);
}

#[test]
fn an_anchor_keeps_to_the_frame_s_safe_part_unless_it_bleeds() {
    let mut bench = bench(Theme::default());
    let corner = |bench: &mut Bench, name: &str, bleed: bool| {
        bench.make(
            name,
            &["Node", "Anchor"],
            &[
                ("Node.w", Value::F32(20.0)),
                ("Node.h", Value::F32(10.0)),
                ("Anchor.x", Value::F32(0.0)),
                ("Anchor.y", Value::F32(1.0)),
                ("Anchor.dx", Value::F32(8.0)),
                ("Anchor.dy", Value::F32(-8.0)),
                ("Anchor.bleed", Value::Bool(bleed)),
            ],
        )
    };
    let plate = corner(&mut bench, "plate", false);
    let glass = corner(&mut bench, "glass", true);
    bench.settle();
    assert_eq!(bench.at(plate), (18.0, 167.0), "no insets: eight units in from the top left");
    // An island 30 units in from the left and a bar 12 down from the top of a 320 by 180 frame.
    bench.ui.set_safe([30.0, 30.0, 12.0, 6.0]);
    bench.settle();
    assert_eq!(bench.at(plate), (48.0, 155.0), "eight units in from the safe part's corner");
    assert_eq!(bench.at(glass), (18.0, 167.0), "a backdrop's keeps to the whole frame");
    // A stretched one stretches across the safe part only.
    let bar = bench.make(
        "bar",
        &["Node", "Anchor"],
        &[
            ("Node.h", Value::F32(4.0)),
            ("Anchor.stretch_x", Value::Bool(true)),
            ("Anchor.y", Value::F32(0.0)),
        ],
    );
    bench.settle();
    let _ = bar;
    assert_eq!(bench.boxed("bar")[..3], [30.0, 6.0, 260.0], "320 less 30 at each side, on the bar's top");
}

/// A button under a `Mask` (by `Parent`) is pressed only where the mask shows it: inside a
/// mask that is a node, its box as laid out; inside one that is not, on the screen, its
/// `Rect`'s box. Where the renderer draws none of it, the pointer finds none of it.
#[test]
fn a_button_under_a_mask_is_pressed_only_inside_the_mask() {
    let mut bench = bench(Theme::default());
    bench.world.declare(frost_core::parent_schema()).unwrap();
    bench.world.declare(frost_core::Schema::new("Mask")).unwrap();
    // A view of 60 by 20 at (100, 100), a mask, and a button of 60 by 20 under it at (130,
    // 100): its right half is outside the view.
    let fields = [("Node.w", Value::F32(60.0)), ("Node.h", Value::F32(20.0))];
    let view = bench.make("view", &["Node", "Mask"], &fields);
    bench.set(view, "Transform.x", Value::F32(100.0));
    bench.set(view, "Transform.y", Value::F32(100.0));
    let mut fields = fields.to_vec();
    fields.push(("Button.event", text("go")));
    fields.push(("Parent.of", text("view")));
    let go = bench.make("go", &["Node", "Rect", "Button", "Parent"], &fields);
    bench.set(go, "Transform.x", Value::F32(130.0));
    bench.set(go, "Transform.y", Value::F32(100.0));
    bench.step();
    let press = |bench: &mut Bench, x: f32| {
        bench.point(x, 100.0);
        bench.step();
        let mut sent = bench.tap(PRESS, 1.0);
        sent.retain(|(name, ..)| name == "go");
        !sent.is_empty()
    };
    assert!(!press(&mut bench, 150.0), "the button's half outside the view");
    assert!(press(&mut bench, 120.0), "its half inside");
    // A mask that is not a node: a rectangle on the screen, 20 wide about x = 145.
    let mask = bench.id("Mask");
    bench.world.remove(view, mask);
    let pane =
        bench.make("pane", &["Rect", "Mask"], &[("Rect.w", Value::F32(20.0)), ("Rect.h", Value::F32(40.0))]);
    bench.set(pane, "Transform.x", Value::F32(145.0));
    bench.set(pane, "Transform.y", Value::F32(100.0));
    bench.set(go, "Parent.of", text("pane"));
    assert!(press(&mut bench, 150.0), "inside the pane");
    assert!(!press(&mut bench, 120.0), "outside it");
}

#[test]
fn a_node_anchored_to_a_thing_follows_where_the_camera_shows_it() {
    let mut bench = bench(Theme::default());
    let camera =
        bench.world.declare(frost_core::Schema::new("Camera").field("zoom", Value::F32(1.0))).unwrap();
    let transform = bench.world.component("Transform").unwrap();
    // A thing of the world: no `Screen`.
    let hero = bench.world.spawn();
    bench.world.name(hero, "hero").unwrap();
    bench.world.insert(hero, transform).unwrap();
    let place = |bench: &mut Bench, thing: Entity, x: f32, y: f32| {
        bench.world.set(thing, transform, "x", Value::F32(x)).unwrap();
        bench.world.set(thing, transform, "y", Value::F32(y)).unwrap();
    };
    place(&mut bench, hero, 100.0, 50.0);
    let tag = bench.make(
        "tag",
        &["Node", "Anchor"],
        &[
            ("Node.w", Value::F32(20.0)),
            ("Node.h", Value::F32(10.0)),
            ("Anchor.y", Value::F32(0.0)),
            ("Anchor.dy", Value::F32(4.0)),
            ("Anchor.to", text("hero")),
        ],
    );
    bench.ui.settle(&mut bench.world, &mut measure).unwrap();
    // Its bottom edge four units over the hero: no camera, so the world is the frame.
    assert_eq!(bench.at(tag), (100.0, 59.0));
    // The hero moves and nothing of the interface is written: the tag follows at the step.
    place(&mut bench, hero, 120.0, 50.0);
    let input = bench.input.clone();
    bench.ui.step(&mut bench.world, &input, &mut measure).unwrap();
    assert_eq!(bench.at(tag), (120.0, 59.0));
    // A camera at (60, 40) zoomed twice: the hero is drawn at (280, 110) on the frame.
    let eye = bench.world.spawn();
    bench.world.insert(eye, transform).unwrap();
    bench.world.insert(eye, camera).unwrap();
    bench.world.set(eye, camera, "zoom", Value::F32(2.0)).unwrap();
    place(&mut bench, eye, 60.0, 40.0);
    bench.ui.step(&mut bench.world, &input, &mut measure).unwrap();
    assert_eq!(bench.at(tag), (280.0, 119.0));
    // The world's frame twice the interface's (`[ui] fit`): seen there, in its units.
    bench.ui.set_world_frame((640.0, 360.0));
    bench.ui.step(&mut bench.world, &input, &mut measure).unwrap();
    assert_eq!(bench.at(tag), (220.0, 109.0), "(320 + 60 * 2) / 2 across, (180 + 10 * 2) / 2 + 4 + 5 up");
    assert_eq!(bench.seen(tag), 1.0);
    // The hero gone: the tag is not shown, and is again when another hero comes.
    bench.world.despawn(hero);
    bench.ui.step(&mut bench.world, &input, &mut measure).unwrap();
    assert_eq!(bench.seen(tag), 0.0);
    let again = bench.world.spawn();
    bench.world.name(again, "hero").unwrap();
    bench.world.insert(again, transform).unwrap();
    place(&mut bench, again, 60.0, 40.0);
    bench.ui.step(&mut bench.world, &input, &mut measure).unwrap();
    assert_eq!((bench.seen(tag), bench.at(tag)), (1.0, (160.0, 99.0)));
    // In a panel that is hidden it is hidden too, wherever its thing is seen.
    let panel = bench.make("panel", &["Node"], &[("Node.w", Value::F32(50.0)), ("Node.h", Value::F32(50.0))]);
    bench.set(tag, "Node.parent", text("panel"));
    bench.set(panel, "Node.shown", Value::Bool(false));
    bench.ui.step(&mut bench.world, &input, &mut measure).unwrap();
    assert_eq!(bench.seen(tag), 0.0, "a hidden panel hides what is anchored in it");
}
