//! Flint's screens fit: the title, the pause, the end in both its outcomes and the banners,
//! each with the longest strings the game can write there, laid out at the size a page
//! embeds it (1280 by 720), at a narrow window (960 by 540) and at 4:3 (720 by 540). Every
//! text's box (`ui.tree`, the interface's own layout, not pixels) stays inside its panel,
//! and every panel and banner inside the frame; the panel's content is centred across it;
//! and under a panel the HUD is hidden.

mod common;

use std::fs;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn flint() -> std::path::PathBuf {
    common::fixtures().join("../flint")
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

fn set(server: &mut Server, entity: &str, component: &str, field: &str, value: Value) {
    call(
        server,
        "world.set",
        json!({"entity": entity, "component": component, "field": field, "value": value}),
    );
}

/// A node's box as `ui.tree` lays it out: its middle and its size, in the interface's units.
#[derive(Debug, Clone, Copy)]
struct Boxed {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Boxed {
    fn inside(&self, outer: &Boxed, pad: f64) -> bool {
        self.x - self.w / 2.0 >= outer.x - outer.w / 2.0 + pad - 0.01
            && self.x + self.w / 2.0 <= outer.x + outer.w / 2.0 - pad + 0.01
            && self.y - self.h / 2.0 >= outer.y - outer.h / 2.0 + pad - 0.01
            && self.y + self.h / 2.0 <= outer.y + outer.h / 2.0 - pad + 0.01
    }
}

fn tree(server: &mut Server) -> Vec<Value> {
    call(server, "ui.tree", json!({}))["nodes"].as_array().unwrap().clone()
}

fn boxed(nodes: &[Value], name: &str) -> (Boxed, bool) {
    let node = nodes.iter().find(|node| node["name"] == name).unwrap_or_else(|| panic!("no node {name}"));
    let n = |key: &str| node[key].as_f64().unwrap();
    (Boxed { x: n("x"), y: n("y"), w: n("w"), h: n("h") }, node["shown"] == json!(true))
}

/// The screen as it stands: every shown text of the panel inside the panel less its
/// padding, the panel and the banner inside the frame, the content centred across the
/// panel, and the HUD hidden while the panel is shown.
fn fits(server: &mut Server, frame: (f64, f64), what: &str) {
    let nodes = tree(server);
    let whole = Boxed { x: frame.0 / 2.0, y: frame.1 / 2.0, w: frame.0, h: frame.1 };
    let (panel, shown) = boxed(&nodes, "panel");
    if shown {
        assert!(panel.inside(&whole, 0.0), "{what}: the panel {panel:?} leaves the frame {frame:?}");
        for part in ["panel_title", "panel_line", "panel_go", "panel_keys"] {
            let (inner, shown) = boxed(&nodes, part);
            if !shown {
                continue;
            }
            assert!(inner.inside(&panel, 26.0), "{what}: {part} {inner:?} leaves the panel {panel:?}");
            assert!((inner.x - panel.x).abs() < 0.51, "{what}: {part} is not centred across the panel");
        }
        for hud in ["score", "wave", "clock", "ammo", "cross_up"] {
            assert!(!boxed(&nodes, hud).1, "{what}: {hud} is shown under the panel");
        }
    }
    let (banner, shown) = boxed(&nodes, "say");
    if shown {
        assert!(banner.inside(&whole, 0.0), "{what}: the banner {banner:?} leaves the frame {frame:?}");
    }
}

/// Writes a panel as the game's `show_panel` does, and lays the interface out again.
fn panel(server: &mut Server, title: &str, line: &str, button: &str, keys: &str) {
    for (node, text) in
        [("panel_title", title), ("panel_line", line), ("panel_go", button), ("panel_keys", keys)]
    {
        set(server, node, "Text", "text", json!(text));
    }
    set(server, "panel_keys", "Node", "shown", json!(!keys.is_empty()));
    set(server, "panel", "Node", "shown", json!(true));
    call(server, "game.step", json!({"steps": 1}));
}

#[test]
fn every_screen_of_flint_fits_its_panel_and_the_frame_at_three_shapes() {
    let script = fs::read_to_string(flint().join("main.luau")).unwrap();
    // The game's own formats, so that a longer one is a change here too.
    for format in [
        "\"ALL CLEAR - %s LEFT - +%d BONUS\"",
        "\"TIME UP - WAVE %d OF %d\"",
        "\"%d OF %d SHOTS HIT (%d%%)\"",
        "\"SCORE \" .. state.score",
        ": THEY FACE THE WALKWAY\"",
    ] {
        assert!(script.contains(format), "main.luau no longer writes {format}: hold its longest here");
    }
    let keys = "MOUSE LOOK   WASD WALK   SPACE JUMP\nCLICK FIRE   R RELOAD   ESC PAUSE";
    assert!(script.contains(&keys.replace('\n', "\\n")), "the keys' line changed");
    // The highest score: fifteen bulls and the whole clock left, 1,500 and 900.
    let screens: [(&str, &str, &str, &str, &str); 5] = [
        (
            "title",
            "FLINT",
            "THREE WAVES OF TARGETS RISE IN THE YARD.\nHIT THEM ALL BEFORE THE CLOCK RUNS OUT.",
            "START",
            keys,
        ),
        ("pause", "PAUSED", "SCORE 2400   1:30 LEFT", "RESUME", keys),
        (
            "end, all clear",
            "SCORE 2400",
            "ALL CLEAR - 1:30 LEFT - +900 BONUS\n999 OF 999 SHOTS HIT (100%)",
            "AGAIN",
            "",
        ),
        ("end, time up", "SCORE 2400", "TIME UP - WAVE 3 OF 3\n999 OF 999 SHOTS HIT (100%)", "AGAIN", ""),
        // Longer than any the game writes: it wraps inside the panel.
        (
            "a line too long",
            "SCORE 2400",
            "ALL CLEAR WITH 0:35 LEFT: 340 BONUS. 15 OF 44 SHOTS HIT (34%). AND A FEW MORE WORDS TO WRAP.",
            "AGAIN",
            "",
        ),
    ];
    for (width, height) in [(1280, 720), (960, 540), (720, 540)] {
        let mut session = Session::load(&flint().join("game.toml")).unwrap();
        session.resize(width, height).unwrap();
        // The interface is laid out 540 units high: a frame's width in units follows its shape.
        let frame = (540.0 * f64::from(width) / f64::from(height), 540.0);
        let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
        // The title, as the game shows it.
        call(&mut server, "game.step", json!({"steps": 30}));
        fits(&mut server, frame, &format!("{width}x{height} title"));
        // The pause, by the game's own key, during the first wave.
        call(&mut server, "game.step", json!({"steps": 370}));
        call(&mut server, "input.set", json!({"player": 0, "action": "pause", "value": 1}));
        call(&mut server, "game.step", json!({"steps": 1}));
        call(&mut server, "input.set", json!({"player": 0, "action": "pause", "value": 0}));
        let nodes = tree(&mut server);
        assert!(boxed(&nodes, "panel").1, "{width}x{height}: the pause key showed no panel");
        fits(&mut server, frame, &format!("{width}x{height} pause"));
        // The end, as the recorded round ends it; then each screen's longest strings.
        call(&mut server, "game.seek", json!({"step": 1300}));
        fits(&mut server, frame, &format!("{width}x{height} end"));
        for (what, title, line, button, keys) in screens {
            panel(&mut server, title, line, button, keys);
            fits(&mut server, frame, &format!("{width}x{height} {what}"));
        }
        // The banners, the longest of each.
        set(&mut server, "panel", "Node", "shown", json!(false));
        for banner in ["WAVE 3: THEY FACE THE WALKWAY", "CLICK TO AIM WITH THE MOUSE", "RELOADING"] {
            set(&mut server, "say", "Text", "text", json!(banner));
            set(&mut server, "say", "Node", "shown", json!(true));
            call(&mut server, "game.step", json!({"steps": 1}));
            fits(&mut server, frame, &format!("{width}x{height} banner {banner}"));
        }
    }
}
