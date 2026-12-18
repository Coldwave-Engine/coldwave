//! Screens compiled from TSX, played: a `select` of strings with an `onChange` loads and
//! runs (its handler is called through a local, never as `(f)(e)` after a line that Luau
//! would read as one call with it), and `useFocused` says the control the interface has
//! focused, also once a dialog that closed gave the focus back.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{fixtures, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// `fixtures/ui2` copied with its menu changed by `change`, and no recording.
fn ui2_with(folder: &str, change: impl Fn(String) -> String) -> PathBuf {
    ui2_copy(folder, change, false)
}

/// `fixtures/ui2` copied with its menu changed by `change`, keeping its walk or not.
fn ui2_copy(folder: &str, change: impl Fn(String) -> String, walk: bool) -> PathBuf {
    let from = fixtures().join("../ui2");
    let to = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
    let _ = fs::remove_dir_all(&to);
    for dir in ["", "ui", "fonts"] {
        fs::create_dir_all(to.join(dir)).unwrap();
        for entry in fs::read_dir(from.join(dir)).unwrap().flatten() {
            if entry.path().is_file() {
                fs::copy(entry.path(), to.join(dir).join(entry.file_name())).unwrap();
            }
        }
    }
    let menu = fs::read_to_string(to.join("ui/menu.tsx")).unwrap();
    fs::write(to.join("ui/menu.tsx"), change(menu)).unwrap();
    let project = fs::read_to_string(to.join("game.toml")).unwrap();
    let project = if walk { project } else { project.replace("recording = \"walk.toml\"\n", "") };
    fs::write(to.join("game.toml"), project).unwrap();
    to.join("game.toml")
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

#[test]
fn use_focused_follows_the_interface_through_a_dialog() {
    let game = ui2_with("ui2_focused", |menu| {
        let menu = menu
            .replace("import { scene, useField } from \"frost\";", "import { scene, useField, useFocused } from \"frost\";")
            .replace("  const [settings, setSettings] = useState(false);", "  const [settings, setSettings] = useState(false);\n  const focused = useFocused();")
            .replace("        <h1 className=\"font-title text-accent\">Ice Run</h1>", "        <h1 className=\"font-title text-accent\">Ice Run</h1>\n        <span id=\"said\" className=\"text-paper\">{`at ${focused}`}</span>");
        assert!(menu.contains("id=\"said\""));
        menu
    });
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
    let said = |server: &mut Server| {
        let parts = call(server, "world.get", json!({"entity": "menu-said"}))["components"].clone();
        parts["Text"]["text"].as_str().unwrap_or_default().to_owned()
    };
    let press = |server: &mut Server, action: &str, value: f64| {
        call(server, "input.set", json!({"action": action, "value": value}));
        call(server, "game.step", json!({"steps": 1}));
        call(server, "input.set", json!({"action": action, "value": 0}));
        call(server, "game.step", json!({"steps": 3}));
    };
    call(&mut server, "game.step", json!({"steps": 3}));
    assert_eq!(said(&mut server), "at play", "autoFocus gave it");
    press(&mut server, "ui_y", -1.0);
    assert_eq!(said(&mut server), "at settings", "a person moved it");
    press(&mut server, "ui_accept", 1.0);
    press(&mut server, "ui_back", 1.0);
    assert_eq!(said(&mut server), "at settings", "the closed dialog gave it back");
}

#[test]
fn a_select_of_strings_with_a_handler_loads_and_steps() {
    let game = ui2_with("ui2_select", |menu| {
        let menu = menu.replace(
            "  const [settings, setSettings] = useState(false);",
            "  const [settings, setSettings] = useState(false);\n  const [speed, setSpeed] = useState(\"slow\");",
        );
        let anchor = "          <input type=\"checkbox\"";
        assert!(menu.contains(anchor));
        let select = "          <select value={speed} onChange={e => setSpeed(e.currentTarget.value)} className=\"w-[60] h-[12] bg-ink text-paper\">\n            <option value=\"slow\">Slow</option>\n            <option value=\"fast\">Fast</option>\n          </select>\n";
        menu.replacen(anchor, &format!("{select}{anchor}"), 1)
    });
    let mut session = Session::load(&game).expect("the game loads");
    for _ in 0..30 {
        session.step().expect("it steps");
    }
}

/// Every UI 2 fixture's recorded run is put back and played again at every step (every
/// third of Flint's long run): nothing that decides what a screen writes lives outside
/// what a snapshot holds, so the step played again is the step played first.
#[test]
fn every_step_of_a_screens_run_survives_being_put_back() {
    // And the case that found it: a button whose colour a `?:` chooses, with a focus
    // colour, hidden by state while it has the focus (Settings, as the walk opens it).
    let looked = ui2_copy(
        "ui2_looked",
        |menu| {
            let was = "<button id=\"settings\" className={BUTTON}";
            assert!(menu.contains(was));
            menu.replace(was, "<button id=\"settings\" className={`w-[120] h-[18] rounded-md bg-raised ${settings ? \"text-dim\" : \"text-paper\"} focus:text-ink focus:bg-accent`}")
        },
        true,
    );
    let looked = looked.to_string_lossy().into_owned();
    for (game, every) in [("../ui2/game.toml", 1), ("../flinthud/game.toml", 3), (looked.as_str(), 1)] {
        let mut session = Session::load(&fixtures().join(game)).expect("the game loads");
        let steps = if game.contains("flinthud") { 1200 } else { 660 };
        for step in 0..steps {
            if step % every != 0 {
                session.step_recorded().unwrap();
                continue;
            }
            let (id, _) = session.snapshot().unwrap();
            session.step_recorded().unwrap();
            let first = session.checksum();
            session.restore(id).unwrap();
            session.step_recorded().unwrap();
            assert_eq!(session.checksum(), first, "{game}: put back at step {step} and played again");
            session.forget(Some(id)).unwrap();
        }
    }
}

/// The world a game loads into is already what its screens say: before the first step,
/// a closed dialog is hidden and the screen that is up is shown, so the step-0 picture
/// (a splash's fade into the game, a poster, a snapshot before any step) shows one screen.
#[test]
fn step_zero_shows_only_what_the_screens_show() {
    for (game, up, closed) in
        [("../ui2/game.toml", "Play", "Back"), ("../flinthud/game.toml", "TARGET RANGE", "RESUME")]
    {
        let session = Session::load(&fixtures().join(game)).expect("the game loads");
        let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
        let tree = call(&mut server, "ui.tree", json!({}));
        let shown = |text: &str| {
            tree["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|node| node["text"].as_str() == Some(text))
                .any(|node| node["shown"] == true)
        };
        assert!(shown(up), "{game}: `{up}` is up at step 0");
        assert!(!shown(closed), "{game}: `{closed}` is in a closed dialog at step 0");
    }
}

/// A component is its file's, as a module's function is: the menu's `Row` and the shop's
/// `Row` are two components, each rendered where its own file renders it.
#[test]
fn two_screens_each_with_a_row_have_each_their_own() {
    let game = ui2_copy(
        "ui2_two_rows",
        |menu| {
            let was = "export default function Menu() {";
            let row = "function Row(props: { label: string }) {\n  return <span className=\"text-paper\">{`${props.label}!`}</span>;\n}\n\n";
            let title = "<h1 className=\"font-title text-accent\">Ice Run</h1>";
            assert!(menu.contains(was) && menu.contains(title));
            menu.replace(was, &format!("{row}{was}"))
                .replace(title, &format!("{title}\n        <Row label=\"Hello\" />"))
        },
        true,
    );
    let mut server =
        Server::new(Session::load(&game).expect("the game loads"), Dialect::Protocol, Trust::Trusted);
    let texts = |server: &mut Server| {
        let tree = call(server, "ui.tree", json!({}));
        let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
        nodes
            .iter()
            .filter(|node| node["shown"] == true)
            .filter_map(|node| node["text"].as_str().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    call(&mut server, "game.step", json!({"steps": 2}));
    assert!(texts(&mut server).contains(&"Hello!".to_owned()), "the menu's Row: {:?}", texts(&mut server));
    call(&mut server, "game.seek", json!({"step": 640}));
    let shop = texts(&mut server);
    for name in ["LAMP OIL", "ROPE", "BOOTS"] {
        assert!(shop.contains(&name.to_owned()), "the shop's Row: {shop:?}");
    }
}

/// A list whose rows are components (a component called inside `.map`): each row its
/// own, and a row that leaves hides what its component made.
#[test]
fn rows_of_components_come_and_go() {
    let game = ui2_with("ui2_component_rows", |menu| {
        let was = "export default function Menu() {";
        let chip = "function Chip(props: { v: number }) {\n  return <span className=\"text-paper\">{`chip ${props.v}`}</span>;\n}\n\n";
        let state = "  const [n, setN] = useState(3);\n  useEffect(() => {\n    const id = setTimeout(() => setN(1), 100);\n    return () => clearTimeout(id);\n  }, []);\n  const chips = [10, 20, 30].slice(0, n);\n";
        let title = "<h1 className=\"font-title text-accent\">Ice Run</h1>";
        assert!(menu.contains(was) && menu.contains(title));
        menu.replace("import { useState } from \"preact/hooks\";", "import { useEffect, useState } from \"preact/hooks\";")
            .replace(was, &format!("{chip}{was}\n{state}"))
            .replace(title, &format!("{title}\n        <div className=\"flex flex-row gap-1\">{{chips.map(v => <Chip key={{v}} v={{v}} />)}}</div>"))
    });
    let mut server =
        Server::new(Session::load(&game).expect("the game loads"), Dialect::Protocol, Trust::Trusted);
    let shown = |server: &mut Server| {
        let tree = call(server, "ui.tree", json!({}));
        let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
        let mut chips: Vec<String> = nodes
            .iter()
            .filter(|node| node["shown"] == true)
            .filter_map(|node| node["text"].as_str().filter(|t| t.starts_with("chip")).map(str::to_owned))
            .collect();
        chips.sort();
        chips
    };
    call(&mut server, "game.step", json!({"steps": 2}));
    assert_eq!(shown(&mut server), ["chip 10", "chip 20", "chip 30"]);
    call(&mut server, "game.step", json!({"steps": 20}));
    assert_eq!(shown(&mut server), ["chip 10"], "the rows that left are hidden");
}

/// A slider at 0.8 (held by its 32-bit field as 0.800000011920929) is not written again
/// by an idle screen: each write to a control lays the whole interface out again.
#[test]
fn an_idle_slider_is_not_written_again() {
    let game = ui2_with("ui2_idle_slider", |menu| {
        let was = "<input type=\"range\" autoFocus";
        assert!(menu.contains(was));
        menu.replace(was, "<input id=\"music\" type=\"range\" autoFocus")
    });
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
    let music = json!({"entity": "settings", "component": "Settings", "field": "music", "value": 0.8});
    call(&mut server, "world.set", music);
    call(&mut server, "game.step", json!({"steps": 2}));
    call(&mut server, "blame.on", json!({}));
    call(&mut server, "game.step", json!({"steps": 30}));
    let said = call(
        &mut server,
        "blame.value",
        json!({"entity": "menu-music", "component": "Slider", "field": "value", "history": 8}),
    );
    let writes: Vec<&Value> =
        said["history"].as_array().unwrap().iter().filter(|run| run["kind"] == "script").collect();
    assert!(writes.is_empty(), "the screen wrote the idle slider again: {said}");
}

/// Numbers and text as TypeScript makes them (the guide's "Numbers and text"), each
/// written by a screen and read back from the world; no NaN is made (text that is not a
/// number reads as 0).
#[test]
fn numbers_and_text_convert_as_typescript_does() {
    let cases: &[(&str, &str)] = &[
        ("String(Number(\"\"))", "0"),
        ("String(Number(\" 12 \"))", "12"),
        ("String(Number(\"0x1f\"))", "31"),
        ("String(Number(\"1e3\"))", "1000"),
        ("String(Number(\"-Infinity\"))", "-Infinity"),
        ("String(Number(\"3\") - 1)", "2"),
        ("String(Number(\"3\") === 3)", "true"),
        ("String(parseFloat(\"3.5kg\"))", "3.5"),
        ("String(parseFloat(\"  .5\"))", "0.5"),
        ("String(parseFloat(\"x\"))", "0"),
        ("String(parseInt(\"42.9\"))", "42"),
        ("String(parseInt(\"-0x1A\"))", "-26"),
        ("String(parseInt(\"ff\", 16))", "255"),
        ("String(parseInt(\"12\", 2))", "1"),
        ("String(parseInt(\"\"))", "0"),
        ("String(1e21)", "1e+21"),
        ("String(1e-7)", "1e-7"),
        ("String(0.000001)", "0.000001"),
        ("String(123.456)", "123.456"),
        ("String(0 * -1)", "0"),
        ("String(0.1 + 0.2)", "0.30000000000000004"),
        ("String(1.5e300)", "1.5e+300"),
        ("String(-7 % 3)", "-1"),
        ("(2.5).toFixed(0)", "3"),
        ("(0.125).toFixed(2)", "0.13"),
        ("(1.005).toFixed(2)", "1.00"),
        ("(-2.5).toFixed(0)", "-3"),
        ("(0 * -1).toFixed(2)", "0.00"),
        ("String(Math.round(-2.5))", "-2"),
        ("String(Math.round(0.49999999999999994))", "0"),
        ("String(Math.PI)", "3.141592653589793"),
        ("String(Math.E)", "2.718281828459045"),
        ("String(-Infinity)", "-Infinity"),
        ("String(Infinity > 1e308)", "true"),
        ("String(1e999)", "Infinity"),
        ("String(-1e999 < 0)", "true"),
        ("String([1, 2].indexOf())", "-1"),
        ("String([1, 2].includes())", "false"),
        ("String([1, 2].indexOf(2))", "1"),
        // A control character typed before a digit is one character, not a code with it.
        ("String(\"\u{1}5\".length)", "2"),
        ("String(\"\u{1f}0\".length)", "2"),
    ];
    let spans: String = cases
        .iter()
        .enumerate()
        .map(|(i, (expr, _))| {
            format!("        <span id=\"c{i}\" className=\"text-paper\">{{{expr}}}</span>\n")
        })
        .collect();
    let game = ui2_with("ui2_numbers", |menu| {
        let anchor = "        <h1 className=\"font-title text-accent\">Ice Run</h1>\n";
        assert!(menu.contains(anchor));
        menu.replace(anchor, &format!("{anchor}{spans}"))
    });
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
    call(&mut server, "game.step", json!({"steps": 2}));
    for (i, (expr, want)) in cases.iter().enumerate() {
        let parts =
            call(&mut server, "world.get", json!({"entity": format!("menu-c{i}")}))["components"].clone();
        assert_eq!(parts["Text"]["text"].as_str(), Some(*want), "{expr}");
    }
}

/// Text in a row that reads like the old lowering's own (`H .. `) is the author's text:
/// the Luau path rewrote it as the row's path name in every row (`"OH .. no"` became
/// `"OHR .. no"`, a name `dH` joined with `+` an unknown `dHR`).
#[test]
fn words_in_a_row_are_the_words_written() {
    let game = ui2_with("ui2_row_words", |menu| {
        let anchor = "        <h1 className=\"font-title text-accent\">Ice Run</h1>\n";
        assert!(menu.contains(anchor));
        let top = "export default function Menu() {\n";
        assert!(menu.contains(top));
        let row = "        {[\"a\", \"b\"].map(x => <span key={x} className=\"text-paper\">{x + \"OH .. no\" + dH}</span>)}\n";
        menu.replace(top, &format!("{top}  const dH: string = \"!\";\n"))
            .replace(anchor, &format!("{anchor}{row}"))
    });
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
    call(&mut server, "game.step", json!({"steps": 2}));
    let found = call(&mut server, "world.query", json!({"with": ["Text"], "fields": ["Text.text"]}));
    let texts: Vec<String> = found["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["components"]["Text"]["text"].as_str().map(str::to_owned))
        .collect();
    for want in ["aOH .. no!", "bOH .. no!"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
}

/// A bare `return;` ends its function where it stands. The Luau path wrote the
/// statement after it on the next line, which its reader took for the value returned:
/// `return; setN(2);` ran `setN(2)`.
#[test]
fn a_bare_return_ends_its_function() {
    let game = ui2_with("ui2_bare_return", |menu| {
        let anchor = "        <h1 className=\"font-title text-accent\">Ice Run</h1>\n";
        let top = "export default function Menu() {\n";
        assert!(menu.contains(anchor) && menu.contains(top));
        let hooks = "  const [n, setN] = useState(0);\n  useEffect(() => {\n    setN(1);\n    return;\n    setN(2);\n  }, []);\n";
        menu.replace("import { useState }", "import { useEffect, useState }")
            .replace(top, &format!("{top}{hooks}"))
            .replace(
                anchor,
                &format!("{anchor}        <span id=\"ret\" className=\"text-paper\">{{String(n)}}</span>\n"),
            )
    });
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
    call(&mut server, "game.step", json!({"steps": 3}));
    let parts = call(&mut server, "world.get", json!({"entity": "menu-ret"}))["components"].clone();
    assert_eq!(parts["Text"]["text"].as_str(), Some("1"));
}

/// A helper calls a helper written after it in its file, as TypeScript's functions do.
/// The Luau path made each helper a constant in order, so a later one was unknown and
/// the screen was refused (E0493).
#[test]
fn a_helper_calls_one_written_after_it() {
    let game = ui2_with("ui2_helpers", |menu| {
        let anchor = "        <h1 className=\"font-title text-accent\">Ice Run</h1>\n";
        let top = "export default function Menu() {\n";
        assert!(menu.contains(anchor) && menu.contains(top));
        let helpers = "function shout(s: string) {\n  return wrap(s);\n}\n\nfunction wrap(s: string) {\n  return `<${s}>`;\n}\n\n";
        menu.replace(top, &format!("{helpers}{top}")).replace(
            anchor,
            &format!("{anchor}        <span id=\"shout\" className=\"text-paper\">{{shout(\"a\")}}</span>\n"),
        )
    });
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
    call(&mut server, "game.step", json!({"steps": 2}));
    let parts = call(&mut server, "world.get", json!({"entity": "menu-shout"}))["components"].clone();
    assert_eq!(parts["Text"]["text"].as_str(), Some("<a>"));
}

/// The screens take a new form sent as `script.reload` of their name (what `frost dev
/// --web` sends a page when a screen is saved), keeping the game and what they keep.
#[test]
fn the_screens_take_a_new_form_sent_by_script_reload() {
    let anchor = "        <h1 className=\"font-title text-accent\">Ice Run</h1>\n";
    let with = |word: &'static str| {
        move |menu: String| {
            assert!(menu.contains(anchor));
            menu.replace(
                anchor,
                &format!(
                    "{anchor}        <span id=\"word\" className=\"text-paper\">{{settings ? \"open\" : \"{word}\"}}</span>\n"
                ),
            )
        }
    };
    let before = ui2_with("ui2_reload_before", with("before"));
    let after = ui2_with("ui2_reload_after", with("after"));
    // The second game is loaded once so that its screens are compiled.
    drop(Session::load(&after).expect("the changed game loads"));
    let form = fs::read_to_string(after.with_file_name(".frost/ui/screens.form")).unwrap();
    let mut server = Server::new(Session::load(&before).unwrap(), Dialect::Protocol, Trust::Trusted);
    let word = |server: &mut Server| {
        let parts = call(server, "world.get", json!({"entity": "menu-word"}))["components"].clone();
        parts["Text"]["text"].as_str().unwrap_or_default().to_owned()
    };
    call(&mut server, "game.step", json!({"steps": 2}));
    assert_eq!(word(&mut server), "before");
    call(&mut server, "script.reload", json!({"name": frost_remote::SCREENS_SCRIPT, "source": form}));
    call(&mut server, "game.step", json!({"steps": 1}));
    assert_eq!(word(&mut server), "after");
}
