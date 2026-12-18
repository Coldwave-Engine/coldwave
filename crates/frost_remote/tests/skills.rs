//! The same bundled skills through the protocol and MCP, with bounded lossless pages.
mod common;
use common::{send, served};
use frost_remote::{Dialect, Trust};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn ask(server: &mut frost_remote::Server, method: &str, params: Value) -> Value {
    let reply = send(server, &json!({"jsonrpc":"2.0", "id":1, "method":method, "params":params}).to_string());
    assert!(reply.get("error").is_none(), "{reply}");
    reply["result"].clone()
}
#[test]
fn ranked_search_matches_names_descriptions_and_headings() {
    let mut server = served(Dialect::Protocol, Trust::Read);
    let result = ask(&mut server, "skills.search", json!({"query":"frost-physics", "limit":1}));
    assert_eq!(result["matches"][0]["name"], "frost-physics");
    let result = ask(&mut server, "skills.search", json!({"query":"godot"}));
    assert_eq!(result["matches"][0]["name"], "port-from-godot");
    assert_eq!(ask(&mut server, "skills.search", json!({"query":""}))["total"], 0);
    assert_eq!(ask(&mut server, "skills.search", json!({"query":"zzzz-no-such-skill"}))["total"], 0);
    for (method, params) in [
        ("skills.search", json!({"query":"physics", "limit":0})),
        ("skills.search", json!({"query":"physics", "limit":11})),
        ("skills.get", json!({"name":"../frost-core"})),
        ("skills.get", json!({"name":"frost-core", "page":999999})),
        ("skills.get", json!({"name":"frost-core", "page":-1})),
    ] {
        let reply = send(
            &mut server,
            &json!({"jsonrpc":"2.0", "id":1, "method":method, "params":params}).to_string(),
        );
        assert!(reply.get("error").is_some(), "{reply}");
    }
    // These words occur in the section heading, not the skill's name or description.
    let skills = frost_remote::reference::skill_search("Command names");
    assert!(skills.iter().any(|s| s.name == "frost-protocol"));
}
#[test]
fn every_mcp_page_fits_and_reassembles_every_file_without_changing_the_world() {
    let mut server = served(Dialect::Mcp, Trust::Read);
    let tool = |server: &mut frost_remote::Server, name: &str, arguments: Value| {
        let reply = send(
            server,
            &json!({"jsonrpc":"2.0", "id":1, "method":"tools/call",
            "params":{"name":name, "arguments":arguments}})
            .to_string(),
        );
        assert!(reply.get("error").is_none(), "{reply}");
        assert!(
            !name.starts_with("skills_") || reply.to_string().len() <= 4096,
            "{} bytes: {reply}",
            reply.to_string().len()
        );
        assert_ne!(reply["result"]["isError"], true, "{reply}");
        reply["result"]["structuredContent"].clone()
    };
    let before = tool(&mut server, "game_info", json!({}))["checksum"].clone();
    let found = tool(&mut server, "skills_search", json!({"query":"frost", "limit":10}));
    assert!(found["total"].as_u64().unwrap() > 10);
    for skill in frost_remote::reference::skill_catalog(false)
        .into_iter()
        .chain(frost_remote::reference::skill_catalog(true))
    {
        let first = tool(&mut server, "skills_get", json!({"name":skill.name}));
        assert!(first["file"].as_str().unwrap().ends_with("/SKILL.md"));
        let count = first["pages"].as_u64().unwrap();
        let mut files = BTreeMap::<String, String>::new();
        for page in 0..count {
            let answer = if page == 0 {
                first.clone()
            } else {
                tool(&mut server, "skills_get", json!({"name":skill.name, "page":page}))
            };
            assert_eq!(answer["page"], page);
            files
                .entry(answer["file"].as_str().unwrap().into())
                .or_default()
                .push_str(answer["text"].as_str().unwrap());
        }
        assert_eq!(files, skill.files, "{}", skill.name);
    }
    assert_eq!(before, tool(&mut server, "game_info", json!({}))["checksum"]);
}
