//! What a frame of an interface costs, held by counts, which a loaded machine cannot
//! change: texts laid out, glyph quads, nodes laid out again, bytes sent to the device,
//! passes. Each test plays a stretch of a game's recording with `frost bench --draw` and
//! holds the counters of every frame of it (the worst) under a ceiling: a later change that
//! makes the interface do work it did not do fails here, by name. The ceilings are what the
//! work is, not budgets (`budgets.toml` holds those).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Each counter's median and worst over the frames of steps `warm` to `steps` of `game`,
/// drawn; `None` on a machine with no graphics adapter.
fn counted(game: &str, steps: u64, warm: u64, more: &[&str]) -> Option<BTreeMap<String, (f64, f64)>> {
    let (steps, warm) = (steps.to_string(), warm.to_string());
    let mut args = vec!["bench", "--draw", "--json", "--steps", &steps, "--warm", &warm];
    args.extend(more);
    args.push(game);
    let out = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(&args)
        .current_dir(root())
        .output()
        .expect("the frost binary runs");
    let said = String::from_utf8_lossy(&out.stderr);
    if said.contains("E0201") {
        println!("SKIPPED: this machine has no graphics adapter");
        return None;
    }
    assert!(out.status.success(), "{said}");
    let said: Value = serde_json::from_slice(&out.stdout).expect("bench --json writes JSON");
    let rows = said["games"][0]["counters"].as_array().cloned().unwrap_or_default();
    let number = |row: &Value, field: &str| row[field].as_f64().unwrap_or(0.0);
    Some(
        rows.iter()
            .map(|row| {
                (row["name"].as_str().unwrap_or("").to_owned(), (number(row, "median"), number(row, "worst")))
            })
            .collect(),
    )
}

/// A counter's worst frame; 0 for one no frame counted.
fn worst(counts: &BTreeMap<String, (f64, f64)>, name: &str) -> f64 {
    counts.get(name).map_or(0.0, |&(_, worst)| worst)
}

/// Flint's screens are all made when it loads, and those not shown sit at no alpha: their
/// texts are not laid out, since every quad of them would be left out. In play (steps 480
/// to 540, the HUD with its clock ticking) 298 texts and 1,160 glyph quads a frame were
/// laid out before, for the 115 quads drawn.
#[test]
fn a_text_with_no_alpha_left_is_not_laid_out() {
    let Some(counts) = counted("fixtures/flinthud/game.toml", 540, 480, &[]) else { return };
    let (texts, glyphs, quads) =
        (worst(&counts, "text_laid"), worst(&counts, "glyph_quads"), worst(&counts, "quads_built"));
    assert!(texts <= 20.0, "the HUD's texts alone are laid out: {texts}");
    assert!(glyphs <= quads, "no glyph quad is made that is not drawn: {glyphs} glyphs, {quads} quads");
}

/// What the quads' buffers and the camera were sent last is kept, and a frame sends what
/// changed: a list that stands still (`fixtures/longlist`, steps 40 to 110, a thousand
/// rows) sends nothing, where it sent its 1,776 bytes every frame before.
#[test]
fn an_interface_that_stands_still_sends_the_device_nothing() {
    let Some(counts) = counted("fixtures/longlist/game.toml", 110, 40, &[]) else { return };
    let (median, worst) = counts.get("buffer_bytes").copied().unwrap_or_default();
    assert_eq!(median, 0.0, "a still frame writes no buffer");
    assert!(worst <= 16.0, "and none writes more than a word or so: {worst} bytes");
    assert!(
        counts.get("instance_bytes").is_some_and(|&(bytes, _)| bytes > 0.0),
        "the quads are there: {counts:?}"
    );
}

/// A glass blur's passes below its reach are left out (`frost_gfx/src/glass.rs`'s
/// `unread`), and all of them in a frame with no box of glass drawn. `fixtures/glass`'s
/// blur reaches four levels down: 12 passes of 15. Flint shows glass only on its pause
/// panel: in play (steps 480 to 540) its frame is 5 passes, where it was 16.
#[test]
fn the_blur_below_its_reach_and_with_no_glass_drawn_is_not_worked_out() {
    let Some(glass) = counted("fixtures/glass/game.toml", 60, 20, &[]) else { return };
    assert_eq!(worst(&glass, "passes"), 12.0, "{glass:?}");
    let Some(flint) = counted("fixtures/flinthud/game.toml", 540, 480, &[]) else { return };
    assert_eq!(worst(&flint, "passes"), 5.0, "{flint:?}");
}

/// What the boxes say is written into the world for the nodes placed again, and for those
/// whose written fields somebody else wrote: not for every node. In Flint's play (steps
/// 480 to 540) a step wrote all 835 nodes' fields to change those of three.
#[test]
fn only_the_nodes_placed_again_are_written() {
    let Some(counts) = counted("fixtures/flinthud/game.toml", 540, 480, &[]) else { return };
    let (written, placed) =
        (counts.get("ui.written").map_or(0.0, |c| c.0), counts.get("ui.relaid").map_or(0.0, |c| c.0));
    assert!(written <= placed, "a step writes the nodes it placed again: {written} written, {placed} placed");
    assert!(worst(&counts, "ui.written") < 835.0, "never every node: {counts:?}");
}

/// A view scrolled places what it holds again by the new offset, measuring and sizing
/// none of it: no whole layout while `fixtures/longlist` scrolls (steps 130 to 240). Its
/// rows are still placed, each step, since where each is is in the world.
#[test]
fn a_list_that_scrolls_is_not_laid_out_whole() {
    let Some(counts) = counted("fixtures/longlist/game.toml", 240, 130, &[]) else { return };
    assert_eq!(worst(&counts, "ui.whole"), 0.0, "{counts:?}");
    assert!(worst(&counts, "ui.relaid") <= 1_002.0, "{counts:?}");
}

/// A box, a shape or a sprite at no alpha has no quad made (its look is still asked, for
/// the backdrop's blur): Flint's hidden screens, 779 of its 835 nodes in play, made 111
/// quads a frame only for each to be left out (steps 900 to 1500; Depot Nine 667).
#[test]
fn nothing_at_no_alpha_has_a_quad_made() {
    let Some(counts) = counted("fixtures/flinthud/game.toml", 540, 480, &[]) else { return };
    assert_eq!(worst(&counts, "quads_left_out"), 0.0, "{counts:?}");
    assert!(worst(&counts, "quads_built") > 0.0, "{counts:?}");
}

/// A flat quad after a shape is drawn by the shapes' pipeline (kind 0, `quad.wgsl`: the
/// quads' own formula, the same bytes), and the pipeline bound is kept from one clip to
/// the next: the interface's quads are not drawn changing pipeline back and forth. Flint's
/// play (steps 480 to 540) set a quads' pipeline 6 times a frame in 7 draws; now 3 in 4.
#[test]
fn a_flat_quad_between_shapes_does_not_change_the_pipeline() {
    let Some(counts) = counted("fixtures/flinthud/game.toml", 540, 480, &[]) else { return };
    assert!(worst(&counts, "quad_pipelines") <= 3.0, "{counts:?}");
    assert!(worst(&counts, "quad_draws") <= 4.0, "{counts:?}");
}

/// A text drawn is laid out once and kept (`Faces::lay_kept`), laid again only when its
/// words, style or width changed or the glyphs moved on their pages: in Flint's play
/// (steps 900 to 1500, the clock ticking, the ammo changing) a frame laid out its 9 texts
/// (19 at worst) every frame; now those that changed, none in most frames.
#[test]
fn a_text_that_did_not_change_is_not_laid_out_again() {
    let Some(counts) = counted("fixtures/flinthud/game.toml", 1500, 900, &[]) else { return };
    let (median, worst) = counts.get("text_laid").copied().unwrap_or_default();
    assert_eq!(median, 0.0, "a frame in which no text changed lays none out: {counts:?}");
    assert!(worst <= 5.0, "and one that changed lays out those: {counts:?}");
    assert!(counts.get("glyph_quads").is_some_and(|&(glyphs, _)| glyphs > 0.0), "{counts:?}");
}

/// A frame whose inputs are all as they were builds no batch (`frost_render`'s `kept.rs`):
/// a list of 10,000 rows that stands still (`fixtures/longlist`, steps 40 to 110) walked
/// every row to make its 40 quads each frame; now none, and lays out no text.
#[test]
fn a_frame_in_which_nothing_drawn_changed_builds_nothing() {
    let rows = ["--set", "tuning.rows=10000"];
    let Some(counts) = counted("fixtures/longlist/game.toml", 110, 40, &rows) else { return };
    let median = |name: &str| counts.get(name).map_or(0.0, |&(median, _)| median);
    assert_eq!((median("quads_built"), median("text_laid")), (0.0, 0.0), "{counts:?}");
    assert!(counts.get("instance_bytes").is_some_and(|&(bytes, _)| bytes > 0.0), "drawn: {counts:?}");
}
