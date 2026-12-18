//! Double precision simulation state and unsigned RNG words through the public session.
use frost_remote::Session;
use std::path::Path;

fn game(script: &str) -> Result<Session, frost_remote::RemoteError> {
    Session::from_files(Path::new("game.toml"), [
        ("game.toml".into(), "scene = \"scene.toml\"\nscripts = [\"main.luau\"]\n[components.Probe]\nx = { f64 = 0.0 }\nword = { u32 = 0 }".to_owned()),
        ("scene.toml".into(), "[probe.Probe]\nx = -0.0\nword = 4294967295".to_owned()),
        ("main.luau".into(), script.to_owned()),
    ])
}

#[test]
fn declared_wide_fields_survive_luau_steps_and_restore() {
    let mut session = game(
        r#"
function step(dt)
    local e = find("probe")
    assert(1 / get(e, "Probe", "x") == -math.huge)
    assert(get(e, "Probe", "word") == 4294967295)
    for _, n in { -0.0, 5e-324, -5e-324, 2.2250738585072014e-308,
        9007199254740991, 9007199254740992, 9007199254740994,
        1.0000000000000002, 1.7976931348623157e308, math.huge, -math.huge } do
        set(e, "Probe", "x", n)
        local back = get(e, "Probe", "x")
        assert(back == n and (n ~= 0 or 1 / back == 1 / n))
    end
    set(e, "Probe", "x", 0/0)
    local nan = get(e, "Probe", "x")
    assert(nan ~= nan)
    set(e, "Probe", "x", -0.0)
end
"#,
    )
    .unwrap();
    let before = session.checksum();
    let (snapshot, _) = session.snapshot().unwrap();
    session.step_recorded().unwrap();
    let after = session.checksum();
    session.restore(snapshot).unwrap();
    assert_eq!(session.checksum(), before);
    session.step_recorded().unwrap();
    assert_eq!(session.checksum(), after);
}

#[test]
fn unsigned_writes_refuse_out_of_range_fractional_and_non_numeric_values() {
    for value in ["-1", "4294967296", "1.5", "0/0", "math.huge", "true", "\"1\""] {
        let mut session =
            game(&format!("function step(dt) set(find(\"probe\"), \"Probe\", \"word\", {value}) end"))
                .unwrap();
        let error = session.step_recorded().unwrap_err().to_string();
        assert!(error.contains("E0302") && error.contains("whole number"), "{value}: {error}");
    }
}

fn ask(server: &mut frost_remote::Server, method: &str, params: serde_json::Value) -> serde_json::Value {
    let request = serde_json::json!({"jsonrpc":"2.0", "id":1, "method":method, "params":params});
    let answer = server.handle(&request.to_string()).unwrap();
    serde_json::from_str(&answer).unwrap()
}

#[test]
fn inspection_edits_queries_and_json_keep_double_bits_and_unsigned_words() {
    use frost_remote::{Dialect, Server, Trust};
    use serde_json::json;
    let mut server = Server::new(game("function step(dt) end").unwrap(), Dialect::Protocol, Trust::Trusted);
    let schemas = ask(&mut server, "world.components", json!({}));
    let fields =
        &schemas["result"]["components"].as_array().unwrap().iter().find(|c| c["name"] == "Probe").unwrap()
            ["fields"];
    assert_eq!(fields[0]["type"], "u32");
    assert_eq!(fields[1]["type"], "f64");
    for n in [
        -0.0,
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::MIN_POSITIVE,
        9007199254740991.0,
        9007199254740992.0,
        9007199254740994.0,
        1.0000000000000002,
        1.2345678901234567,
        f64::MAX,
    ] {
        let reply = ask(
            &mut server,
            "world.set",
            json!({"entity":"probe", "component":"Probe", "field":"x", "value":n}),
        );
        assert!(reply.get("error").is_none(), "{reply}");
        assert_eq!(reply["result"]["value"].as_f64().unwrap().to_bits(), n.to_bits(), "{n}");
        let reply = ask(&mut server, "world.get", json!({"entity":"probe", "component":"Probe"}));
        assert!(reply.get("error").is_none(), "{reply}");
        assert_eq!(
            reply["result"]["components"]["Probe"]["x"].as_f64().unwrap().to_bits(),
            n.to_bits(),
            "{reply}"
        );
    }
    for n in [0_u64, 2147483648, 4294967295] {
        let reply = ask(
            &mut server,
            "world.set",
            json!({"entity":"probe", "component":"Probe", "field":"word", "value":n}),
        );
        assert_eq!(reply["result"]["value"].as_u64(), Some(n), "{reply}");
    }
    let reply = ask(
        &mut server,
        "world.query",
        json!({"where":[
            {"field":"Probe.word", "op":">", "value":2147483647},
            {"field":"Probe.x", "op":"=", "value":f64::MAX}
        ]}),
    );
    assert_eq!(reply["result"]["total"], 1, "{reply}");
    let reply = ask(
        &mut server,
        "world.spawn",
        json!({"name":"copy", "components":{
            "Probe":{"x":1.0000000000000002, "word":4294967295_u64}
        }}),
    );
    assert!(reply.get("error").is_none(), "{reply}");
    for n in [json!(-1), json!(4294967296_u64), json!(1.5), json!(true)] {
        let reply = ask(
            &mut server,
            "world.set",
            json!({"entity":"probe", "component":"Probe", "field":"word", "value":n}),
        );
        assert!(reply["error"]["message"].as_str().unwrap().contains("0 to 4294967295"), "{reply}");
    }
}

#[test]
fn records_of_double_accumulation_and_unsigned_rng_replay_after_restore() {
    let mut session = game(
        r#"
function step(dt)
    local e = find("probe")
    set(e, "Probe", "x", get(e, "Probe", "x") + 1/60)
    set(e, "Probe", "word", bit32.band(bit32.mul(get(e, "Probe", "word"), 1664525) + 1013904223, 0xffffffff))
end
"#,
    )
    .unwrap();
    let (snapshot, _) = session.snapshot().unwrap();
    let record = |session: &mut Session| {
        let (mut record, mut text) = frost_remote::Record::begin(session, 1);
        for _ in 0..180 {
            session.step_recorded().unwrap();
            text += &record.step(session);
        }
        text += &record.end(session, None);
        text
    };
    let first = record(&mut session);
    session.restore(snapshot).unwrap();
    assert_eq!(first, record(&mut session));
}

#[test]
fn project_defaults_ranges_and_check_diagnostics_use_the_declared_kind() {
    let load = |field: &str, scene: &str| {
        Session::from_files(
            Path::new("game.toml"),
            [
                ("game.toml".into(), format!("scene = \"scene.toml\"\n[components.Probe]\nx = {field}")),
                ("scene.toml".into(), scene.to_owned()),
            ],
        )
    };
    for field in [
        "{ f64 = 1.0000000000000002 }",
        "{ u32 = 4294967295 }",
        "{ u32 = -0 }",
        "{ value = { f64 = 1.0000000000000002 }, min = 0, max = 1 }",
        "{ value = { u32 = 4294967295 }, min = 0, max = 1 }",
    ] {
        let game = load(field, "[probe]\nProbe = {}").unwrap();
        if field.contains("value") {
            assert!(game.problems().iter().any(|w| w.code == "W0427"), "{:?}", game.problems());
        }
    }
    for field in
        ["{ u32 = -1 }", "{ u32 = 4294967296 }", "{ u32 = 1.5 }", "{ f64 = true }", "{ f64 = 0, u32 = 0 }"]
    {
        let error = load(field, "").err().unwrap().to_string();
        assert!(
            error.contains("E0403") && error.contains("line 3") && error.contains("components.Probe.x"),
            "{error}"
        );
    }
    let session = load("{ u32 = 0 }", "[probe.Probe]\nx = -1").err().unwrap().to_string();
    assert!(session.contains("E0105") && session.contains("0 to 4294967295"), "{session}");
}

#[test]
fn tweens_can_target_each_numeric_kind() {
    let mut session = game(
        r#"
state.steps = 0
function step(dt)
    state.steps += 1
    local e = find("probe")
    if state.steps == 1 then
        tween(e, "Probe", "x", 1.25, dt)
        tween(e, "Probe", "word", 4294967295, dt)
    else
        assert(get(e, "Probe", "x") == 1.25)
        assert(get(e, "Probe", "word") == 4294967295)
    end
end
"#,
    )
    .unwrap();
    session.step_recorded().unwrap();
    session.step_recorded().unwrap();
}

#[test]
fn nonfinite_double_inspection_uses_the_existing_float_null_policy() {
    use frost_remote::{Dialect, Server, Trust};
    use serde_json::json;
    for value in ["0/0", "math.huge", "-math.huge"] {
        let mut session =
            game(&format!("function step(dt) set(find(\"probe\"), \"Probe\", \"x\", {value}) end")).unwrap();
        session.step_recorded().unwrap();
        let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
        let reply = ask(&mut server, "world.get", json!({"entity":"probe", "component":"Probe"}));
        assert!(reply.get("error").is_none(), "{reply}");
        assert!(reply["result"]["components"]["Probe"]["x"].is_null(), "{reply}");
    }
}
