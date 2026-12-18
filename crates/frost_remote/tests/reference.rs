//! Both agent transports serve the exact same deterministic text under read trust.
mod common;
use common::{send, served};
use frost_remote::{reference, Dialect, Trust};
use serde_json::{json, Value};

#[test]
fn protocol_reads_and_searches_without_changing_the_game() {
    let mut server = served(Dialect::Protocol, Trust::Read);
    let request = |method: &str, params: Value| {
        json!({"jsonrpc":"2.0", "id":1, "method":method,"params":params}).to_string()
    };
    let before = send(&mut server, &request("game.info", json!({})))["result"].clone();
    for (params, expected) in [
        (json!({}), reference::core()),
        (json!({"all":true}), reference::all()),
        (json!({"name":"sound"}), reference::read("sound").unwrap()),
        (json!({"name":"sound.play"}), reference::read("sound.play").unwrap()),
        (json!({"name":"protocol.world.get"}), reference::read("protocol.world.get").unwrap()),
    ] {
        assert_eq!(send(&mut server, &request("reference.read", params))["result"]["text"], expected);
    }
    assert_eq!(
        send(&mut server, &request("reference.search", json!({"words":"camera follow"})))["result"]["text"],
        reference::search("camera follow")
    );
    for params in [json!({"name":"missing"}), json!({"all":true,"name":"sound"}), json!({"all":"yes"})] {
        assert_eq!(send(&mut server, &request("reference.read", params))["error"]["data"]["code"], "E0413");
    }
    let after = send(&mut server, &request("game.info", json!({})))["result"].clone();
    assert_eq!(before["step"], after["step"]);
    assert_eq!(before["checksum"], after["checksum"]);
}

#[test]
fn mcp_tools_are_generated_and_return_the_same_text() {
    let mut server = served(Dialect::Mcp, Trust::Read);
    let listed =
        send(&mut server, &json!({"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}).to_string());
    let tool = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["title"] == "reference.read")
        .unwrap();
    assert_eq!(tool["annotations"]["readOnlyHint"], true);
    let read = send(&mut server, &json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":tool["name"],"arguments":{"name":"sound.play"}}}).to_string());
    let returned: Value =
        serde_json::from_str(read["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(returned["text"], reference::read("sound.play").unwrap());
}

/// A search is never silently empty: every word, then any word, then the closest
/// topics; a word matches by its stem, and another engine's name by what it is here.
#[test]
fn a_search_is_never_empty_and_forgives_how_a_word_is_written() {
    let first = |words: &str| reference::search(words).lines().next().unwrap_or_default().to_owned();
    assert!(first("Destroy").starts_with("despawn [scripts]"), "{}", first("Destroy"));
    assert!(reference::search("colliding").contains("Collider."), "a stem finds the word");
    assert_eq!(
        first("camera wobblyfrob"),
        "No entry has every word of \"camera wobblyfrob\"; these have some of them:"
    );
    let nothing = reference::search("zzqx");
    assert!(
        nothing.starts_with("Nothing matches \"zzqx\". The closest topics: ")
            && nothing
                .ends_with("Read one with `frost reference TOPIC`; `frost reference` lists them all.\n"),
        "{nothing}"
    );
    // What every word finds is as it was.
    assert!(!first("camera follow").starts_with("No entry"), "{}", first("camera follow"));
}

/// One name for each thing: the glossary is a page like any other.
#[test]
fn the_words_page_names_each_thing_once() {
    let words = reference::read("words").unwrap();
    assert!(words.starts_with("# words\n\nUse when a word of the engine is unclear"), "{words}");
    for said in [
        "- **entity** (the editor's **thing**)",
        "- **player** (of a game)",
        "- **player** (of an export)",
        "- **accept**",
    ] {
        assert!(words.contains(said), "{said}");
    }
    assert!(reference::index().contains("- `words`: "));
}
