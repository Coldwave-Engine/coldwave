//! A ground is drawn a tile at a time: only the tiles the picture sees, and for the sun's
//! shadows only those the sun sees; and what it holds on the device is a fraction of what
//! one mesh of it held (52 bytes a corner and two triangles of 4-byte indices a cell).

use frost_core::{Entity, Value, World};
use frost_gfx::{Camera, Color, Gfx, GfxError};
use frost_render::Renderer;

/// What one mesh of a ground `side` samples a side held on the device: 52 bytes a corner,
/// two triangles of three 4-byte indices a cell, and its paint's eight numbers.
fn one_mesh(side: u64) -> u64 {
    side * side * 52 + (side - 1) * (side - 1) * 24 + 32
}

/// The most a ground of 64 samples a side (fixtures/ground, evening and lamps) may hold:
/// one tile, 8 bytes a corner, at every level it has, with the triangles they share.
const BOUND_64: u64 = 115_000;
/// The most a ground of 1024 a side (the 1024 game) may hold: about 11 MB (MiB) with every
/// level resident.
const BOUND_1024: u64 = 12_000_000;

fn device(test: &str) -> Option<Gfx> {
    match Gfx::headless() {
        Ok(gfx) => Some(gfx),
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED {test}: {error}");
            None
        }
        Err(error) => panic!("{error}"),
    }
}

/// A 3D world with a ground of `side` samples over `side - 1` metres, rolling by up to
/// `rough` metres from one sample to the next (0: flat), and a camera at its middle 3 metres
/// up looking along -z (returned); a Sky casting shadows `reach` metres round what the
/// camera looks at, when there is one.
fn ground_world(gfx: &mut Gfx, side: u32, reach: Option<f32>, rough: f32) -> (World, Renderer, Entity) {
    let heights: Vec<f32> =
        (0..side * side).map(|at| ((at % side * 7 + at / side * 13) % 17) as f32 * 0.05 * rough).collect();
    world_of(gfx, side, reach, &heights)
}

/// [`ground_world`], of these heights.
fn world_of(gfx: &mut Gfx, side: u32, reach: Option<f32>, heights: &[f32]) -> (World, Renderer, Entity) {
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let mut renderer = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    gfx.use_graph(&frost_gfx::graph::Graph::implicit_3d()).unwrap();
    let size = (side - 1) as f32;
    renderer.set_ground("field.ground.toml", (side, [size, size], heights), Vec::new()).unwrap();
    let c = |name: &str| world.component(name).unwrap();
    let (transform, camera, ground, sky) = (c("Transform"), c("Camera"), c("Ground"), c("Sky"));
    let eye = world.spawn();
    world.insert(eye, transform).unwrap();
    world.insert(eye, camera).unwrap();
    world.set(eye, transform, "y", Value::F32(3.0)).unwrap();
    let field = world.spawn();
    world.insert(field, transform).unwrap();
    world.insert(field, ground).unwrap();
    world.set(field, ground, "file", Value::Str("field.ground.toml".to_owned())).unwrap();
    if let Some(reach) = reach {
        let lit = world.spawn();
        world.insert(lit, sky).unwrap();
        world.set(lit, sky, "time", Value::F32(15.5)).unwrap();
        world.set(lit, sky, "shadows", Value::Bool(true)).unwrap();
        world.set(lit, sky, "reach", Value::F32(reach)).unwrap();
    }
    (world, renderer, eye)
}

/// The draws a picture of `world` took, every pass's together.
fn draws(gfx: &mut Gfx, world: &World, renderer: &mut Renderer) -> u32 {
    picture(gfx, world, renderer).0
}

/// The draws a picture of `world` 40 pixels a side took, and its pixels (RGBA, top row
/// first), drawn over blue.
fn picture(gfx: &mut Gfx, world: &World, renderer: &mut Renderer) -> (u32, Vec<u8>) {
    picture_of(gfx, world, renderer, 40)
}

/// [`picture`], `side` pixels a side.
fn picture_of(gfx: &mut Gfx, world: &World, renderer: &mut Renderer, side: u32) -> (u32, Vec<u8>) {
    let target = gfx.target(side, side).unwrap();
    let frame = Camera { left: 0.0, right: side as f32, bottom: 0.0, top: side as f32 };
    renderer.render(world, gfx, &target, Color::rgb(0x0000ff), frame).unwrap();
    (gfx.pass_draws().iter().sum(), gfx.read(&target).unwrap())
}

/// A ground of 4 by 4 tiles seen from its middle, looking one way: the tiles ahead are
/// drawn, each its own draw, and those behind the eye are not; the sun's shadow pass draws
/// the few tiles round what the camera looks at.
#[test]
fn a_ground_is_drawn_a_tile_at_a_time_and_only_the_tiles_seen() {
    let Some(mut gfx) = device("a_ground_is_drawn_a_tile_at_a_time") else { return };
    let (world, mut renderer, _) = ground_world(&mut gfx, 257, None, 1.0);
    let seen = draws(&mut gfx, &world, &mut renderer);
    assert!((2..16).contains(&seen), "more than one draw, fewer than the 16 tiles: {seen}");

    let (world, mut renderer, _) = ground_world(&mut gfx, 257, Some(10.0), 1.0);
    let with_shadows = draws(&mut gfx, &world, &mut renderer);
    let cast = with_shadows - seen;
    eprintln!("tiles drawn: {seen} seen, {cast} for the sun's shadows, of 16");
    assert!((2..16).contains(&cast), "the sun's pass draws the tiles round the eye's target: {cast}");
}

/// The buffers a ground holds on the device, at 64 samples a side and at 1024, against the
/// bounds above and against one mesh of it.
#[test]
fn a_ground_holds_a_fraction_of_one_mesh_of_it_on_the_device() {
    let Some(mut gfx) = device("a_ground_holds_a_fraction") else { return };
    for (side, bound) in [(64, BOUND_64), (1024, BOUND_1024)] {
        let (world, mut renderer, _) = ground_world(&mut gfx, side, None, 1.0);
        draws(&mut gfx, &world, &mut renderer);
        let held = renderer.mesh_device_bytes();
        let mesh = one_mesh(u64::from(side));
        eprintln!("a ground of {side} a side holds {held} bytes on the device; one mesh of it held {mesh}");
        assert!(held <= bound, "a ground of {side} a side holds {held} bytes, over {bound}");
    }
}

/// A tile is drawn at a coarser level (half or a quarter of its corners a side, with a skirt
/// a metre down its edges) only where the most that moves its surface projects under half a
/// pixel: a flat ground is drawn coarsest everywhere; a rough one in full by the eye, and
/// all of it coarsest from far above, where it is a few pixels across.
#[test]
fn a_tile_is_drawn_coarser_only_where_that_moves_it_under_half_a_pixel() {
    let Some(mut gfx) = device("a_tile_is_drawn_coarser") else { return };
    let (world, mut renderer, _) = ground_world(&mut gfx, 257, None, 0.0);
    let (_, rgba) = picture(&mut gfx, &world, &mut renderer);
    let flat = renderer.ground_tiles_drawn();
    assert!(flat[0] == 0 && flat[1] == 0 && flat[2] >= 2, "a flat ground, coarsest: {flat:?}");
    // Below the horizon, the ground (unlit: black) and nothing of the blue behind it.
    let blue = (24 * 40..40 * 40).filter(|at| rgba[at * 4 + 2] > 0).count();
    assert_eq!(blue, 0, "no hole in the coarsest ground");

    let (mut world, mut renderer, eye) = ground_world(&mut gfx, 257, None, 1.0);
    draws(&mut gfx, &world, &mut renderer);
    let near = renderer.ground_tiles_drawn();
    assert!(near[0] >= 1, "a rough ground by the eye, in full: {near:?}");
    let transform = world.component("Transform").unwrap();
    // 20 km up, looking straight down.
    world.set(eye, transform, "y", Value::F32(20_000.0)).unwrap();
    world.set(eye, transform, "qx", Value::F32(-std::f32::consts::FRAC_1_SQRT_2)).unwrap();
    world.set(eye, transform, "qw", Value::F32(std::f32::consts::FRAC_1_SQRT_2)).unwrap();
    draws(&mut gfx, &world, &mut renderer);
    let far = renderer.ground_tiles_drawn();
    assert_eq!(far, [0, 0, 16], "from far above, every tile coarsest");
    eprintln!("tiles by level: flat {flat:?}, rough by the eye {near:?}, from above {far:?}");
}

/// A ground of more than 1024 samples a side is kept in wider squares too (2 by 2 tiles, 4 by
/// 4 and so on to one square of it all): a flat one is one draw, and hills seen from a
/// height are drawn by their tiles near the eye and in wide squares far away,
/// with no hole where two levels or two squares meet: under the horizon, no pixel of the
/// blue behind it.
#[test]
fn a_ground_over_1024_a_side_is_drawn_in_wider_squares_far_off_with_no_hole_between_levels() {
    let Some(mut gfx) = device("a_ground_over_1024_a_side") else { return };
    let side = 1281;
    let (world, mut renderer, _) = world_of(&mut gfx, side, None, &vec![0.0; (side * side) as usize]);
    let seen = draws(&mut gfx, &world, &mut renderer);
    let flat = renderer.ground_tiles_drawn();
    assert_eq!((seen, flat.iter().sum::<u32>(), flat.last()), (1, 1, Some(&1)), "flat: one square: {flat:?}");

    // Hills 30 metres high and some hundred across, rougher by a few centimetres.
    let hills: Vec<f32> = (0..side * side)
        .map(|at| {
            let (x, z) = ((at % side) as f32, (at / side) as f32);
            15.0 + 15.0 * (x * 0.031).sin() * (z * 0.023).cos() + ((at * 7 % 13) as f32) * 0.004
        })
        .collect();
    let (mut world, mut renderer, eye) = world_of(&mut gfx, side, None, &hills);
    let transform = world.component("Transform").unwrap();
    // 60 metres up, looking down a little: the land from under the eye to its far edge.
    world.set(eye, transform, "y", Value::F32(60.0)).unwrap();
    let (sin, cos) = (-10.0f32).to_radians().sin_cos();
    world.set(eye, transform, "qx", Value::F32(sin)).unwrap();
    world.set(eye, transform, "qw", Value::F32(cos)).unwrap();
    let pixels = 256;
    let (_, rgba) = picture_of(&mut gfx, &world, &mut renderer, pixels);
    let levels = renderer.ground_tiles_drawn();
    eprintln!("squares by level, hills from 60 metres up: {levels:?}");
    assert!(levels[..3].iter().sum::<u32>() >= 1, "by its tiles near the eye: {levels:?}");
    assert!(levels[3..].iter().sum::<u32>() >= 2, "in wider squares far off: {levels:?}");
    assert!(levels.iter().filter(|count| **count > 0).count() >= 3, "several levels meet: {levels:?}");
    // The ground is unlit (black) over blue: the horizon is the first row with any ground,
    // and from two rows under it down every pixel is ground.
    let ground = |x: u32, y: u32| rgba[((y * pixels + x) * 4 + 2) as usize] == 0;
    let horizon = (0..pixels).find(|y| (0..pixels).any(|x| ground(x, *y))).expect("the ground is seen");
    let holes: Vec<(u32, u32)> = (horizon + 24..pixels)
        .flat_map(|y| (0..pixels).map(move |x| (x, y)))
        .filter(|(x, y)| !ground(*x, *y))
        .collect();
    assert!(holes.is_empty(), "holes under the horizon (row {horizon}): {:?}", &holes[..holes.len().min(8)]);
}
