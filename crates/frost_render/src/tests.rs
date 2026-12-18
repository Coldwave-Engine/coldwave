//! The renderer's batch, without a graphics device: what quads a world becomes.

use super::*;
use frost_core::{Schema, Value};

/// A frame of 320 by 180 units with the origin at its bottom-left corner.
const VIEW: Camera = Camera { left: 0.0, right: 320.0, bottom: 0.0, top: 180.0 };

#[path = "said_tests.rs"]
mod said;

fn rect(world: &mut World, r: &Renderer, at: (f32, f32), size: (f32, f32), color: i32, layer: i32) -> Entity {
    let e = world.spawn();
    world.insert(e, r.transform).unwrap();
    world.insert(e, r.rect).unwrap();
    world.set(e, r.transform, "x", Value::F32(at.0)).unwrap();
    world.set(e, r.transform, "y", Value::F32(at.1)).unwrap();
    world.set(e, r.rect, "w", Value::F32(size.0)).unwrap();
    world.set(e, r.rect, "h", Value::F32(size.1)).unwrap();
    world.set(e, r.rect, "color", Value::I32(color)).unwrap();
    world.set(e, r.rect, "layer", Value::I32(layer)).unwrap();
    e
}

#[test]
fn an_entity_with_both_components_becomes_one_quad() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    rect(&mut world, &r, (120.0, 118.0), (36.0, 24.0), 0xf2364b, 0);
    r.batch(&world, VIEW);
    assert_eq!(r.quads, [Quad::flat(120.0, 118.0, 36.0, 24.0, Color::rgb(0xf2364b))]);
}

#[test]
fn an_entity_missing_either_component_is_not_drawn() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let only_transform = world.spawn();
    world.insert(only_transform, r.transform).unwrap();
    let only_rect = world.spawn();
    world.insert(only_rect, r.rect).unwrap();
    r.batch(&world, VIEW);
    assert!(r.quads.is_empty());
}

#[test]
fn quads_are_ordered_by_layer_then_by_entity_slot() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let front = rect(&mut world, &r, (0.0, 0.0), (1.0, 1.0), 0x000003, 5);
    let gone = rect(&mut world, &r, (0.0, 0.0), (1.0, 1.0), 0x000009, 0);
    rect(&mut world, &r, (0.0, 0.0), (1.0, 1.0), 0x000001, 0);
    rect(&mut world, &r, (0.0, 0.0), (1.0, 1.0), 0x000002, 0);
    rect(&mut world, &r, (0.0, 0.0), (1.0, 1.0), 0x000000, -1);
    let blues = |r: &Renderer| r.quads.iter().map(|q| q.color.b).collect::<Vec<_>>();

    r.batch(&world, VIEW);
    assert_eq!(blues(&r), [0, 9, 1, 2, 3]);

    // A despawn reorders the packed rows; the batch order must not follow them.
    world.despawn(gone);
    r.batch(&world, VIEW);
    assert_eq!(blues(&r), [0, 1, 2, 3]);

    world.set(front, r.rect, "layer", Value::I32(-2)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(blues(&r), [3, 0, 1, 2]);
}

#[test]
fn a_clone_of_the_world_gives_the_same_batch() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    rect(&mut world, &r, (1.0, 2.0), (3.0, 4.0), 0x123456, 0);
    r.batch(&world, VIEW);
    let first = r.quads.clone();
    r.batch(&world.clone(), VIEW);
    assert_eq!(r.quads, first);
}

#[test]
fn the_component_names_can_only_be_declared_once() {
    let mut world = World::new();
    Renderer::new(&mut world).unwrap();
    assert_eq!(Renderer::new(&mut world).unwrap_err().code(), "E0001");
}

#[test]
fn rotation_turns_a_rectangle_and_a_sprite_about_their_centres_and_leaves_text_upright() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_image("dot.png", 2, 2, vec![255; 16]).unwrap();
    let bar = rect(&mut world, &r, (10.0, 10.0), (8.0, 2.0), 0x000001, 0);
    world.insert(bar, r.text).unwrap();
    world.set(bar, r.text, "text", text("a")).unwrap();
    let dot = thing(&mut world, &r, (30.0, 10.0), "Sprite", &[("image", text("dot.png"))]);
    let plain = rect(&mut world, &r, (50.0, 10.0), (8.0, 2.0), 0x000002, 0);
    for entity in [bar, dot] {
        world.insert(entity, r.rotation.unwrap()).unwrap();
        world.set(entity, r.rotation.unwrap(), "angle", Value::F32(90.0)).unwrap();
    }
    r.batch(&world, VIEW);
    let quarter = std::f32::consts::FRAC_PI_2;
    let turns: Vec<(f32, f32, f32)> = r.quads.iter().map(|quad| (quad.x, quad.w, quad.rotation)).collect();
    // The bar, its letter, the other bar, then the sprite (layer 0, by entity).
    assert_eq!(turns[0], (10.0, 8.0, quarter), "turned where it stands: the size is as written");
    assert_eq!(turns[1].2, 0.0, "text is not turned");
    assert!(turns.contains(&(30.0, 2.0, quarter)), "{turns:?}");
    assert!(turns.contains(&(50.0, 8.0, 0.0)), "no Rotation, no turn: {turns:?}");
    assert!(world.is_alive(plain));
}

#[test]
fn a_pivot_is_the_point_that_stands_on_the_transform_and_that_rotation_turns_about() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    // A bar 20 long held by its left end, at (50, 50).
    let arm = rect(&mut world, &r, (50.0, 50.0), (20.0, 4.0), 0x000001, 0);
    world.insert(arm, r.pivot).unwrap();
    world.set(arm, r.pivot, "x", Value::F32(-10.0)).unwrap();
    world.insert(arm, r.rotation.unwrap()).unwrap();
    r.batch(&world, VIEW);
    assert_eq!((r.quads[0].x, r.quads[0].y), (60.0, 50.0), "its left end is on the transform");
    world.set(arm, r.rotation.unwrap(), "angle", Value::F32(90.0)).unwrap();
    r.batch(&world, VIEW);
    let (x, y) = (r.quads[0].x, r.quads[0].y);
    assert!((x - 50.0).abs() < 1e-4 && (y - 60.0).abs() < 1e-4, "turned up about that end: {x}, {y}");
    assert_eq!(r.quads[0].rotation, std::f32::consts::FRAC_PI_2);
}

#[test]
fn entities_that_sort_by_height_draw_the_lower_one_in_front() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    // Made in this order: a low one, a high one, a floor that does not sort, and a
    // tall one whose feet are far below its middle.
    let low = rect(&mut world, &r, (10.0, 20.0), (4.0, 4.0), 0x000001, 0);
    let high = rect(&mut world, &r, (10.0, 60.0), (4.0, 4.0), 0x000002, 0);
    let _floor = rect(&mut world, &r, (10.0, 5.0), (4.0, 4.0), 0x000003, 0);
    let tall = rect(&mut world, &r, (10.0, 50.0), (4.0, 80.0), 0x000004, 0);
    let above = rect(&mut world, &r, (10.0, 90.0), (4.0, 4.0), 0x000005, 1);
    for entity in [low, high, tall, above] {
        world.insert(entity, r.y_sort).unwrap();
    }
    world.set(tall, r.y_sort, "foot", Value::F32(-40.0)).unwrap();
    let order = |r: &mut Renderer, world: &World| {
        r.batch(world, VIEW);
        r.quads.iter().map(|quad| quad.color.b).collect::<Vec<_>>()
    };
    // The floor first; then by the height of the feet, highest first: 60, 20, 10.
    // The layer still decides before any of it.
    assert_eq!(order(&mut r, &world), [3, 2, 1, 4, 5]);
    world.set(low, r.transform, "y", Value::F32(70.0)).unwrap();
    assert_eq!(order(&mut r, &world), [3, 1, 2, 4, 5], "it walked behind the other");
}

#[test]
fn scale_grows_what_an_entity_draws_about_the_point_on_its_transform() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let bar = rect(&mut world, &r, (50.0, 50.0), (20.0, 4.0), 0x000001, 0);
    world.insert(bar, r.scale.unwrap()).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(r.quads[0], Quad::flat(50.0, 50.0, 20.0, 4.0, Color::rgb(1)), "1 by 1 changes nothing");
    world.set(bar, r.scale.unwrap(), "x", Value::F32(2.0)).unwrap();
    world.set(bar, r.scale.unwrap(), "y", Value::F32(0.5)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!((r.quads[0].x, r.quads[0].w, r.quads[0].h), (50.0, 40.0, 2.0), "about its centre");
    // Held by its left end, it grows away from that end, which stays where it was.
    world.insert(bar, r.pivot).unwrap();
    world.set(bar, r.pivot, "x", Value::F32(-10.0)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!((r.quads[0].x, r.quads[0].w), (70.0, 40.0));
    // Below 0 mirrors: the bar now lies to the left of the point.
    world.set(bar, r.scale.unwrap(), "x", Value::F32(-1.0)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!((r.quads[0].x, r.quads[0].w), (40.0, -20.0));

    // A text's letters keep their places in the word as it grows from its start.
    let word = world.spawn();
    world.insert(word, r.transform).unwrap();
    world.insert(word, r.text).unwrap();
    world.set(word, r.transform, "x", Value::F32(100.0)).unwrap();
    world.set(word, r.text, "text", Value::Str("AB".into())).unwrap();
    world.despawn(bar);
    r.batch(&world, VIEW);
    let plain: Vec<Quad> = r.quads.clone();
    world.insert(word, r.scale.unwrap()).unwrap();
    world.set(word, r.scale.unwrap(), "x", Value::F32(3.0)).unwrap();
    world.set(word, r.scale.unwrap(), "y", Value::F32(3.0)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(r.quads.len(), plain.len());
    for (grown, plain) in r.quads.iter().zip(&plain) {
        assert_eq!(
            (grown.x - 100.0, grown.y, grown.w),
            ((plain.x - 100.0) * 3.0, plain.y * 3.0, plain.w * 3.0)
        );
    }
}

#[test]
fn blend_says_how_much_an_entity_is_added_to_what_is_behind() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let plain = rect(&mut world, &r, (10.0, 10.0), (4.0, 4.0), 0x000001, 0);
    let glow = rect(&mut world, &r, (20.0, 10.0), (4.0, 4.0), 0x000002, 1);
    let half = rect(&mut world, &r, (30.0, 10.0), (4.0, 4.0), 0x000003, 2);
    world.insert(glow, r.blend).unwrap();
    world.insert(half, r.blend).unwrap();
    world.set(half, r.blend, "add", Value::F32(0.5)).unwrap();
    r.batch(&world, VIEW);
    let adds: Vec<f32> = r.quads.iter().map(|quad| quad.add).collect();
    assert_eq!(adds, [0.0, 1.0, 0.5], "no Blend covers; Blend alone adds; a value mixes");
    world.set(half, r.blend, "add", Value::F32(7.0)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(r.quads[2].add, 1.0, "above 1 is 1");
    assert!(world.is_alive(plain));
}

#[test]
fn a_shadow_draws_a_text_twice_the_moved_copy_under_it_in_the_shadow_s_colour() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let word =
        thing(&mut world, &r, (40.0, 20.0), "Text", &[("text", text("ab")), ("color", Value::I32(0xff0000))]);
    r.batch(&world, VIEW);
    let plain: Vec<(f32, f32)> = r.quads.iter().map(|quad| (quad.x, quad.y)).collect();
    assert_eq!(plain.len(), 2);

    world.insert(word, r.shadow).unwrap();
    world.set(word, r.shadow, "color", Value::I32(0x000080)).unwrap();
    world.set(word, r.shadow, "x", Value::F32(3.0)).unwrap();
    r.batch(&world, VIEW);
    let drawn: Vec<(f32, f32, u8, u8)> =
        r.quads.iter().map(|quad| (quad.x, quad.y, quad.color.r, quad.color.b)).collect();
    // The shadow's two letters first, 3 right and the default 2 down, then the text's.
    assert_eq!(
        drawn,
        [
            (plain[0].0 + 3.0, plain[0].1 - 2.0, 0, 128),
            (plain[1].0 + 3.0, plain[1].1 - 2.0, 0, 128),
            (plain[0].0, plain[0].1, 255, 0),
            (plain[1].0, plain[1].1, 255, 0),
        ]
    );
}

#[test]
fn opacity_scales_the_alpha_of_all_an_entity_draws_and_none_hides_it() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let plain = rect(&mut world, &r, (10.0, 10.0), (4.0, 4.0), 0x000001, 0);
    let ghost = rect(&mut world, &r, (20.0, 10.0), (4.0, 4.0), 0x000002, 1);
    world.insert(ghost, r.text).unwrap();
    world.set(ghost, r.text, "text", text("ab")).unwrap();
    world.insert(ghost, r.opacity).unwrap();
    let alphas = |r: &mut Renderer, world: &World| {
        r.batch(world, VIEW);
        r.quads.iter().map(|quad| quad.color.a).collect::<Vec<u8>>()
    };
    assert_eq!(alphas(&mut r, &world), [255, 255, 255, 255], "the default is all of it");

    world.set(ghost, r.opacity, "alpha", Value::F32(0.5)).unwrap();
    assert_eq!(alphas(&mut r, &world), [255, 128, 128, 128], "the rectangle and both letters, not the other");
    world.set(ghost, r.opacity, "alpha", Value::F32(7.0)).unwrap();
    assert_eq!(alphas(&mut r, &world), [255, 255, 255, 255], "above 1 is 1");

    // Hidden: no quads at all, and the entity is still in the world.
    for none in [0.0, -1.0] {
        world.set(ghost, r.opacity, "alpha", Value::F32(none)).unwrap();
        r.batch(&world, VIEW);
        assert_eq!(r.quads, [Quad::flat(10.0, 10.0, 4.0, 4.0, Color::rgb(1))]);
    }
    assert!(world.is_alive(ghost) && world.is_alive(plain));
}

#[test]
fn what_an_entity_inherits_multiplies_its_own_opacity_and_scale() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let node = rect(&mut world, &r, (10.0, 10.0), (4.0, 4.0), 0x000001, 0);
    // The interface declares it; the renderer only knows its name.
    let one = Value::F32(1.0);
    let inherit = Schema::new(INHERIT).field("alpha", one.clone()).field("x", one.clone()).field("y", one);
    let inherit = world.declare(inherit).unwrap();
    world.insert(node, inherit).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(r.quads, [Quad::flat(10.0, 10.0, 4.0, 4.0, Color::rgb(1))], "nothing inherited yet");
    // Half of what it is in, and with no `Opacity` or `Scale` of its own.
    for (field, value) in [("alpha", 0.5), ("x", 2.0), ("y", 3.0)] {
        world.set(node, inherit, field, Value::F32(value)).unwrap();
    }
    r.batch(&world, VIEW);
    let half = Color { a: 128, ..Color::rgb(1) };
    assert_eq!(r.quads, [Quad::flat(10.0, 10.0, 8.0, 12.0, half)]);
    // On top of its own.
    world.insert(node, r.opacity).unwrap();
    world.insert(node, r.scale.unwrap()).unwrap();
    world.set(node, r.opacity, "alpha", Value::F32(0.5)).unwrap();
    world.set(node, r.scale.unwrap(), "x", Value::F32(0.5)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(r.quads, [Quad::flat(10.0, 10.0, 4.0, 12.0, Color { a: 64, ..Color::rgb(1) })]);
    // Hidden by what it is in, whatever its own opacity says.
    world.set(node, inherit, "alpha", Value::F32(0.0)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(r.quads, []);
}

/// Spawns an entity at `at` with one component whose fields are set as given.
fn thing(
    world: &mut World,
    r: &Renderer,
    at: (f32, f32),
    component: &str,
    fields: &[(&str, Value)],
) -> Entity {
    let e = world.spawn();
    world.insert(e, r.transform).unwrap();
    world.set(e, r.transform, "x", Value::F32(at.0)).unwrap();
    world.set(e, r.transform, "y", Value::F32(at.1)).unwrap();
    let component = world.component(component).unwrap();
    world.insert(e, component).unwrap();
    for (field, value) in fields {
        world.set(e, component, field, value.clone()).unwrap();
    }
    e
}

fn text(value: &str) -> Value {
    Value::Str(value.to_owned())
}

#[test]
fn a_sprite_shows_its_picture_or_a_part_of_it_at_its_own_size_or_a_given_one() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_image("sheet.png", 8, 4, vec![0; 8 * 4 * 4]).unwrap();
    thing(&mut world, &r, (10.0, 20.0), "Sprite", &[("image", text("sheet.png"))]);
    let part = [("src_x", 4), ("src_y", 2), ("src_w", 2), ("src_h", 1)].map(|(f, v)| (f, Value::I32(v)));
    let mut fields =
        vec![("image", text("sheet.png")), ("w", Value::F32(16.0)), ("tint", Value::I32(0xf2364b))];
    fields.extend(part);
    fields.extend([("flip_x", Value::Bool(true)), ("flip_y", Value::Bool(true))]);
    thing(&mut world, &r, (0.0, 0.0), "Sprite", &fields);
    r.batch(&world, VIEW);
    let whole = Quad { image: Some(1), ..Quad::flat(10.0, 20.0, 8.0, 4.0, Color::rgb(0xffffff)) };
    // The part is 2 by 1 pixels at 4, 2: given a width, it keeps its own height.
    let mirrored = Quad {
        image: Some(1),
        uv: [0.75, 0.75, 0.5, 0.5],
        ..Quad::flat(0.0, 0.0, 16.0, 1.0, Color::rgb(0xf2364b))
    };
    assert_eq!(r.quads, [whole, mirrored]);
}

#[test]
fn a_sprite_with_no_picture_draws_nothing_and_an_unknown_one_is_reported() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    thing(&mut world, &r, (0.0, 0.0), "Sprite", &[]);
    assert_eq!(r.missing_image(&world), None, "an empty name is not a picture");
    let lost = thing(&mut world, &r, (0.0, 0.0), "Sprite", &[("image", text("lost.png"))]);
    assert_eq!(r.missing_image(&world), Some((lost, "lost.png", "sprite")));
    r.batch(&world, VIEW);
    assert!(r.quads.is_empty());
    r.set_image("lost.png", 1, 1, vec![255; 4]).unwrap();
    assert_eq!(r.missing_image(&world), None);
    assert_eq!(r.set_image("bad.png", 2, 2, vec![0; 3]).unwrap_err().code(), "E0207");
    assert_eq!(r.set_image("bad.png", 0, 2, vec![]).unwrap_err().code(), "E0203");
}

#[test]
fn text_is_one_quad_a_glyph_from_the_font_and_layers_order_all_three_kinds() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_image("dot.png", 1, 1, vec![255; 4]).unwrap();
    let label = [
        ("text", text("7 up")),
        ("size", Value::I32(2)),
        ("color", Value::I32(0xd9b98a)),
        ("layer", Value::I32(1)),
    ];
    thing(&mut world, &r, (100.0, 50.0), "Text", &label);
    thing(&mut world, &r, (0.0, 0.0), "Sprite", &[("image", text("dot.png")), ("layer", Value::I32(2))]);
    rect(&mut world, &r, (0.0, 0.0), (1.0, 1.0), 0x000001, 0);
    r.batch(&world, VIEW);
    let images: Vec<_> = r.quads.iter().map(|quad| quad.image).collect();
    // The rectangle, three glyphs (the space draws nothing), then the sprite.
    assert_eq!(images, [None, Some(FONT), Some(FONT), Some(FONT), Some(1)]);
    assert!(r.quads[1].x < r.quads[2].x && r.quads[2].x < r.quads[3].x, "glyphs keep their order");
    assert_eq!((r.quads[1].w, r.quads[1].h, r.quads[1].color), (10.0, 16.0, Color::rgb(0xd9b98a)));
}

#[test]
fn a_text_is_broken_at_its_wrap_and_measured_as_it_is_drawn() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let words = thing(&mut world, &r, (100.0, 50.0), "Text", &[("text", text("ab cd ef"))]);
    // Eight letters, 6 from one to the next and the last 5 wide; one line of 8.
    assert_eq!(r.measure(&world, words), Some((47.0, 8.0)));
    world.set(words, r.text, "size", Value::I32(2)).unwrap();
    assert_eq!(r.measure(&world, words), Some((94.0, 16.0)));
    // A width of 70 units is 35 font pixels at this size: `ab cd` fits (29), `ef` does not.
    world.insert(words, r.wrap).unwrap();
    world.set(words, r.wrap, "w", Value::F32(70.0)).unwrap();
    assert_eq!(r.measure(&world, words), Some((58.0, 36.0)), "two lines, 10 apart");
    r.batch(&world, VIEW);
    let rows: Vec<f32> = r.quads.iter().map(|quad| quad.y).collect();
    assert_eq!(rows, [60.0, 60.0, 60.0, 60.0, 40.0, 40.0], "four glyphs above two");
    // The second line is placed by `align` like the first: both about x 100.
    assert_eq!((r.quads[0].x, r.quads[4].x), (76.0, 94.0));
    // No width is no wrap, and an entity with no text has no size.
    world.set(words, r.wrap, "w", Value::F32(0.0)).unwrap();
    assert_eq!(r.measure(&world, words), Some((94.0, 16.0)));
    let bare = world.spawn();
    assert_eq!(r.measure(&world, bare), None);
}

#[test]
fn the_camera_moves_and_scales_the_world_about_the_middle_of_the_frame_and_not_the_screen() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    rect(&mut world, &r, (100.0, 50.0), (10.0, 20.0), 0x000001, 0);
    let hud = rect(&mut world, &r, (8.0, 172.0), (4.0, 4.0), 0x000002, 1);
    world.insert(hud, r.screen).unwrap();
    r.batch(&world, VIEW);
    let plain = r.quads.clone();
    assert_eq!(plain[0], Quad::flat(100.0, 50.0, 10.0, 20.0, Color::rgb(1)), "no camera: as before");

    // A camera at the middle of the frame with no zoom changes nothing.
    let eye = thing(&mut world, &r, (160.0, 90.0), "Camera", &[]);
    r.batch(&world, VIEW);
    assert_eq!(r.quads, plain);

    world.set(eye, r.transform, "x", Value::F32(110.0)).unwrap();
    world.set(eye, r.transform, "y", Value::F32(60.0)).unwrap();
    world.set(eye, r.camera, "zoom", Value::F32(3.0)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(
        r.quads[0],
        Quad::flat(130.0, 60.0, 30.0, 60.0, Color::rgb(1)),
        "ten left and below, three times"
    );
    assert_eq!(r.quads[1], plain[1], "what is on the screen stays where it is");

    // A zoom that is not above 0 is 1, and a camera with no Transform is not one.
    world.set(eye, r.camera, "zoom", Value::F32(0.0)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(r.quads[0], Quad::flat(150.0, 80.0, 10.0, 20.0, Color::rgb(1)));
    let bare = world.spawn();
    world.insert(bare, r.camera).unwrap();
    world.despawn(eye);
    r.batch(&world, VIEW);
    assert_eq!(r.quads, plain);
}

#[test]
fn a_shape_is_one_quad_that_says_what_it_is_and_is_hit_only_where_it_draws() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let fields = [
        ("w", Value::F32(40.0)),
        ("h", Value::F32(40.0)),
        ("width", Value::F32(4.0)),
        ("to", Value::F32(180.0)),
    ];
    let ring = thing(&mut world, &r, (100.0, 100.0), "Shape", &fields);
    r.batch(&world, VIEW);
    let shape = r.quads[0].shape.expect("a shape");
    assert_eq!((shape.kind, shape.width, shape.to), (frost_gfx::ShapeKind::Ring, 4.0, std::f32::consts::PI));
    // The band's upper half is drawn; its middle, and its lower half, are not.
    let mut at =
        |point| r.under(&world, VIEW, point).iter().map(|hit| (hit.entity, hit.drawn)).collect::<Vec<_>>();
    assert_eq!(at((100.0, 118.5)), [(ring, Drawn::Shape)]);
    assert!(at((100.0, 100.0)).is_empty(), "the ring's middle");
    assert!(at((100.0, 81.5)).is_empty(), "its lower half is cut away");
}

#[test]
fn a_sprite_that_repeats_shows_its_picture_again_past_its_edge() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_image("belt.png", 16, 8, vec![255; 16 * 8 * 4]).unwrap();
    // Twice the picture's width, scrolled 4 pixels in.
    let fields = [("image", text("belt.png")), ("src_x", Value::I32(4)), ("src_w", Value::I32(32))];
    let belt = thing(&mut world, &r, (100.0, 100.0), "Sprite", &fields);
    r.batch(&world, VIEW);
    assert!(!r.quads[0].wrap, "without Repeat the edge stretches, as before");
    let repeat = world.component("Repeat").unwrap();
    world.insert(belt, repeat).unwrap();
    r.batch(&world, VIEW);
    let quad = r.quads[0];
    assert!(quad.wrap);
    assert_eq!((quad.w, quad.uv[0], quad.uv[2]), (32.0, 0.25, 2.25));
    // A point past the picture's edge is the picture's own pixel again.
    assert_eq!(r.under(&world, VIEW, (110.0, 100.0)).len(), 1);
}

#[test]
fn a_scaled_tilemap_draws_every_tile_its_scaled_grid_shows() {
    // A 2D port's floor: an 8 by 8 map of 32-unit tiles at Scale 0.5 is 128 units
    // square on screen, all of it in a 320 by 180 view. Culled by its unscaled grid it
    // showed one row.
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_image("floor.png", 32, 32, vec![255; 32 * 32 * 4]).unwrap();
    let rows = "########\n".repeat(8);
    let map = [
        ("image", text("floor.png")),
        ("legend", text("#")),
        ("rows", text(&rows)),
        ("tile", Value::I32(32)),
    ];
    let floor = thing(&mut world, &r, (100.0, 20.0), "Tilemap", &map);
    let scale = world.component("Scale").unwrap();
    world.insert(floor, scale).unwrap();
    for field in ["x", "y"] {
        world.set(floor, scale, field, Value::F32(0.5)).unwrap();
    }
    r.batch(&world, VIEW);
    assert_eq!(r.quads.len(), 64, "every tile of the map is in view");
    // And the tile under a point is found in the scaled grid: 16 units a tile on screen.
    let hits = r.under(&world, VIEW, (100.0 + 16.0 * 5.5, 20.0 + 16.0 * 6.5));
    assert_eq!(hits[0].cell, Some((5, 1)), "column 5; up 6 is the second line of 8");
    // Mirrored, and grown past the view: still only what the view shows.
    world.set(floor, scale, "x", Value::F32(-0.5)).unwrap();
    r.batch(&world, VIEW);
    // It now runs left from x 100 to -28: its last column, from -28 to -12, is out of view.
    assert_eq!(r.quads.len(), 56, "a mirrored map is seen the other side of its place");
    world.set(floor, scale, "x", Value::F32(4.0)).unwrap();
    world.set(floor, scale, "y", Value::F32(4.0)).unwrap();
    r.batch(&world, VIEW);
    // 128 units a tile: x from 100 to 1124 meets the view's 320 in two columns; y from 20
    // up meets its 180 in two rows.
    assert_eq!(r.quads.len(), 4, "only the tiles in view");
    world.set(floor, scale, "x", Value::F32(0.0)).unwrap();
    r.batch(&world, VIEW);
    assert!(r.quads.is_empty(), "a map scaled to nothing draws nothing");
}

#[test]
fn a_tilemap_draws_the_tiles_its_legend_names_from_the_bottom_left_and_only_those_in_view() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    // A tileset of 2 by 2 cells of 16 pixels.
    r.set_image("tiles.png", 32, 32, vec![0; 32 * 32 * 4]).unwrap();
    let map = [
        ("image", text("tiles.png")),
        ("legend", text("#=^")),
        ("rows", text(".C\n=#^\n")),
        ("layer", Value::I32(-1)),
    ];
    let level = thing(&mut world, &r, (32.0, 16.0), "Tilemap", &map);
    assert_eq!(r.image_names(&world).collect::<Vec<_>>(), ["tiles.png"]);
    r.batch(&world, VIEW);
    let tile = |x, y, uv| Quad { image: Some(1), uv, ..Quad::flat(x, y, 16.0, 16.0, Color::rgb(0xffffff)) };
    // The bottom row, left to right: `=` is cell 1, `#` cell 0, `^` cell 2 (second row).
    let bottom = [
        tile(40.0, 24.0, [0.5, 0.0, 1.0, 0.5]),
        tile(56.0, 24.0, [0.0, 0.0, 0.5, 0.5]),
        tile(72.0, 24.0, [0.0, 0.5, 0.5, 1.0]),
    ];
    assert_eq!(r.quads, bottom, "`.` and `C` are not in the legend and draw nothing");

    // A camera far to the right sees none of it; one at its last tile, zoomed, that one.
    let eye = thing(&mut world, &r, (1000.0, 24.0), "Camera", &[]);
    r.batch(&world, VIEW);
    assert!(r.quads.is_empty());
    world.set(eye, r.transform, "x", Value::F32(72.0)).unwrap();
    world.set(eye, r.camera, "zoom", Value::F32(20.0)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(r.quads, [Quad { x: 160.0, y: 90.0, w: 320.0, h: 320.0, ..bottom[2] }]);

    // On the screen the camera is nothing to it. A picture that was not handed over
    // is reported as the tilemap's.
    world.insert(level, r.screen).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(r.quads, bottom);
    world.set(level, r.tilemap, "image", text("gone.png")).unwrap();
    assert_eq!(r.missing_image(&world), Some((level, "gone.png", "tilemap")));
}

#[test]
fn the_filter_holds_for_every_picture_but_the_font() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_image("a.png", 1, 1, vec![255; 4]).unwrap();
    r.set_filter(Filter::Linear);
    r.set_image("b.png", 1, 1, vec![255; 4]).unwrap();
    let filters: Vec<_> = r.pictures.iter().map(|picture| picture.filter).collect();
    assert_eq!(filters, [Filter::Nearest, Filter::Linear, Filter::Linear]);
}

#[test]
fn what_is_under_a_point_is_what_is_drawn_there_the_one_in_front_first() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    // Two pixels side by side: the left one clear, the right one solid.
    r.set_image("half.png", 2, 1, vec![0, 0, 0, 0, 255, 255, 255, 255]).unwrap();
    let wall = rect(&mut world, &r, (100.0, 100.0), (40.0, 40.0), 0x202020, 0);
    let fields = [("image", text("half.png")), ("w", Value::F32(20.0)), ("h", Value::F32(10.0))];
    let coin = thing(&mut world, &r, (100.0, 100.0), "Sprite", &fields);
    world.set(coin, r.sprite, "layer", Value::I32(1)).unwrap();
    // How much of the frame each fills is asked in a test of its own.
    let hit = |entity, drawn, layer| Hit {
        entity,
        drawn,
        layer,
        alpha: 255,
        picture: Some(255),
        added: false,
        cell: None,
        fills: 0.0,
        bounds: [0.0; 4],
        turned: None,
    };
    let under = |r: &mut Renderer, world: &World, at| -> Vec<Hit> {
        let plain = |hit| Hit { fills: 0.0, bounds: [0.0; 4], turned: None, ..hit };
        r.under(world, VIEW, at).into_iter().map(plain).collect()
    };

    // On the sprite's solid half both are there, and the sprite is in front.
    let both = under(&mut r, &world, (105.0, 100.0));
    assert_eq!(both, [hit(coin, Drawn::Sprite, 1), hit(wall, Drawn::Rect, 0)]);
    // Its clear half draws nothing: only the wall.
    assert_eq!(under(&mut r, &world, (95.0, 100.0)), [hit(wall, Drawn::Rect, 0)]);
    // A box over that half takes the sprite all the same: boxes know no clear pixel.
    let boxed: Vec<_> =
        r.within(&world, VIEW, [92.0, 98.0, 96.0, 102.0]).iter().map(|hit| hit.entity).collect();
    assert_eq!(boxed, [coin, wall]);
    // Flipped, the halves change sides.
    world.set(coin, r.sprite, "flip_x", Value::Bool(true)).unwrap();
    assert_eq!(under(&mut r, &world, (95.0, 100.0))[0], hit(coin, Drawn::Sprite, 1));
    assert_eq!(under(&mut r, &world, (140.0, 100.0)), []);

    // A turned rectangle is hit where it is after the turn; opacity is in the answer.
    let bar = rect(&mut world, &r, (200.0, 50.0), (40.0, 4.0), 0xffffff, 0);
    world.insert(bar, r.rotation.unwrap()).unwrap();
    world.set(bar, r.rotation.unwrap(), "angle", Value::F32(90.0)).unwrap();
    world.insert(bar, r.opacity).unwrap();
    world.set(bar, r.opacity, "alpha", Value::F32(0.5)).unwrap();
    assert_eq!(under(&mut r, &world, (215.0, 50.0)), []);
    assert_eq!(under(&mut r, &world, (200.0, 65.0)), [Hit { alpha: 128, ..hit(bar, Drawn::Rect, 0) }]);

    // A letter is a hit where its ink is, and the entity is named once however many
    // letters there are.
    let fields = [("text", text("HHHH")), ("size", Value::I32(4))];
    let label = thing(&mut world, &r, (20.0, 150.0), "Text", &fields);
    let inked = (0..64).flat_map(|x| (0..40).map(move |y| (10.0 + x as f32, 140.0 + y as f32)));
    let found: Vec<Vec<Hit>> =
        inked.map(|at| under(&mut r, &world, at)).filter(|hits| !hits.is_empty()).collect();
    assert!(found.len() > 8, "{}", found.len());
    assert!(found.iter().all(|hits| hits == &[hit(label, Drawn::Text, 0)]));
}

#[test]
fn an_entity_that_is_a_sprite_and_a_map_is_named_for_each_where_each_draws() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    r.set_image("solid.png", 16, 16, vec![255; 16 * 16 * 4]).unwrap();
    // One tile of 16 from 100, 100 up and right, and a sprite of 16 centred on 100, 100.
    let map = [("image", text("solid.png")), ("legend", text("#")), ("rows", text("#\n"))];
    let both = thing(&mut world, &r, (100.0, 100.0), "Tilemap", &map);
    world.insert(both, r.sprite).unwrap();
    world.set(both, r.sprite, "image", text("solid.png")).unwrap();
    // Each is 16 by 16 of a frame of 320 by 180; the tile is the map's only one.
    let fills = 256.0 / (320.0 * 180.0);
    let hit = |drawn| Hit {
        entity: both,
        drawn,
        layer: 0,
        alpha: 255,
        picture: Some(255),
        added: false,
        cell: (drawn == Drawn::Tilemap).then_some((0, 0)),
        fills,
        // The box each is drawn in: the tile up and right of the point, the sprite about it.
        bounds: if drawn == Drawn::Tilemap {
            [100.0, 100.0, 116.0, 116.0]
        } else {
            [92.0, 92.0, 108.0, 108.0]
        },
        turned: None,
    };
    assert_eq!(r.under(&world, VIEW, (112.0, 112.0)), [hit(Drawn::Tilemap)]);
    assert_eq!(r.under(&world, VIEW, (95.0, 95.0)), [hit(Drawn::Sprite)]);
    // Where both draw, the tile was made later and is in front.
    assert_eq!(r.under(&world, VIEW, (104.0, 104.0)), [hit(Drawn::Tilemap), hit(Drawn::Sprite)]);
}

#[test]
fn a_hit_says_which_tile_how_clear_its_picture_is_and_how_much_of_the_frame_it_fills() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    // Two tiles of 8: the first solid, the second half clear all over.
    let mut pixels = vec![255; 16 * 8 * 4];
    (0..8 * 8).for_each(|at| pixels[(at / 8 * 16 + 8 + at % 8) * 4 + 3] = 128);
    r.set_image("tiles.png", 16, 8, pixels).unwrap();
    // Forty columns and three rows from the frame's corner: the first line is the top.
    let rows = format!("{0}\n{1}\n{0}\n", "#".repeat(40), "#o".repeat(20));
    let map = [("image", text("tiles.png")), ("legend", text("#o")), ("rows", text(&rows))];
    let ground = thing(&mut world, &r, (0.0, 0.0), "Tilemap", &map);
    world.set(ground, r.tilemap, "tile", Value::I32(8)).unwrap();
    let at = |r: &mut Renderer, world: &World, x, y| r.under(world, VIEW, (x, y))[0];
    let low = at(&mut r, &world, 20.0, 4.0);
    assert_eq!((low.cell, low.picture, low.alpha), (Some((2, 2)), Some(255), 255));
    let clear = at(&mut r, &world, 28.0, 12.0);
    assert_eq!((clear.cell, clear.picture, clear.alpha), (Some((3, 1)), Some(128), 128));
    // The map is the frame's whole width and 24 of its 180 rows.
    assert!((low.fills - 24.0 / 180.0).abs() < 1e-6, "{}", low.fills);
    assert_eq!(low.bounds, [0.0, 0.0, 320.0, 24.0]);
    // Seen through a camera that looks at 200, 10 at twice the size, the tile under
    // the middle of the frame is another, and the map fills more of it.
    let eye = thing(&mut world, &r, (200.0, 10.0), "Camera", &[("zoom", Value::F32(2.0))]);
    let middle = at(&mut r, &world, 160.0, 90.0);
    assert_eq!(middle.cell, Some((25, 1)));
    assert!(middle.fills > 0.25, "{}", middle.fills);
    assert!(world.despawn(eye));

    // A box takes what touches it, clear or not, and names no tile and no one point.
    let wall = rect(&mut world, &r, (300.0, 100.0), (20.0, 20.0), 0x202020, 1);
    let found = r.within(&world, VIEW, [280.0, 20.0, 320.0, 95.0]);
    let named: Vec<_> = found.iter().map(|hit| (hit.entity, hit.drawn, hit.picture, hit.cell)).collect();
    assert_eq!(named, [(wall, Drawn::Rect, None, None), (ground, Drawn::Tilemap, None, None)]);
    assert_eq!(r.within(&world, VIEW, [100.0, 30.0, 200.0, 80.0]), []);
    assert_eq!(r.within(&world, VIEW, [280.0, 20.0, 320.0, 90.0]).len(), 1, "touching edges do not count");
}

/// Whether two boxes are the same to a thousandth of a unit.
fn near(found: [f32; 4], wanted: [f32; 4]) -> bool {
    found.iter().zip(wanted).all(|(found, wanted)| (found - wanted).abs() < 1e-3)
}

#[test]
fn what_is_turned_has_the_box_along_its_own_sides_and_the_angle() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let rotation = r.rotation.unwrap();
    let turn = |world: &mut World, entity, angle: f32| {
        if !world.has(entity, rotation) {
            world.insert(entity, rotation).unwrap();
        }
        world.set(entity, rotation, "angle", Value::F32(angle)).unwrap();
    };
    let at = |r: &mut Renderer, world: &World, x, y| r.under(world, VIEW, (x, y))[0];
    // A bar of 40 by 4 about 200, 50: not turned, it has its upright box and no other.
    let bar = rect(&mut world, &r, (200.0, 50.0), (40.0, 4.0), 0xffffff, 0);
    let flat = at(&mut r, &world, 200.0, 50.0);
    assert_eq!((flat.bounds, flat.turned), ([180.0, 48.0, 220.0, 52.0], None));
    // Stood on end, the upright box is 4 by 40; along its own sides it is still 40 by 4.
    turn(&mut world, bar, 90.0);
    let stood = at(&mut r, &world, 200.0, 65.0);
    assert!(near(stood.bounds, [198.0, 30.0, 202.0, 70.0]), "{:?}", stood.bounds);
    let (own, angle) = stood.turned.unwrap();
    assert!(near(own, [180.0, 48.0, 220.0, 52.0]) && angle == 90.0, "{own:?} {angle}");
    // Thirty degrees: the upright box grows, the turned one does not.
    turn(&mut world, bar, 30.0);
    let leant = at(&mut r, &world, 200.0, 50.0);
    let (wide, tall) = (leant.bounds[2] - leant.bounds[0], leant.bounds[3] - leant.bounds[1]);
    assert!((wide - 36.641).abs() < 1e-2 && (tall - 23.464).abs() < 1e-2, "{wide} {tall}");
    let (own, angle) = leant.turned.unwrap();
    assert!(near(own, [180.0, 48.0, 220.0, 52.0]) && (angle - 30.0).abs() < 1e-3, "{own:?} {angle}");
    // The angle is told above -180 and up to 180; a whole turn is no turn.
    for (set, told) in
        [(-30.0, Some(-30.0)), (330.0, Some(-30.0)), (180.0, Some(180.0)), (-180.0, Some(180.0))]
    {
        turn(&mut world, bar, set);
        let found = at(&mut r, &world, 200.0, 50.0).turned.map(|(_, angle)| angle);
        assert!(
            found.zip(told).is_some_and(|(found, told): (f32, f32)| (found - told).abs() < 1e-3),
            "{set}: {found:?}"
        );
    }
    for whole in [360.0, -720.0, 0.0] {
        turn(&mut world, bar, whole);
        assert_eq!(at(&mut r, &world, 200.0, 50.0).turned, None, "{whole}");
    }

    // Held by its left end and twice as long: turned 90 about that end it stands up
    // from 200, 50, and its own box is the 80 by 4 bar about the middle it has there.
    turn(&mut world, bar, 90.0);
    world.insert(bar, r.pivot).unwrap();
    world.set(bar, r.pivot, "x", Value::F32(-20.0)).unwrap();
    world.insert(bar, r.scale.unwrap()).unwrap();
    world.set(bar, r.scale.unwrap(), "x", Value::F32(2.0)).unwrap();
    let held = at(&mut r, &world, 200.0, 120.0);
    assert!(near(held.bounds, [198.0, 50.0, 202.0, 130.0]), "{:?}", held.bounds);
    let (own, angle) = held.turned.unwrap();
    assert!(near(own, [160.0, 88.0, 240.0, 92.0]) && angle == 90.0, "{own:?} {angle}");
    // Asked of a box of the frame, the same.
    let boxed = r.within(&world, VIEW, [190.0, 100.0, 210.0, 110.0]);
    assert_eq!((boxed.len(), boxed[0].turned), (1, held.turned));

    // A text is not turned by `Rotation`, and a map has no turn: neither has one.
    let label =
        thing(&mut world, &r, (20.0, 150.0), "Text", &[("text", text("HH")), ("size", Value::I32(4))]);
    turn(&mut world, label, 45.0);
    let inked = (0..40).flat_map(|x| (0..40).map(move |y| (10.0 + x as f32, 140.0 + y as f32)));
    let letters: Vec<Hit> = inked.flat_map(|at| r.under(&world, VIEW, at)).collect();
    assert!(
        !letters.is_empty() && letters.iter().all(|hit| hit.drawn == Drawn::Text && hit.turned.is_none())
    );
}

#[test]
fn the_part_of_the_world_a_frame_shows_is_what_its_camera_looks_at() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    // With no camera the world and the frame are the same.
    assert_eq!(r.seen(&world, VIEW), [0.0, 0.0, 320.0, 180.0]);
    // A camera puts its own point at the frame's middle; twice the size shows half as much.
    let eye = thing(&mut world, &r, (200.0, 10.0), "Camera", &[]);
    assert_eq!(r.seen(&world, VIEW), [40.0, -80.0, 360.0, 100.0]);
    let camera = world.component("Camera").unwrap();
    world.set(eye, camera, "zoom", Value::F32(2.0)).unwrap();
    let seen = r.seen(&world, VIEW);
    assert_eq!(seen, [120.0, -35.0, 280.0, 55.0]);
    // What is drawn agrees: a square at the view's left bottom corner is hit at the frame's.
    let corner = rect(&mut world, &r, (seen[0] + 5.0, seen[1] + 5.0), (10.0, 10.0), 0xffffff, 0);
    let found = r.under(&world, VIEW, (10.0, 10.0));
    assert_eq!((found.len(), found[0].entity, found[0].bounds), (1, corner, [0.0, 0.0, 20.0, 20.0]));
    // A zoom not above 0 is 1.
    world.set(eye, camera, "zoom", Value::F32(0.0)).unwrap();
    assert_eq!(r.seen(&world, VIEW), [40.0, -80.0, 360.0, 100.0]);
}

/// A 2D port's robot, drawn: a root, a body under it on the hips, leaning 20 degrees,
/// and a head under the body. Each is drawn where its parents put it, and when the root
/// is flipped to face left the body and the head lean the other way and lie on the other
/// side, as a mirror shows them. A group adds nothing.
#[test]
fn a_thing_under_a_parent_is_drawn_where_its_parents_put_it_mirrored_with_them() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let parent = world.declare(frost_core::parent_schema()).unwrap();
    let (rotation, scale) = (r.rotation.unwrap(), r.scale.unwrap());
    let root = world.spawn();
    world.name(root, "root").unwrap();
    world.insert(root, r.transform).unwrap();
    world.insert(root, scale).unwrap();
    world.set(root, r.transform, "x", Value::F32(100.0)).unwrap();
    world.set(root, r.transform, "y", Value::F32(40.0)).unwrap();
    let body = rect(&mut world, &r, (0.0, 12.0), (10.0, 14.0), 0x000001, 0);
    world.name(body, "body").unwrap();
    world.insert(body, rotation).unwrap();
    world.set(body, rotation, "angle", Value::F32(20.0)).unwrap();
    let head = rect(&mut world, &r, (0.0, 10.0), (6.0, 6.0), 0x000002, 0);
    let group = world.spawn();
    world.name(group, "robots").unwrap();
    for (child, of) in [(root, "robots"), (body, "root"), (head, "body")] {
        world.insert(child, parent).unwrap();
        world.set(child, parent, "of", Value::Str(of.into())).unwrap();
    }
    let drawn = |r: &mut Renderer, world: &World| {
        r.batch(world, VIEW);
        r.quads.iter().map(|quad| (quad.x, quad.y, quad.rotation.to_degrees(), quad.w)).collect::<Vec<_>>()
    };
    let near = |a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)| {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3 && (a.2 - b.2).abs() < 1e-3 && a.3 == b.3
    };
    // Facing right: the head is 10 up the leaning body, so a little to the left.
    let (sin, cos) = 20_f32.to_radians().sin_cos();
    let right = drawn(&mut r, &world);
    assert!(near(right[0], (100.0, 52.0, 20.0, 10.0)), "{right:?}");
    assert!(near(right[1], (100.0 - 10.0 * sin, 52.0 + 10.0 * cos, 20.0, 6.0)), "{right:?}");
    // Facing left: all of it mirrored about the root, and the body leans the other way.
    world.set(root, scale, "x", Value::F32(-1.0)).unwrap();
    let left = drawn(&mut r, &world);
    assert!(near(left[0], (100.0, 52.0, -20.0, -10.0)), "{left:?}");
    assert!(near(left[1], (100.0 + 10.0 * sin, 52.0 + 10.0 * cos, -20.0, -6.0)), "{left:?}");
    // Its own fields are as written: the parents' places are drawn, never written.
    assert_eq!(world.get(head, r.transform, "y").unwrap(), Value::F32(10.0));
}

/// A camera under a thing that moves looks from where that thing puts it: a camera on a
/// cart, 10 above it, follows the cart.
#[test]
fn a_camera_under_a_parent_looks_from_where_the_parent_puts_it() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let parent = world.declare(frost_core::parent_schema()).unwrap();
    rect(&mut world, &r, (100.0, 50.0), (10.0, 20.0), 0x000001, 0);
    let cart = world.spawn();
    world.name(cart, "cart").unwrap();
    world.insert(cart, r.transform).unwrap();
    world.set(cart, r.transform, "x", Value::F32(150.0)).unwrap();
    world.set(cart, r.transform, "y", Value::F32(80.0)).unwrap();
    let eye = thing(&mut world, &r, (0.0, 10.0), "Camera", &[]);
    world.insert(eye, parent).unwrap();
    world.set(eye, parent, "of", Value::Str("cart".into())).unwrap();
    // Looking from 150, 90 at a frame whose middle is 160, 90: all of it 10 to the right.
    r.batch(&world, VIEW);
    assert_eq!(r.quads[0], Quad::flat(110.0, 50.0, 10.0, 20.0, Color::rgb(1)));
}

/// A mesh under a thing that moves is drawn where that thing puts it: the mesh pass reads
/// the batch's composed places, as the 2D draw does.
#[test]
fn a_mesh_under_a_moved_parent_is_drawn_where_the_parent_puts_it() {
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let mut r = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    let parent = world.declare(frost_core::parent_schema()).unwrap();
    r.set_mesh("crate.glb", MeshData::default());
    let (transform, mesh) = (world.component("Transform").unwrap(), world.component("Mesh").unwrap());
    let cart = world.spawn();
    world.name(cart, "cart").unwrap();
    world.insert(cart, transform).unwrap();
    let load = world.spawn();
    for part in [transform, mesh, parent] {
        world.insert(load, part).unwrap();
    }
    world.set(load, mesh, "file", Value::Str("crate.glb".into())).unwrap();
    world.set(load, transform, "x", Value::F32(1.0)).unwrap();
    world.set(load, parent, "of", Value::Str("cart".into())).unwrap();
    let drawn_at = |r: &mut Renderer, world: &World| {
        r.batch(world, VIEW);
        r.solid(world, VIEW, VIEW);
        let rows = r.draws[0].rows;
        [rows[0][3], rows[1][3], rows[2][3]]
    };
    assert_eq!(drawn_at(&mut r, &world), [1.0, 0.0, 0.0]);
    world.set(cart, transform, "x", Value::F32(5.0)).unwrap();
    world.set(cart, transform, "z", Value::F32(-2.0)).unwrap();
    assert_eq!(drawn_at(&mut r, &world), [6.0, 0.0, -2.0], "the cart moved, and the crate on it");
}

/// A rig fades and flashes with one write on its root: what a thing is under multiplies
/// its own Opacity and its Tint, as places compose; the interface's `Inherit` is untouched,
/// and drawing writes nothing, so the checksum does not move.
#[test]
fn one_write_on_a_root_fades_and_tints_the_whole_rig_and_moves_no_checksum() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let parent = world.declare(frost_core::parent_schema()).unwrap();
    let (opacity, tint) = (r.opacity, r.tint);
    let root = rect(&mut world, &r, (100.0, 40.0), (20.0, 20.0), 0xffffff, 0);
    world.name(root, "root").unwrap();
    let arm = rect(&mut world, &r, (0.0, 10.0), (6.0, 6.0), 0x80ff40, 0);
    world.name(arm, "arm").unwrap();
    let hand = rect(&mut world, &r, (0.0, 4.0), (2.0, 2.0), 0xffffff, 0);
    for (child, of) in [(arm, "root"), (hand, "arm")] {
        world.insert(child, parent).unwrap();
        world.set(child, parent, "of", Value::Str(of.into())).unwrap();
    }
    let drawn = |r: &mut Renderer, world: &World| {
        r.batch(world, VIEW);
        r.quads.iter().map(|quad| quad.color).collect::<Vec<_>>()
    };
    // Nothing faded or tinted: every colour as written.
    let plain = drawn(&mut r, &world);
    assert_eq!(plain[1], Color { r: 0x80, g: 0xff, b: 0x40, a: 255 });
    let before = world.checksum();
    // One write on the root: half its opacity, and a red tint.
    world.insert(root, opacity).unwrap();
    world.set(root, opacity, "alpha", Value::F32(0.5)).unwrap();
    world.insert(root, tint).unwrap();
    world.set(root, tint, "color", Value::I32(0xff0000)).unwrap();
    let written = world.checksum();
    let faded = drawn(&mut r, &world);
    assert_eq!(faded[0], Color { r: 0xff, g: 0, b: 0, a: 128 }, "the root itself");
    assert_eq!(faded[1], Color { r: 0x80, g: 0, b: 0, a: 128 }, "the arm, under it");
    assert_eq!(faded[2], Color { r: 0xff, g: 0, b: 0, a: 128 }, "the hand, under the arm");
    // A parent at 0.5 over a child at 0.5: the child is drawn at 0.25.
    world.insert(arm, opacity).unwrap();
    world.set(arm, opacity, "alpha", Value::F32(0.5)).unwrap();
    let both = drawn(&mut r, &world);
    assert_eq!((both[0].a, both[1].a, both[2].a), (128, 64, 64));
    // Drawing writes nothing: the checksum is the world's, whatever was drawn.
    assert_ne!(before, written, "the root's write is in the world");
    let arm_set = world.checksum();
    drawn(&mut r, &world);
    assert_eq!(world.checksum(), arm_set, "drawing moved no checksum");
}

#[test]
fn a_batch_whose_inputs_are_as_they_were_is_kept_and_any_write_builds_it_again() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let e = rect(&mut world, &r, (1.0, 2.0), (3.0, 4.0), 0x123456, 0);
    r.batch(&world, VIEW);
    let first = r.quads.clone();
    // What `present` adds after the batch is not kept: the batch's own quads are.
    r.quads.push(Quad::flat(0.0, 0.0, 1.0, 1.0, Color::rgb(0)));
    r.batch(&world, VIEW);
    assert_eq!(r.quads, first, "nothing changed: the batch built last");
    world.set(e, r.rect, "color", Value::I32(0x654321)).unwrap();
    r.batch(&world, VIEW);
    assert_eq!(r.quads[0].color, Color::rgb(0x654321), "a field written: built again");
    let moved = Camera { left: 1.0, ..VIEW };
    r.batch(&world, moved);
    let mut fresh = Renderer::new(&mut World::new()).unwrap();
    fresh.batch(&world, moved);
    assert_eq!(r.quads, fresh.quads, "another view: built again, as a renderer new to it would");
    world.despawn(e);
    r.batch(&world, moved);
    assert!(r.quads.is_empty(), "a despawn: built again");
}
