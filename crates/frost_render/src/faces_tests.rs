//! Text in a game's own fonts, as a batch: which quads a text becomes.

use frost_core::{Entity, Value, World};
use frost_gfx::{Camera, Color, Filter, Quad};

use crate::faces::PAGE;
use crate::{FontError, Renderer, TextStyle, FONT};

// How a text's runs are laid out in a style (`runs_tests.rs`).
#[path = "runs_tests.rs"]
mod runs;

#[test]
fn script_metrics_match_drawn_metrics_with_kerning_fallback_and_line_breaks() {
    let mut world = World::new();
    let mut renderer = Renderer::new(&mut world).unwrap();
    let metrics = renderer.text_measure();
    renderer.set_font("body", TextStyle::sized(24), vec![font("DejaVuSans.ttf"), font("Block.ttf")]).unwrap();
    for words in ["AVATAR", "é\u{e000}\u{e001}", "one\ntwo", ""] {
        let entity = text(&mut world, &renderer, (0.0, 0.0), words, Some("body"));
        assert_eq!(metrics.measure(words, "body"), renderer.measure(&world, entity));
    }
    assert_eq!(metrics.measure("text", "missing"), None);
}

const VIEW: Camera = Camera { left: 0.0, right: 320.0, bottom: 0.0, top: 180.0 };

fn font(name: &str) -> Vec<u8> {
    let fonts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fonts/");
    std::fs::read(format!("{fonts}{name}")).unwrap()
}

/// A text at a point, in a style when one is named.
fn text(world: &mut World, r: &Renderer, at: (f32, f32), words: &str, style: Option<&str>) -> Entity {
    let entity = world.spawn();
    world.insert(entity, r.transform).unwrap();
    world.insert(entity, r.text).unwrap();
    world.set(entity, r.transform, "x", Value::F32(at.0)).unwrap();
    world.set(entity, r.transform, "y", Value::F32(at.1)).unwrap();
    world.set(entity, r.text, "text", Value::Str(words.into())).unwrap();
    world.set(entity, r.text, "align", Value::F32(0.0)).unwrap();
    if let Some(style) = style {
        world.insert(entity, r.font.unwrap()).unwrap();
        world.set(entity, r.font.unwrap(), "style", Value::Str(style.into())).unwrap();
    }
    entity
}

/// The part of a page from `left`, `top`, `w` pixels by `h`.
fn part(left: u32, top: u32, w: u32, h: u32) -> [f32; 4] {
    let page = PAGE as f32;
    [left as f32 / page, top as f32 / page, (left + w) as f32 / page, (top + h) as f32 / page]
}

#[test]
fn a_text_with_a_font_is_drawn_from_the_style_s_glyphs_on_whole_pixels() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_font("block", TextStyle::sized(10), vec![font("Block.ttf")]).unwrap();
    // Block.ttf at 10 pixels: 8 above the baseline, 2 below, each glyph a square of 8
    // one pixel in from the pen, the pen moving 10.
    let words = text(&mut world, &r, (100.4, 50.0), "A\u{e000} A", Some("block"));
    r.batch(&world, VIEW);
    // The block is 10 high about y 50: its top at 55, the baseline at 47. The line
    // starts at x 100: `align` 0, on a whole pixel.
    let white = Color::rgb(0xffffff);
    let glyph = |x: f32, uv: [f32; 4]| Quad { image: Some(1), uv, ..Quad::flat(x, 51.0, 8.0, 8.0, white) };
    // The pen moves 10 a glyph: four glyphs are 40 wide, and the line is 10 high.
    assert_eq!(r.measure(&world, words), Some((40.0, 10.0)));
    world.insert(words, r.wrap).unwrap();
    world.set(words, r.wrap, "w", Value::F32(25.0)).unwrap();
    assert_eq!(r.measure(&world, words), Some((20.0, 20.0)), "broken at the space, by the style's widths");
    world.remove(words, r.wrap);
    // Each character is drawn once, where the shelf has room; the second `A` is the first.
    assert_eq!(
        r.quads,
        [glyph(105.0, part(0, 0, 8, 8)), glyph(115.0, part(9, 0, 8, 8)), glyph(135.0, part(0, 0, 8, 8))]
    );
    let page = &r.pictures[1];
    assert_eq!(
        (page.width, page.height, page.filter, r.stale.as_slice()),
        (PAGE, PAGE, Filter::Linear, &[1][..])
    );
    let pixel = |x: usize, y: usize| page.pixels[(y * PAGE as usize + x) * 4..][..4].to_vec();
    assert_eq!((pixel(0, 0), pixel(7, 7), pixel(9, 0)), (vec![255; 4], vec![255; 4], vec![255; 4]));
    assert_eq!(
        (pixel(8, 0), pixel(0, 8), pixel(17, 0)),
        (vec![0; 4], vec![0; 4], vec![0; 4]),
        "a clear pixel between glyphs"
    );

    // The text's `size` multiplies the style's, `align` places the line, lines stack.
    world.set(words, r.text, "size", Value::I32(2)).unwrap();
    world.set(words, r.text, "align", Value::F32(1.0)).unwrap();
    world.set(words, r.text, "text", Value::Str("A\nAA".into())).unwrap();
    world.set(words, r.text, "color", Value::I32(0x29adff)).unwrap();
    r.batch(&world, VIEW);
    let placed: Vec<_> = r.quads.iter().map(|quad| (quad.x, quad.y, quad.w, quad.h)).collect();
    // Two lines of 10 at twice the size: 40 high about y 50, the top at 70; baselines
    // at 54 and 34. The lines end at x 100: the first is 20 wide, the second 40.
    assert_eq!(placed, [(90.0, 62.0, 16.0, 16.0), (70.0, 42.0, 16.0, 16.0), (90.0, 42.0, 16.0, 16.0)]);
    assert!(r.quads.iter().all(|quad| quad.color == Color::rgb(0x29adff)));
}

#[test]
fn each_character_comes_from_the_first_font_of_the_chain_that_has_it() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_font("body", TextStyle::sized(32), vec![font("DejaVuSans.ttf"), font("Block.ttf")]).unwrap();
    // `A`: both fonts have one, the first wins. U+E000: only the second. U+E001: neither,
    // so the first font's sign for a missing glyph.
    text(&mut world, &r, (10.0, 90.0), "A\u{e000}\u{e001}", Some("body"));
    r.batch(&world, VIEW);
    let sizes: Vec<_> = r.quads.iter().map(|quad| (quad.w, quad.h)).collect();
    assert_eq!(sizes[0], (22.0, 24.0), "DejaVu's A at 32 pixels");
    assert_eq!(sizes[1], (26.0, 26.0), "Block's square at 32 pixels: 0.8 of the em, on the pixel grid");
    assert!(sizes[2].0 > 10.0 && sizes[2].1 > 20.0, "DejaVu's box for a missing glyph: {:?}", sizes[2]);

    // Kerning: in `AV` the V stands closer than A's advance, in `AA` it does not.
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_font("body", TextStyle::sized(32), vec![font("DejaVuSans.ttf")]).unwrap();
    text(&mut world, &r, (10.0, 90.0), "AA", Some("body"));
    text(&mut world, &r, (10.0, 40.0), "AV", Some("body"));
    r.batch(&world, VIEW);
    let lefts: Vec<_> = r.quads.iter().map(|quad| quad.x - quad.w / 2.0).collect();
    assert_eq!(lefts[0], 10.0);
    assert!(lefts[1] - lefts[0] >= 22.0, "A's advance is 21.9, and two of them do not close up: {lefts:?}");
    assert!(lefts[3] - lefts[2] < 21.0, "{lefts:?}");

    // What is measured is what is drawn, kerning and all: `AV` is narrower than `AA`,
    // and a wrap that has room for `AV AV` by its kerned width has none for `AA AA`.
    let mut measured = |r: &mut Renderer, words: &str, wrap: f32| {
        let entity = text(&mut world, r, (0.0, 0.0), words, Some("body"));
        world.insert(entity, r.wrap).unwrap();
        world.set(entity, r.wrap, "w", Value::F32(wrap)).unwrap();
        r.measure(&world, entity).unwrap()
    };
    let (aa, av) = (measured(&mut r, "AA", 0.0).0, measured(&mut r, "AV", 0.0).0);
    assert!(av < aa - 1.0, "{av} {aa}");
    let (pair, both) = (measured(&mut r, "AV AV", 0.0), measured(&mut r, "AA AA", 0.0));
    let between = (pair.0 + both.0) / 2.0;
    assert_eq!(measured(&mut r, "AV AV", between), pair, "it fits on one line");
    let broken = measured(&mut r, "AA AA", between);
    assert_eq!((broken.0, broken.1 > both.1), (aa, true), "two lines of `AA`");
}

#[test]
fn a_text_without_a_style_is_in_the_built_in_font_and_a_shadow_is_cast_in_either() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_font("block", TextStyle::sized(10), vec![font("Block.ttf")]).unwrap();
    text(&mut world, &r, (100.0, 50.0), "A", None);
    text(&mut world, &r, (100.0, 50.0), "A", Some(""));
    let cast = text(&mut world, &r, (100.0, 50.0), "A", Some("block"));
    world.insert(cast, r.shadow).unwrap();
    r.batch(&world, VIEW);
    let images: Vec<_> = r.quads.iter().map(|quad| (quad.image, quad.x, quad.y, quad.color)).collect();
    let (white, black) = (Color::rgb(0xffffff), Color::rgb(0x000000));
    assert_eq!(images[..2], [(Some(FONT), 102.5, 50.0, white); 2], "the pixel font, 5 by 8");
    // The shadow first, so under: the default is 2 right and 2 down.
    assert_eq!(images[2..], [(Some(1), 107.0, 49.0, black), (Some(1), 105.0, 51.0, white)]);
}

#[test]
fn a_style_that_cannot_be_used_is_refused_and_one_a_scene_asks_for_in_vain_is_found() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let cases = [
        (r.set_font("s", TextStyle::sized(3), vec![font("Block.ttf")]), "E1202: the text style `s` has size 3. Give a size from 4 to 200, in pixels; for larger letters set the text's `size`, which multiplies it."),
        (r.set_font("s", TextStyle::sized(201), vec![font("Block.ttf")]), "E1202: the text style `s` has size 201."),
        (r.set_font("s", TextStyle::sized(16), Vec::new()), "E1203: the text style `s` has 0 fonts. Give it one to eight font files, the first being the one most letters come from."),
        (r.set_font("s", TextStyle::sized(16), vec![font("Block.ttf"), b"<svg>".to_vec()]), "E1201: font 2 of the text style `s` is not a font the engine reads. Use a TrueType or OpenType file (.ttf or .otf); a .woff, a .woff2 and a bitmap font are not read."),
    ];
    for (result, expected) in cases {
        let error: FontError = result.unwrap_err();
        assert!(error.to_string().starts_with(expected), "{error}");
        assert_eq!(error.code(), &expected[..5]);
    }
    assert_eq!(r.missing_font(&world), None);
    text(&mut world, &r, (0.0, 0.0), "A", Some(""));
    let asked = text(&mut world, &r, (0.0, 0.0), "A", Some("title"));
    assert_eq!(r.missing_font(&world), Some((asked, "title")));
    r.set_font("title", TextStyle::sized(16), vec![font("Block.ttf")]).unwrap();
    assert_eq!(r.missing_font(&world), None);
}

#[test]
fn glyphs_fill_a_page_shelf_by_shelf_then_another_and_a_changed_style_starts_them_again() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_image("dot", 1, 1, vec![255; 4]).unwrap();
    r.set_font("big", TextStyle::sized(200), vec![font("Block.ttf")]).unwrap();
    // At 200 pixels a square is 160 wide: three to a shelf, three shelves to a page.
    // Every character a font lacks is drawn (as nothing here) and takes no room.
    text(&mut world, &r, (0.0, 90.0), "A\u{e000}BCD", Some("big"));
    r.batch(&world, VIEW);
    assert_eq!((r.quads.len(), r.pictures.len()), (2, 3), "the font, the dot, one page");

    // Twelve styles' worth of the same two squares: 24 glyphs of 160, 9 to a page.
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    for style in 0..12 {
        r.set_font(&format!("s{style}"), TextStyle::sized(200), vec![font("Block.ttf")]).unwrap();
        text(&mut world, &r, (0.0, 90.0), "A\u{e000}", Some(&format!("s{style}")));
    }
    r.batch(&world, VIEW);
    let pages: Vec<_> = r.quads.iter().map(|quad| quad.image.unwrap()).collect();
    assert_eq!(pages, [vec![1; 9], vec![2; 9], vec![3; 6]].concat());
    assert_eq!(r.quads[3].uv, part(0, 161, 160, 160), "the fourth glyph opens the second shelf");
    assert_eq!((r.pictures.len(), r.stale.as_slice()), (4, &[1, 2, 3][..]));

    // The game's filter is not the pages': glyphs are always blended when drawn larger.
    r.set_filter(Filter::Nearest);
    assert!(r.pictures[1..].iter().all(|page| page.filter == Filter::Linear));
    // A style given again (its file changed) empties every page; the next batch draws
    // what it shows afresh, from the first page on.
    r.stale.clear();
    r.set_font("s11", TextStyle::sized(100), vec![font("Block.ttf")]).unwrap();
    assert_eq!(r.stale, [1, 2, 3]);
    assert!(r.pictures[1..].iter().all(|page| page.pixels.iter().all(|byte| *byte == 0)));
    r.batch(&world, VIEW);
    assert_eq!((r.pictures.len(), r.quads[0].uv, r.quads[23].w), (4, part(0, 0, 160, 160), 80.0));
    // Memory is low: every page but the first gives its megabyte back, here and on the
    // device, and the next batch draws the same quads on pages that took theirs again.
    let (drawn, page) = (r.quads.clone(), (PAGE * PAGE * 4) as usize);
    r.stale.clear();
    assert_eq!(r.let_go(), 2 * 2 * (page - 4));
    assert_eq!(r.stale, [1, 2, 3]);
    assert_eq!(r.pictures[1..].iter().map(|page| page.pixels.len()).collect::<Vec<_>>(), [page, 4, 4]);
    assert_eq!((r.pictures[2].width, r.pictures[2].height), (1, 1));
    r.batch(&world, VIEW);
    assert_eq!(r.quads, drawn);
    assert!(r.pictures[1..].iter().all(|picture| picture.pixels.len() == page && picture.width == PAGE));
    assert_eq!(r.let_go(), 2 * 2 * (page - 4), "and again");
}
