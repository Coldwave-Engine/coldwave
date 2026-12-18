//! Play uses Release; attaching the debugger rebuilds in Debug without losing state.
#![cfg(all(feature = "dotnet", feature = "debug"))]
mod common;
use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};
use std::path::Path;

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = send(server, &json!({"jsonrpc":"2.0", "id":1, "method":method, "params":params}).to_string());
    assert!(reply.get("error").is_none(), "{reply}");
    reply["result"].clone()
}

#[test]
fn a_running_csharp_game_changes_mode_for_the_debugger_and_keeps_that_on_reload() {
    let source = r#"using Coldwave;
using System.Diagnostics;
[State] public struct Kept { public int Steps; }
public static class Mode {
    public static void Step(float dt, ref Kept kept) {
        var mode = (DebuggableAttribute?)System.Attribute.GetCustomAttribute(typeof(Mode).Assembly, typeof(DebuggableAttribute));
        var thing = World.Find("probe");
        World.Set(thing, "Probe", "debug", mode != null && mode.IsJITOptimizerDisabled);
        World.Set(thing, "Probe", "steps", ++kept.Steps);
    }
}"#;
    let files: Vec<(String, String)> = vec![
        ("game.toml".into(), "scene = \"s.toml\"\nscripts = [\"mode.cs\"]\n[components]\nProbe = { debug = false, steps = 0 }\n".into()),
        ("s.toml".into(), "[probe]\nProbe = {}\n".into()),
        ("mode.cs".into(), source.into()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    for (steps, debug) in [(1, false), (2, true), (3, true)] {
        if steps == 2 {
            call(&mut server, "debug.attach", json!({}));
        }
        if steps == 3 {
            call(&mut server, "script.reload", json!({"name":"mode.cs", "source":source}));
        }
        call(&mut server, "game.step", json!({"steps":1}));
        let got = call(&mut server, "world.get", json!({"entity":"probe"}));
        assert_eq!(got["components"]["Probe"]["debug"], debug, "{got}");
        assert_eq!(got["components"]["Probe"]["steps"], steps, "{got}");
    }
}
