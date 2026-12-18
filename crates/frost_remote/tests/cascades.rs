//! `fixtures/cascades`: the sun's map in four cascades. Nearest the camera a fence of
//! slats six centimetres wide casts stripes that stay stripes, where one map of the same
//! reach blurs them into one shade; far down the road the trees still cast. `frame.at`'s
//! own reading of the cascades (`frost_gfx::lit::shadow_looks`) agrees with the picture:
//! a dark stripe is the sun's shadow, a gap between two is not.

mod common;

use std::path::Path;

use common::no_adapter;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/cascades")
}

/// The fixture's picture with its Sky's `shadows = true, reach = 150, cascades = 4` said as
/// `sky` says.
fn picture(test: &str, sky: &str) -> Option<(u32, Vec<u8>)> {
    let read = |name: &str| std::fs::read(folder().join(name)).unwrap();
    let scene = String::from_utf8(read("scene.toml")).unwrap();
    let said = "shadows = true, reach = 150, cascades = 4";
    assert!(scene.contains(said));
    let scene = scene.replace(said, sky);
    let files: Vec<(String, Vec<u8>)> =
        vec![("game.toml".into(), read("game.toml")), ("scene.toml".into(), scene.into_bytes())];
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    match session.pixels() {
        Err(error) if no_adapter(test, &json!(error.code())) => None,
        picture => picture.map(|(width, _, rgba)| (width, rgba)).ok(),
    }
}

/// How bright a row's pixels are from `x0` to `x1`.
fn row(width: u32, rgba: &[u8], y: u32, (x0, x1): (u32, u32)) -> Vec<i32> {
    (x0..x1)
        .map(|x| {
            let at = ((y * width + x) * 4) as usize;
            rgba[at..at + 3].iter().map(|n| i32::from(*n)).sum::<i32>() / 3
        })
        .collect()
}

/// How much a row changes from pixel to pixel, all told.
fn changes(row: &[i32]) -> i32 {
    row.windows(2).map(|pair| (pair[0] - pair[1]).abs()).sum()
}

#[test]
fn a_fence_near_casts_stripes_in_cascades_where_one_map_blurs_them_and_the_far_trees_still_cast() {
    let test = "a_fence_near_casts_stripes_in_cascades_where_one_map_blurs_them_and_the_far_trees_still_cast";
    let Some((width, four)) = picture(test, "shadows = true, reach = 150, cascades = 4") else { return };
    let (_, one) = picture(test, "shadows = true, reach = 150").unwrap();
    let (_, none) = picture(test, "shadows = false").unwrap();
    // Across the fence's stripes on the road, near the bottom of the picture.
    let stripes = (60, 330);
    let (sharp, blurred) =
        (changes(&row(width, &four, 470, stripes)), changes(&row(width, &one, 470, stripes)));
    println!("stripes: {sharp} in cascades, {blurred} in one map");
    assert!(sharp > 3 * blurred, "{sharp} against {blurred}: the stripes stay stripes");
    // Far down the road and the field (60 to 150 metres off), the trees still cast: many
    // pixels there are darker than with no shadows at all.
    let far =
        |rgba: &[u8]| -> Vec<i32> { (232..262).flat_map(|y| row(width, rgba, y, (440, 600))).collect() };
    let shaded = far(&four).iter().zip(far(&none)).filter(|(cast, lit)| **cast + 10 < *lit).count();
    println!("far: {shaded} pixels in a shadow");
    assert!(shaded > 300, "{shaded}: the far trees cast");
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let reply = common::send(server, &line);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

#[test]
fn frame_at_reads_the_cascades_as_the_picture_does() {
    let test = "frame_at_reads_the_cascades_as_the_picture_does";
    let mut session = Session::load(&folder().join("game.toml")).unwrap();
    let (width, rgba) = match session.pixels() {
        Err(error) if no_adapter(test, &json!(error.code())) => return,
        picture => picture.map(|(width, _, rgba)| (width, rgba)).unwrap(),
    };
    // The darkest and the brightest pixel across the stripes: a stripe and a gap.
    let (x0, y) = (60, 470);
    let across = row(width, &rgba, y, (x0, 330));
    let darkest = x0 + across.iter().enumerate().min_by_key(|(_, n)| **n).unwrap().0 as u32;
    let brightest = x0 + across.iter().enumerate().max_by_key(|(_, n)| **n).unwrap().0 as u32;
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let stripe = ask(&mut server, "frame.at", json!({"x": darkest, "y": y})).to_string();
    let gap = ask(&mut server, "frame.at", json!({"x": brightest, "y": y})).to_string();
    assert!(stripe.contains("in shadow"), "{darkest}: {stripe}");
    assert!(!gap.contains("in shadow"), "{brightest}: {gap}");
}

/// `[render] cascades` (and a tier's) caps the sun's cascades: four asked under a cap of one
/// draw the one map's picture byte for byte, and a cap of four draws the four.
#[test]
fn render_cascades_caps_a_suns_cascades() {
    let test = "render_cascades_caps_a_suns_cascades";
    let capped = |most: u32| {
        let read = |name: &str| std::fs::read(folder().join(name)).unwrap();
        let mut game = String::from_utf8(read("game.toml")).unwrap();
        game.push_str(&format!("\n[render]\ncascades = {most}\n"));
        let files: Vec<(String, Vec<u8>)> =
            vec![("game.toml".into(), game.into_bytes()), ("scene.toml".into(), read("scene.toml"))];
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        session.pixels().ok().map(|(width, _, rgba)| (width, rgba))
    };
    let Some(four) = picture(test, "shadows = true, reach = 150, cascades = 4") else { return };
    let one = picture(test, "shadows = true, reach = 150, cascades = 1").unwrap();
    assert_ne!(one, four);
    assert_eq!(capped(1).unwrap(), one, "capped at one: the one map");
    assert_eq!(capped(4).unwrap(), four, "capped at four: as the sky asks");
}
