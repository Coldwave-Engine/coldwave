//! The interface on a screen that shows more than the frame (`Ui::widen`): drawn at that
//! screen's edges, pressed where it is drawn, and the world the same as with none.
mod bench;

use bench::{bench, measure, Bench, PRESS};
use frost_core::{Entity, PlayerId, Value};
use frost_ui::{Beyond, Theme};

/// Twenty units more at the left, forty at the right, the last ten of them a notch's.
const SCREEN: Beyond = Beyond { safe: [20.0, 30.0, 0.0, 0.0], whole: [20.0, 40.0, 0.0, 0.0] };

/// Where a node is drawn on the screen: its middle and its width and height.
fn drawn(bench: &mut Bench, node: Entity) -> [f32; 4] {
    let sum = bench.world.checksum();
    let ids = ["Transform.x", "Transform.y", "Rect.w", "Rect.h"].map(|path| {
        let (part, field) = path.split_once('.').unwrap();
        bench.world.field(bench.world.component(part).unwrap(), field).unwrap()
    });
    bench.ui.widen(&bench.world, &mut measure).unwrap();
    let elsewhere = bench.ui.elsewhere().unwrap();
    let drawn = bench.world.drawn_elsewhere(elsewhere, |world| {
        ids.map(|field| match world.value(node, field) {
            Some(Value::F32(number)) => number,
            _ => f32::NAN,
        })
    });
    assert_eq!(bench.world.checksum(), sum, "the world is as it was");
    drawn
}

fn number(n: f32) -> Value {
    Value::F32(n)
}

/// A node `w` by `h` anchored at `x`, `y`, and what else it says.
fn node(
    bench: &mut Bench,
    name: &str,
    [w, h, x, y]: [f32; 4],
    parts: &[&str],
    more: &[(&str, Value)],
) -> Entity {
    let parts: Vec<&str> = ["Rect", "Node", "Anchor"].iter().chain(parts).copied().collect();
    let own = [("Node.w", w), ("Node.h", h), ("Anchor.x", x), ("Anchor.y", y)];
    let fields: Vec<_> =
        own.map(|(path, n)| (path, number(n))).into_iter().chain(more.iter().cloned()).collect();
    bench.make(name, &parts, &fields)
}

/// The player points at `at` on the screen and presses or not, and a step runs, whose events
/// it answers. `held` is what the press began on.
fn point(bench: &mut Bench, at: (f32, f32), press: bool, held: &mut Option<Option<Entity>>) -> Vec<String> {
    bench.ui.widen(&bench.world, &mut measure).unwrap();
    let at = (at.0 / 160.0 - 1.0, at.1 / 90.0 - 1.0);
    let ((x, y), on) = bench.ui.taken_back(&bench.world, PlayerId(0), at, *held);
    *held = press.then_some(held.unwrap_or(on));
    bench.hold(5, x);
    bench.hold(6, y);
    bench.hold(PRESS, f32::from(u8::from(press)));
    bench.step().into_iter().map(|(name, ..)| name).collect()
}

/// A press at `at`, let go of there: the events of the buttons it used.
fn click(bench: &mut Bench, at: (f32, f32)) -> Vec<String> {
    let mut held = None;
    let sent = [false, true, false].map(|press| point(bench, at, press, &mut held));
    sent.concat().into_iter().filter(|name| name != frost_ui::MOVED).collect()
}

#[test]
fn nodes_are_drawn_at_the_screen_s_edges_and_a_backdrop_over_all_of_it() {
    let mut bench = bench(Theme::default());
    let yes = Value::Bool(true);
    let left = node(&mut bench, "left", [40.0, 20.0, 0.0, 1.0], &[], &[("Anchor.dx", number(5.0))]);
    let right = node(&mut bench, "right", [40.0, 20.0, 1.0, 0.0], &[], &[]);
    let middle = node(&mut bench, "middle", [40.0, 20.0, 0.5, 0.5], &[], &[]);
    let whole = [("Anchor.stretch_x", yes.clone()), ("Anchor.bleed", yes.clone())];
    let back = node(&mut bench, "back", [0.0, 180.0, 0.5, 0.5], &[], &whole);
    let bar = node(
        &mut bench,
        "bar",
        [0.0, 10.0, 0.5, 0.2],
        &["Bar"],
        &[
            ("Anchor.stretch_x", yes),
            ("Bar.value", number(0.25)),
            ("Bar.fill", Value::Str("fill".to_owned())),
        ],
    );
    let inside = [("Node.parent", Value::Str("bar".to_owned())), ("Anchor.dx", number(5.0))];
    let fill = node(&mut bench, "fill", [0.0, 6.0, 0.0, 0.5], &[], &inside);
    bench.step();
    bench.ui.widen(&bench.world, &mut measure).unwrap();
    assert!(bench.ui.elsewhere().is_none(), "the frame's own shape");
    let nodes = [left, right, middle, back, bar, fill];
    let plain = nodes.map(|node| bench.at(node));
    bench.ui.set_beyond(Some(SCREEN));
    assert_eq!(drawn(&mut bench, left), [5.0, 170.0, 40.0, 20.0], "20 further left");
    assert_eq!(drawn(&mut bench, right), [330.0, 10.0, 40.0, 20.0], "30 further right, clear of the notch");
    assert_eq!(drawn(&mut bench, middle), [165.0, 90.0, 40.0, 20.0], "in the middle of the safe part");
    assert_eq!(drawn(&mut bench, back), [170.0, 90.0, 380.0, 180.0], "from edge to edge");
    // A quarter of what the bar has room for, there as here.
    assert_eq!(bench.number(fill, "Rect.w"), 0.25 * 310.0);
    assert_eq!(drawn(&mut bench, bar), [165.0, 39.0, 370.0, 10.0]);
    assert_eq!(drawn(&mut bench, fill), [-15.0 + 45.0, 39.0, 0.25 * 360.0, 6.0]);
    assert_eq!(nodes.map(|node| bench.at(node)), plain);
    // What changes in a step is drawn changed.
    bench.set(bar, "Bar.value", number(0.5));
    bench.set(left, "Anchor.dx", number(15.0));
    bench.step();
    assert_eq!(drawn(&mut bench, fill), [-15.0 + 90.0, 39.0, 0.5 * 360.0, 6.0]);
    assert_eq!(drawn(&mut bench, left), [15.0, 170.0, 40.0, 20.0]);
    // Still, it is no write from picture to picture.
    bench.step();
    drawn(&mut bench, left);
    let mark = bench.world.mark();
    bench.step();
    drawn(&mut bench, left);
    assert_eq!(bench.world.written_since(bench.id("Transform"), mark).count(), 0);
}

#[test]
fn a_press_is_of_the_node_drawn_there() {
    let mut bench = bench(Theme::default());
    let event = |name: &str| [("Button.event", Value::Str(name.to_owned()))];
    node(&mut bench, "fire", [40.0, 40.0, 1.0, 0.0], &["Button"], &event("fire"));
    node(&mut bench, "menu", [40.0, 40.0, 0.0, 1.0], &["Button"], &event("menu"));
    bench.ui.set_beyond(Some(SCREEN));
    bench.step();
    // Beside the frame, where it is drawn: `fire` is 310 to 350 across there, 280 to 320 here.
    assert_eq!(click(&mut bench, (345.0, 20.0)), ["fire"]);
    assert_eq!(click(&mut bench, (-18.0, 178.0)), ["menu"]);
    // Where they stand in the frame and nothing is drawn: a press on neither.
    assert!(click(&mut bench, (290.0, 20.0)).is_empty());
    assert!(click(&mut bench, (30.0, 178.0)).is_empty());
    // Beside the frame on nothing, the frame's nearest point on `fire`.
    assert!(click(&mut bench, (355.0, 20.0)).is_empty());
}

#[test]
fn a_slider_that_grew_is_dragged_by_its_own_share_and_keeps_the_press() {
    let mut bench = bench(Theme::default());
    let grows = [("Anchor.stretch_x", Value::Bool(true)), ("Slider.step", number(0.0))];
    let slider = node(&mut bench, "slider", [0.0, 20.0, 0.5, 0.5], &["Slider"], &grows);
    // Another in the way of a hand that drags it, a little higher.
    node(&mut bench, "over", [60.0, 20.0, 0.5, 0.7], &["Button"], &[]);
    bench.ui.set_beyond(Some(SCREEN));
    bench.step();
    let value = |bench: &Bench| bench.number(slider, "Slider.value");
    let mut held = None;
    // It is drawn from -20 to 350: seven tenths along, in the frame or not.
    for (share, at) in [(0.7, 239.0), (0.99, 346.3), (0.02, -12.6)] {
        point(&mut bench, (at, 90.0), false, &mut held);
        point(&mut bench, (at, 90.0), true, &mut held);
        assert!((value(&bench) - share).abs() < 1e-3, "{share}: {}", value(&bench));
        point(&mut bench, (at, 90.0), false, &mut held);
    }
    // Pressed at its left end and dragged over the other button and off its right end.
    for (share, at) in [(0.02, (-12.6, 90.0)), (0.5, (165.0, 126.0)), (1.0, (600.0, 150.0))] {
        point(&mut bench, at, true, &mut held);
        assert!((value(&bench) - share).abs() < 1e-3, "{share}: {}", value(&bench));
    }
}

#[test]
fn a_view_shows_on_the_screen_what_it_shows_in_the_frame() {
    let mut bench = bench(Theme::default());
    let grows = [("Anchor.stretch_y", Value::Bool(true))];
    let list = node(&mut bench, "list", [100.0, 0.0, 0.0, 0.5], &["Scroll", "Stack"], &grows);
    for name in ["one", "two", "three"] {
        let fields = [
            ("Node.w", number(100.0)),
            ("Node.h", number(90.0)),
            ("Node.parent", Value::Str("list".to_owned())),
            ("Button.event", Value::Str(name.to_owned())),
        ];
        bench.make(name, &["Rect", "Node", "Button"], &fields);
    }
    let sides = [0.0, 0.0, 45.0, 45.0];
    bench.ui.set_beyond(Some(Beyond { safe: sides, whole: sides }));
    bench.step();
    assert_eq!(drawn(&mut bench, list), [50.0, 90.0, 100.0, 180.0], "two rows, as in the frame");
    assert_eq!(click(&mut bench, (50.0, 100.0)), ["one"]);
    assert_eq!(click(&mut bench, (50.0, 10.0)), ["two"]);
    assert!(click(&mut bench, (50.0, -30.0)).is_empty(), "no third one there");
}
