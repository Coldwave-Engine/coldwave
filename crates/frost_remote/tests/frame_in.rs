//! `frame.in` in a world of many things: the whole frame's hits found in work linear in the
//! quads drawn, a few things' own boxes (`entities`) at the same cost in a world of any
//! size, and a whole frame cut at its bound, saying so. Held by counts of work, never time.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.in", "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply.get("error").is_none(), "{reply}");
    reply["result"].clone()
}

/// A game of `count` small squares on a grid over its 320 by 180 frame, `t0` to `tN`, and
/// one line of words, `label`, drawn by a quad a letter.
fn world(count: usize) -> Server {
    let project = "scene = \"scene.toml\"\n\n[window]\nsize = [320, 180]\n";
    let mut scene =
        String::from("[label]\nTransform = { x = 40, y = 170 }\nText = { text = \"WHERE\", layer = 9 }\n\n");
    let side = (count as f64).sqrt().ceil() as usize;
    for at in 0..count {
        let (x, y) =
            (2.0 + (at % side) as f64 * 316.0 / side as f64, 2.0 + (at / side) as f64 * 176.0 / side as f64);
        scene += &format!(
            "[t{at}]\nTransform = {{ x = {x:.1}, y = {y:.1} }}\nRect = {{ w = 2, h = 2, layer = {} }}\n",
            at % 3
        );
    }
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), scene.into_bytes()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Read)
}

const WHOLE: [(&str, u32); 4] = [("x", 0), ("y", 0), ("w", 320), ("h", 180)];

fn whole(more: Value) -> Value {
    let mut params = json!({});
    for (name, value) in WHOLE {
        params[name] = json!(value);
    }
    for (name, value) in more.as_object().unwrap() {
        params[name] = value.clone();
    }
    params
}

/// The counters of work one ask added to: the quads it looked at, the hits it looked at to
/// find a quad's own, and the quads a batch was built of.
fn counted(server: &mut Server, params: Value) -> (Value, [u64; 3]) {
    frost_profile::end_frame();
    let answer = ask(server, params);
    frost_profile::end_frame();
    let counters = frost_profile::last_frame().counters;
    let of =
        |name: &str| counters.iter().find(|counter| counter.name == name).map_or(0, |counter| counter.value);
    (answer, [of("quads_asked"), of("hits_looked_at"), of("quads_built")])
}

#[test]
fn the_whole_frame_is_found_in_work_linear_in_the_quads_drawn() {
    let mut looked = Vec::new();
    for count in [500, 5_000] {
        let mut server = world(count);
        ask(&mut server, whole(json!({})));
        let (answer, [quads, hits, built]) = counted(&mut server, whole(json!({})));
        assert_eq!(answer["hits"].as_array().unwrap().len(), count + 1, "every square and the words");
        assert!(answer.get("more").is_none(), "nothing cut, nothing said: {}", answer["more"]);
        assert_eq!(built, 0, "the batch built for the first ask is kept");
        // Each quad (a square's, a letter's) is looked at twice: for its hit and its box.
        assert_eq!(quads, 2 * (count as u64 + 5), "{count} things");
        looked.push(hits);
    }
    // Found by a key, each quad looks at its own hit alone: ten times the things, ten times
    // the work (a search of the hits so far was 1,145 M instructions at 10,000 things).
    assert!(looked[1] <= 10 * looked[0] + 50, "{looked:?}");
}

#[test]
fn one_thing_s_box_costs_the_same_in_a_world_of_any_size_and_is_the_whole_frame_s() {
    let mut work = Vec::new();
    for count in [500, 5_000] {
        let mut server = world(count);
        let everything = ask(&mut server, whole(json!({})))["hits"].as_array().unwrap().clone();
        let named =
            |name: &str| everything.iter().filter(|hit| hit["name"] == name).cloned().collect::<Vec<_>>();
        let asked = whole(json!({"entities": ["label", "t7"]}));
        // The first ask of one thing finds where each thing is drawn, once for the batch.
        ask(&mut server, asked.clone());
        let (answer, counts) = counted(&mut server, asked);
        // The same hits as the whole frame gives those things, in its order, byte for byte.
        let both: Vec<Value> =
            everything.iter().filter(|hit| hit["name"] == "label" || hit["name"] == "t7").cloned().collect();
        assert_eq!(answer["hits"], json!(both), "{count} things");
        assert_eq!(named("label").len(), 1);
        // By id as well as by name; a thing that is not there draws nothing.
        let id = named("t7")[0]["entity"].clone();
        let by_id = ask(&mut server, whole(json!({"entities": [id, "nobody"]})));
        assert_eq!(by_id["hits"], json!(named("t7")));
        work.push(counts);
    }
    // Five letters and a square, twice each, whatever the world: nothing built, the same
    // hits looked at.
    assert_eq!(work[0], [12, 12, 0], "{work:?}");
    assert_eq!(work[0], work[1], "{work:?}");
}

#[test]
fn a_whole_frame_past_its_bound_is_cut_and_says_how_much() {
    let mut server = world(10_050);
    let cut = ask(&mut server, whole(json!({})));
    assert_eq!(cut["hits"].as_array().unwrap().len(), 10_000);
    assert_eq!(cut["more"], 51, "10,050 squares and the words, less the 10,000 answered");
    let ids = ask(&mut server, whole(json!({"ids": true})));
    assert_eq!((ids["ids"].as_array().unwrap().len(), &ids["more"]), (10_000, &json!(51)));
    // Asked for more, it gives more: a limit is the client's.
    let all = ask(&mut server, whole(json!({"limit": 20_000})));
    assert_eq!((all["hits"].as_array().unwrap().len(), &all["more"]), (10_051, &json!(0)));
    assert_eq!(cut["hits"].as_array().unwrap()[..], all["hits"].as_array().unwrap()[..10_000]);
}
