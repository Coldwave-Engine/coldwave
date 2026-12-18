//! What a `Text` shows that the engine writes, never the world (`source`).

use super::*;

/// A `Text` whose `source` is `"fps"` shows the frame rate where its text would be: the
/// renderer's, which the window's measured one replaces while it presents; its `text` is
/// the world's and stays as it is.
#[test]
fn a_text_whose_source_is_fps_shows_the_rate_and_the_world_keeps_its_text() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let glyphs = |r: &mut Renderer, world: &World| {
        r.batch(world, VIEW);
        r.quads.iter().map(|quad| (quad.x, quad.y, quad.uv)).collect::<Vec<_>>()
    };
    let label = thing(&mut world, &r, (40.0, 20.0), "Text", &[("text", text("60"))]);
    let sixty = glyphs(&mut r, &world);
    world.set(label, r.text, "text", text("FPS")).unwrap();
    world.set(label, r.text, "source", text("fps")).unwrap();
    assert_eq!(glyphs(&mut r, &world), sixty, "60 until a rate is set");
    r.set_rate(144);
    world.set(label, r.text, "source", text("")).unwrap();
    world.set(label, r.text, "text", text("144")).unwrap();
    let measured = glyphs(&mut r, &world);
    world.set(label, r.text, "text", text("FPS")).unwrap();
    world.set(label, r.text, "source", text("fps")).unwrap();
    assert_eq!(glyphs(&mut r, &world), measured);
    assert_eq!(world.get(label, r.text, "text").unwrap(), text("FPS"));
}

/// A `Text` whose `source` is `"error"` shows the error that stopped the game, as the
/// fatal card says it (`fatal`); its `text` stays the world's.
#[test]
fn a_text_whose_source_is_error_shows_the_error_and_the_world_keeps_its_text() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let glyphs = |r: &mut Renderer, world: &World| {
        r.batch(world, VIEW);
        r.quads.iter().map(|quad| (quad.x, quad.y, quad.uv)).collect::<Vec<_>>()
    };
    let label = thing(&mut world, &r, (40.0, 20.0), "Text", &[("text", text("E0302 jammed"))]);
    let said = glyphs(&mut r, &world);
    world.set(label, r.text, "text", text("")).unwrap();
    world.set(label, r.text, "source", text("error")).unwrap();
    assert_eq!(glyphs(&mut r, &world), [], "nothing until an error is set");
    r.set_error("E0302 jammed");
    assert_eq!(glyphs(&mut r, &world), said);
    assert_eq!(glyphs(&mut r, &world), said, "and again, the next frame");
    assert_eq!(world.get(label, r.text, "text").unwrap(), text(""));
}
