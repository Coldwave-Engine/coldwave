//! Markup in a text, and a style's slant, spacing and line: which quads a text becomes.

use frost_core::{Entity, Value, World};
use frost_gfx::{Camera, Color};

use crate::{Framed, Renderer, TextStyle};

const VIEW: Camera = Camera { left: 0.0, right: 320.0, bottom: 0.0, top: 180.0 };

fn font(name: &str) -> Vec<u8> {
    let fonts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fonts/");
    std::fs::read(format!("{fonts}{name}")).unwrap()
}

/// A renderer with the style `block`: Block.ttf at 10 pixels, 8 above the baseline and
/// 2 below, each glyph a square of 8 one pixel in from the pen, the pen moving 10.
fn block(world: &mut World) -> Renderer {
    let mut r = Renderer::new(world).unwrap();
    r.set_font("block", TextStyle::sized(10), vec![font("Block.ttf")]).unwrap();
    r
}

/// A text in the style `style` at x 100, y 50, its lines from their left.
fn text(world: &mut World, r: &Renderer, words: &str, style: &str) -> Entity {
    let entity = world.spawn();
    world.insert(entity, r.transform).unwrap();
    world.insert(entity, r.text).unwrap();
    world.set(entity, r.transform, "x", Value::F32(100.0)).unwrap();
    world.set(entity, r.transform, "y", Value::F32(50.0)).unwrap();
    world.set(entity, r.text, "text", Value::Str(words.into())).unwrap();
    world.set(entity, r.text, "align", Value::F32(0.0)).unwrap();
    world.insert(entity, r.font.unwrap()).unwrap();
    world.set(entity, r.font.unwrap(), "style", Value::Str(style.into())).unwrap();
    entity
}

/// The places and sizes of the quads drawn.
fn placed(r: &Renderer) -> Vec<(f32, f32, f32, f32)> {
    r.quads.iter().map(|quad| (quad.x, quad.y, quad.w, quad.h)).collect()
}

#[test]
fn a_run_has_its_colour_and_closing_it_gives_the_text_s_back() {
    let mut world = World::new();
    let mut r = block(&mut world);
    let words = text(&mut world, &r, "A<color=ff004d>A<color=00e43680>A</>A</>A", "block");
    r.batch(&world, VIEW);
    let colors: Vec<_> = r.quads.iter().map(|quad| quad.color).collect();
    let (white, red) = (Color::rgb(0xffffff), Color::rgb(0xff004d));
    assert_eq!(colors, [white, red, Color { a: 0x80, ..Color::rgb(0x00e436) }, red, white]);
    // Marks take no room: the glyphs are where five glyphs in a row are.
    let xs: Vec<_> = r.quads.iter().map(|quad| quad.x).collect();
    assert_eq!(xs, [105.0, 115.0, 125.0, 135.0, 145.0]);
    assert_eq!(r.measure(&world, words), Some((50.0, 10.0)));
}

#[test]
fn a_larger_run_stands_on_the_baseline_and_makes_its_line_taller() {
    let mut world = World::new();
    let mut r = block(&mut world);
    let words = text(&mut world, &r, "A<size=2>A</>A", "block");
    r.batch(&world, VIEW);
    // The line reaches 16 above its baseline and 4 below: 20 high about y 50, the top
    // at 60, the baseline at 44. The larger glyph is twice the size from the pen at 10.
    assert_eq!(placed(&r), [(105.0, 48.0, 8.0, 8.0), (120.0, 52.0, 16.0, 16.0), (135.0, 48.0, 8.0, 8.0)]);
    assert_eq!(r.measure(&world, words), Some((40.0, 20.0)));
    // A line below a larger one starts its reach where the larger line's ends.
    world.set(words, r.text, "text", Value::Str("<size=2>A</>\nA".into())).unwrap();
    assert_eq!(r.measure(&world, words), Some((20.0, 16.0 + 4.0 + 8.0 + 2.0)));
}

#[test]
fn a_run_in_another_style_has_its_glyphs_and_measures() {
    let mut world = World::new();
    let mut r = block(&mut world);
    r.set_font("big", TextStyle::sized(20), vec![font("Block.ttf")]).unwrap();
    let words = text(&mut world, &r, "A<style=big>A</>A<style=missing>A", "block");
    r.batch(&world, VIEW);
    // `big`'s glyph is a square of 16, 2 in from the pen, the pen moving 20; a style the
    // game has not is the text's own.
    let sizes: Vec<_> = placed(&r).iter().map(|(x, _, w, _)| (*x, *w)).collect();
    assert_eq!(sizes, [(105.0, 8.0), (120.0, 16.0), (135.0, 8.0), (145.0, 8.0)]);
    assert_eq!(r.measure(&world, words), Some((50.0, 20.0)));
}

#[test]
fn a_style_s_spacing_and_line_set_its_letters_further_apart() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let style = TextStyle { spacing: 0.5, line: 2.0, ..TextStyle::sized(10) };
    r.set_font("airy", style, vec![font("Block.ttf")]).unwrap();
    let words = text(&mut world, &r, "AA\nA", "airy");
    r.batch(&world, VIEW);
    // Half an em, 5 pixels, between two letters and none after the last; 20 from one
    // baseline to the next: 8 + 20 + 2 high, the top at 65.
    assert_eq!(placed(&r), [(105.0, 61.0, 8.0, 8.0), (120.0, 61.0, 8.0, 8.0), (105.0, 41.0, 8.0, 8.0)]);
    assert_eq!(r.measure(&world, words), Some((25.0, 30.0)));
    let refused = r.set_font("bad", TextStyle { line: 5.0, ..TextStyle::sized(10) }, vec![font("Block.ttf")]);
    assert_eq!(
        refused.unwrap_err().to_string(),
        "E1205: the text style `bad` has line 5. A line is from 0.5 to 4: from one baseline to the next, in times the font's own."
    );
}

#[test]
fn a_slanted_style_draws_its_glyphs_leaning_and_measures_them_upright() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_font("leaning", TextStyle { slant: 0.25, ..TextStyle::sized(10) }, vec![font("Block.ttf")])
        .unwrap();
    let words = text(&mut world, &r, "AA", "leaning");
    r.batch(&world, VIEW);
    // The square's top is 2 pixels right of its foot: its box is 10 wide.
    assert_eq!(placed(&r), [(106.0, 51.0, 10.0, 8.0), (116.0, 51.0, 10.0, 8.0)]);
    assert_eq!(r.measure(&world, words), Some((20.0, 10.0)));
}

#[test]
fn an_icon_is_a_picture_or_an_atlas_s_frame_on_the_line() {
    let mut world = World::new();
    let mut r = block(&mut world);
    r.set_image("coin", 4, 8, vec![255; 4 * 8 * 4]).unwrap();
    r.set_image("sheet", 16, 16, vec![255; 16 * 16 * 4]).unwrap();
    r.set_frames("sheet", [("gem".to_owned(), Framed::whole([8, 0, 8, 4]))]);
    let words = text(
        &mut world,
        &r,
        "A<icon=coin>A<icon=sheet:gem><icon=nothing><color=ff004d80><icon=coin>",
        "block",
    );
    r.batch(&world, VIEW);
    // As high as the style's letters reach above the baseline (8), as wide as that
    // makes it, standing on the baseline (y 47); white, in the alpha of its run.
    let (coin, sheet) = (r.named["coin"], r.named["sheet"]);
    let white = Color::rgb(0xffffff);
    let glyph = |x: f32| (x, 51.0, 8.0, 8.0);
    assert_eq!(
        placed(&r),
        [
            glyph(105.0),
            (112.0, 51.0, 4.0, 8.0),
            glyph(119.0),
            (132.0, 51.0, 16.0, 8.0),
            (142.0, 51.0, 4.0, 8.0)
        ]
    );
    assert_eq!(
        (r.quads[1].image, r.quads[1].uv, r.quads[1].color),
        (Some(coin), [0.0, 0.0, 1.0, 1.0], white)
    );
    assert_eq!((r.quads[3].image, r.quads[3].uv), (Some(sheet), [0.5, 0.0, 1.0, 0.25]));
    assert_eq!(r.quads[4].color, Color { a: 0x80, ..white });
    assert_eq!(r.measure(&world, words), Some((44.0, 10.0)));
    // A shadow is of the letters only.
    let shadow = r.shadow;
    world.insert(words, shadow).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(r.quads.iter().filter(|quad| quad.image == Some(coin)).count(), 2);
    assert_eq!(r.quads.len(), 5 + 2);
}

#[test]
fn a_line_is_measured_with_the_runs_opened_before_it() {
    let mut world = World::new();
    let r = block(&mut world);
    let style = r.faces.borrow().find("block").unwrap();
    let text = "<size=2>A\nAA";
    assert_eq!(r.faces.borrow_mut().across(style, text, text.find('\n').unwrap() + 1, None), 40.0);
    assert_eq!(r.faces.borrow_mut().across(style, "AA", 0, None), 20.0);
    // A wrap breaks a text by those widths, and an ellipsis never cuts a mark.
    let mut world = World::new();
    let mut r = block(&mut world);
    // Block's dot is its missing glyph, 10 wide. `<size=2>AA</>...` is 70 wide, and
    // cut before its mark the dots are as large as the letters before them.
    let words = text_wrapped(&mut world, &r, "<size=2>AA</>AAAAAA", 65.0, true);
    let mut drawn = String::new();
    r.told(&world, words, &mut drawn);
    assert_eq!(drawn, "<size=2>...");
}

/// A text in `block` broken to `width`, with an ellipsis when `ellipsis`.
fn text_wrapped(world: &mut World, r: &Renderer, words: &str, width: f32, ellipsis: bool) -> Entity {
    let entity = text(world, r, words, "block");
    world.insert(entity, r.wrap).unwrap();
    world.set(entity, r.wrap, "w", Value::F32(width)).unwrap();
    world.set(entity, r.wrap, "ellipsis", Value::Bool(ellipsis)).unwrap();
    entity
}

#[test]
fn a_marked_text_whose_source_is_fps_shows_the_rate_in_its_style_without_its_marks() {
    let mut world = World::new();
    let mut r = block(&mut world);
    let plain = text(&mut world, &r, "144", "block");
    r.set_rate(144);
    r.batch(&world, VIEW);
    let (rate, colours) = (placed(&r), r.quads.iter().map(|quad| quad.color).collect::<Vec<_>>());
    // The rate takes the place of the words, marks and all: the text's style, size and
    // colour, and none of the marks it would draw.
    world.despawn(plain);
    let label = text(&mut world, &r, "<color=ff004d><size=2>FPS</></>", "block");
    world.set(label, r.text, "source", Value::Str("fps".into())).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(placed(&r), rate);
    assert_eq!(r.quads.iter().map(|quad| quad.color).collect::<Vec<_>>(), colours);
    assert_eq!(
        world.get(label, r.text, "text").unwrap(),
        Value::Str("<color=ff004d><size=2>FPS</></>".into())
    );
}
