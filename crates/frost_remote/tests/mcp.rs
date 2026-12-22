//! The MCP adapter: discovery, the tool list and tool calls, over in-memory pipes.

mod common;

use common::{decode, no_adapter, send, served, unbase64};
use frost_remote::{Dialect, Server, Trust, CATALOGUE, CORE, MCP_REVISION};
use serde_json::{json, Value};

fn game() -> Server {
    served(Dialect::Mcp, Trust::Trusted)
}

/// A request of the current revision: the revision and the client travel in `_meta`.
fn request(id: u64, method: &str, mut params: Value) -> String {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": MCP_REVISION,
        "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

fn result(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = send(server, &request(1, method, params));
    assert!(reply.get("error").is_none(), "{method} failed: {reply}");
    assert_eq!(reply["result"]["resultType"], "complete", "{reply}");
    reply["result"].clone()
}

fn tool(server: &mut Server, name: &str, arguments: Value) -> Value {
    result(server, "tools/call", json!({"name": name, "arguments": arguments}))
}

#[test]
fn a_whole_session_runs_through_one_pipe() {
    let lines = [
        request(1, "server/discover", json!({})),
        request(2, "tools/list", json!({})),
        request(
            3,
            "tools/call",
            json!({"name": "input_set", "arguments": {"player": 0, "action": "move_x", "value": 1}}),
        ),
        request(4, "tools/call", json!({"name": "game_step", "arguments": {"steps": 60}})),
        request(
            5,
            "tools/call",
            json!({"name": "world_get", "arguments": {"entity": "player", "component": "Transform"}}),
        ),
    ];
    let mut output = Vec::new();
    game().serve(lines.join("\n").as_bytes(), &mut output).unwrap();
    let replies: Vec<Value> =
        String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(
        replies.iter().map(|reply| reply["id"].as_u64().unwrap()).collect::<Vec<_>>(),
        [1, 2, 3, 4, 5]
    );

    let discover = &replies[0]["result"];
    assert_eq!(discover["supportedVersions"], json!([MCP_REVISION]));
    assert_eq!(discover["capabilities"], json!({"tools": {}}));
    assert_eq!(discover["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "frost");
    assert!(discover["instructions"].as_str().unwrap().contains("game_try {inputs, read}"));
    assert_eq!(
        (discover["resultType"].as_str(), discover["cacheScope"].as_str()),
        (Some("complete"), Some("public"))
    );

    assert_eq!(replies[1]["result"]["tools"].as_array().unwrap().len(), CORE.len());
    assert_eq!(replies[3]["result"]["structuredContent"]["step"], 60);
    let x = replies[4]["result"]["structuredContent"]["components"]["Transform"]["x"].as_f64().unwrap();
    assert!(x > 300.0, "a second of held input moved the player from 120 to {x}");
}

#[test]
fn every_command_is_one_tool_described_from_its_declaration() {
    let mut server = game();
    // The core is listed first; every tool once a client opens all of them.
    let core = result(&mut server, "tools/list", json!({}));
    let names: Vec<&str> =
        core["tools"].as_array().unwrap().iter().filter_map(|tool| tool["title"].as_str()).collect();
    let mut wanted: Vec<&str> =
        CATALOGUE.iter().map(|command| command.name).filter(|name| CORE.contains(name)).collect();
    wanted.dedup();
    assert_eq!(names, wanted, "the core, in the catalogue's order");
    let opened = server
        .handle(&request(2, "tools/call", json!({"name": "tools_more", "arguments": {"group": "all"}})))
        .unwrap();
    let (reply, notice) = opened.split_once('\n').expect("the reply, then the notice");
    assert_eq!(serde_json::from_str::<Value>(reply).unwrap()["result"]["isError"], false, "{reply}");
    assert_eq!(
        serde_json::from_str::<Value>(notice).unwrap(),
        json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"})
    );
    let list = result(&mut server, "tools/list", json!({}));
    assert!(list["ttlMs"].is_u64() && list["cacheScope"] == "public", "{list}");
    let tools = list["tools"].as_array().unwrap();
    assert_eq!(tools.len(), CATALOGUE.len());
    for (tool, command) in tools.iter().zip(CATALOGUE) {
        let name = tool["name"].as_str().unwrap();
        assert_eq!(name, command.name.replace('.', "_"), "the catalogue's order and names");
        assert!(name.bytes().all(|letter| letter.is_ascii_alphanumeric() || letter == b'_'), "{name}");
        assert_eq!(tool["title"], command.name);

        let description = tool["description"].as_str().unwrap();
        assert_eq!(description, command.summary);
        assert!(description.starts_with("Use "), "{name}: a selection trigger");
        assert!(description.len() <= 280, "{name}: {} bytes", description.len());
        assert!(!description.contains(['\n', '\r']));
        assert!((1..=2).contains(&description.split(". ").count()), "{name}: at most two sentences");
        let hints = &tool["annotations"];
        assert_eq!(hints["readOnlyHint"], command.read_only, "{name}");
        assert_eq!(hints["destructiveHint"], !command.read_only, "{name}");
        assert_eq!(hints["openWorldHint"], false);

        let schema = &tool["inputSchema"];
        assert_eq!(
            (schema["type"].as_str(), schema["additionalProperties"].as_bool()),
            (Some("object"), Some(false))
        );
        let properties = schema["properties"].as_object().unwrap();
        assert_eq!(properties.len(), command.params.len());
        for param in command.params {
            // The first sentence of its hint: the whole is reference_read's.
            let said = properties[param.name]["description"].as_str().unwrap();
            assert!(param.hint.starts_with(said) && !said.is_empty(), "{name}.{}: {said}", param.name);
            assert!(param.hint.len() <= 500, "{name}.{}: compact input help", param.name);
            assert!(properties[param.name].get("type").is_some());
            let required = schema["required"].as_array().unwrap().contains(&json!(param.name));
            assert_eq!(required, !param.optional, "{name}.{}", param.name);
        }
    }
    let step = tools.iter().find(|tool| tool["name"] == "game_step").unwrap();
    assert_eq!(step["inputSchema"]["properties"]["steps"]["type"], "integer");
    assert_eq!(step["inputSchema"]["required"], json!([]));
    assert_eq!(list, result(&mut server, "tools/list", json!({})), "the list is the same every time");
}

#[test]
fn a_tool_call_returns_the_result_as_structured_content_and_as_text() {
    let mut server = game();
    let stepped = tool(&mut server, "game_step", json!({"steps": 2}));
    assert_eq!(stepped["isError"], false);
    assert_eq!(stepped["structuredContent"]["step"], 2);
    let content = stepped["content"].as_array().unwrap();
    assert_eq!((content.len(), content[0]["type"].as_str()), (1, Some("text")));
    let text: Value = serde_json::from_str(content[0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(text, stepped["structuredContent"], "the text block is the same JSON");
    assert_eq!(tool(&mut server, "game_info", json!({}))["structuredContent"]["step"], 2);
    let no_arguments = result(&mut server, "tools/call", json!({"name": "game_info"}));
    assert_eq!(no_arguments["structuredContent"]["step"], 2, "`arguments` may be left out");
}

#[test]
fn a_captured_frame_is_an_image_block() {
    let mut server = game();
    let frame = tool(&mut server, "frame_capture", json!({}));
    if frame["isError"] == true
        && no_adapter("a_captured_frame_is_an_image_block", &frame["structuredContent"]["code"])
    {
        return;
    }
    assert_eq!(frame["isError"], false, "{frame}");
    let view = json!({"left": 0.0, "bottom": 0.0, "right": 960.0, "top": 540.0});
    let told = json!({"width": 960, "height": 540, "view": view, "view_size": null});
    assert_eq!(frame["structuredContent"], told, "no base64 in the JSON");
    let content = frame["content"].as_array().unwrap();
    assert_eq!(content.len(), 2);
    assert_eq!(serde_json::from_str::<Value>(content[0]["text"].as_str().unwrap()).unwrap(), told);
    assert_eq!(
        (content[1]["type"].as_str(), content[1]["mimeType"].as_str()),
        (Some("image"), Some("image/png"))
    );
    let (width, height, _) = decode(&unbase64(content[1]["data"].as_str().unwrap()));
    assert_eq!((width, height), (960, 540));
}

#[test]
fn a_command_that_refuses_is_a_tool_error_and_a_bad_request_is_a_protocol_error() {
    let mut server = game();
    // The model can read these and correct itself: results with isError.
    let cases = [
        ("world_get", json!({"entity": "nobody", "component": "Transform"}), "E0414"),
        ("game_step", json!({"steps": "ten"}), "E0413"),
        ("input_set", json!({"player": 0, "action": "fly", "value": 1}), "E0415"),
        ("script_reload", json!({"name": "demo.luau", "source": "function"}), "E0301"),
    ];
    for (name, arguments, code) in cases {
        let refused = tool(&mut server, name, arguments);
        assert_eq!(refused["isError"], true, "{name}");
        assert_eq!(refused["structuredContent"]["code"], code, "{name}");
        assert!(refused["content"][0]["text"].as_str().unwrap().starts_with(code), "{refused}");
    }

    // These are the client's mistake: JSON-RPC errors.
    let cases = [
        (request(1, "tools/call", json!({"name": "game.step"})), -32602, "E0413"),
        (request(2, "tools/call", json!({"name": "launch_rocket"})), -32602, "E0413"),
        (request(3, "tools/call", json!({})), -32602, "E0413"),
        (request(4, "tools/call", json!({"name": "game_step", "arguments": [1]})), -32602, "E0413"),
        (request(5, "resources/list", json!({})), -32601, "E0412"),
        (request(6, "game.step", json!({})), -32601, "E0412"),
        ("{".to_owned(), -32700, "E0410"),
    ];
    for (line, number, code) in cases {
        let reply = send(&mut server, &line);
        assert_eq!(
            (reply["error"]["code"].as_i64(), reply["error"]["data"]["code"].as_str()),
            (Some(number), Some(code)),
            "{line}"
        );
    }
    assert_eq!(
        tool(&mut server, "game_info", json!({}))["structuredContent"]["step"],
        0,
        "still usable, and unmoved"
    );
}

#[test]
fn another_revision_is_refused_with_the_supported_list() {
    let mut server = game();
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {"_meta": {
        "io.modelcontextprotocol/protocolVersion": "1900-01-01",
        "io.modelcontextprotocol/clientCapabilities": {},
    }}});
    let reply = send(&mut server, &line.to_string());
    assert_eq!(reply["error"]["code"], -32022);
    assert_eq!(
        reply["error"]["data"],
        json!({"code": "E0418", "requested": "1900-01-01", "supported": [MCP_REVISION]})
    );
}

#[test]
fn a_client_of_an_older_revision_can_still_shake_hands() {
    let mut server = game();
    let hello = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"},
    }});
    let welcome = send(&mut server, &hello.to_string());
    assert_eq!(welcome["result"]["protocolVersion"], "2025-06-18", "a revision the server knows is echoed");
    assert_eq!(welcome["result"]["capabilities"], json!({"tools": {"listChanged": true}}));
    assert_eq!(welcome["result"]["serverInfo"]["name"], "frost");
    let newer = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2031-01-01"}});
    assert_eq!(send(&mut server, &newer.to_string())["result"]["protocolVersion"], "2025-11-25");

    assert_eq!(server.handle(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#), None);
    assert_eq!(send(&mut server, r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#)["result"], json!({}));
    let list = send(&mut server, r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), CORE.len());
    let call =
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"game_step","arguments":{}}}"#;
    assert_eq!(send(&mut server, call)["result"]["structuredContent"]["step"], 1);
}

#[test]
fn trust_is_checked_over_mcp_too() {
    let mut server = served(Dialect::Mcp, Trust::Read);
    let refused = tool(&mut server, "game_step", json!({}));
    assert_eq!(
        (refused["isError"].as_bool(), refused["structuredContent"]["code"].as_str()),
        (Some(true), Some("E0417"))
    );
    assert_eq!(tool(&mut server, "game_info", json!({}))["structuredContent"]["step"], 0);
}

/// What a client reads before its first call: the core of the loop, a fraction of every
/// tool, and a group opened for one connection is listed to it alone. Measured: every
/// tool's list was 86 KB (108 tools), which a client that does not defer tools reads at
/// every start.
#[test]
fn a_client_is_listed_the_core_and_opens_a_group_for_itself() {
    let mut server = game();
    let core = result(&mut server, "tools/list", json!({}));
    let bytes = core["tools"].to_string().len();
    assert!(bytes <= 24_000, "the core's list is {bytes} bytes");
    let opened = server
        .handle(&request(1, "tools/call", json!({"name": "tools_more", "arguments": {"group": "debug"}})))
        .unwrap();
    let more: Value = serde_json::from_str(opened.lines().next().unwrap()).unwrap();
    assert_eq!(more["result"]["structuredContent"]["group"], "debug");
    assert_eq!(opened.lines().count(), 2, "the reply and the notice that the list changed");
    let listed = result(&mut server, "tools/list", json!({}))["tools"].as_array().unwrap().len();
    assert_eq!(listed, CORE.len() + 11, "the core and debug's eleven");
    // A tool not listed can be called all the same.
    let state = tool(&mut server, "script_state", json!({}));
    assert_eq!(state["isError"], false, "{state}");
    let wrong = tool(&mut server, "tools_more", json!({"group": "nope"}));
    let said = wrong["content"][0]["text"].as_str().unwrap();
    assert!(
        wrong["isError"] == true && said.contains("The groups: assets (") && said.ends_with("or all."),
        "{said}"
    );
}

#[test]
fn tools_more_says_which_tools_are_listed_first() {
    let more = CATALOGUE.iter().find(|command| command.name == "tools.more").unwrap();
    let listed = more.about.split_once("): ").unwrap().0;
    for command in CATALOGUE.iter().filter(|command| !command.name.starts_with("reference.")) {
        let named = listed.contains(&format!(" {},", command.name))
            || listed.contains(&format!(" {} and", command.name));
        assert_eq!(
            named,
            CORE.contains(&command.name) && command.name != "tools.more",
            "{}: {listed}",
            command.name
        );
    }
}
