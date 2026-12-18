//! A ground drawn in tiles against the one mesh it was: a ground whose cells are not a whole
//! number of tiles has its one mesh's shape and edges exactly, nothing past them; and a hill
//! the eye does not see, behind it, still shades the ground in front where the sun sees it.

use frost_core::{ComponentId, Value, World};
use frost_gfx::{Camera, Color, Gfx, GfxError, MeshData};
use frost_render::Renderer;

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

/// The one mesh a ground was drawn as before it was cut into tiles (the renderer's
/// `set_ground` as it was): `side` by `side` corners over `size` metres, centred, two
/// triangles a cell split from the corner nearest -x and -z, each corner's normal from
/// its neighbours' heights, white.
fn one_mesh(side: u32, size: [f32; 2], heights: &[f32]) -> MeshData {
    let n = side as usize;
    let (dx, dz) = (size[0] / (side - 1) as f32, size[1] / (side - 1) as f32);
    let h = |x: usize, z: usize| heights[z.min(n - 1) * n + x.min(n - 1)];
    let mut mesh = MeshData::default();
    for z in 0..n {
        for x in 0..n {
            let (along, down) = (x as f32 * dx - size[0] / 2.0, z as f32 * dz - size[1] / 2.0);
            mesh.positions.push([along, h(x, z), down]);
            mesh.uvs.push([along, down]);
            let slope_x = (h(x + 1, z) - h(x.saturating_sub(1), z))
                / (dx * (x.min(n - 2) + 1 - x.saturating_sub(1)) as f32);
            let slope_z = (h(x, z + 1) - h(x, z.saturating_sub(1)))
                / (dz * (z.min(n - 2) + 1 - z.saturating_sub(1)) as f32);
            let normal = [-slope_x, 1.0, -slope_z];
            let long = (normal.iter().map(|c| c * c).sum::<f32>()).sqrt();
            mesh.normals.push(normal.map(|c| c / long));
            mesh.colors.push([255; 4]);
        }
    }
    for z in 0..n - 1 {
        for x in 0..n - 1 {
            let at = |x: usize, z: usize| (z * n + x) as u32;
            mesh.indices.extend([at(x, z), at(x + 1, z + 1), at(x + 1, z)]);
            mesh.indices.extend([at(x, z), at(x, z + 1), at(x + 1, z + 1)]);
        }
    }
    mesh
}

/// A 3D world and its renderer on `gfx`, with a camera at `at` turned by `turn`, and an
/// afternoon Sky casting shadows when `with_sky` says so.
fn new_world(gfx: &mut Gfx, at: [f32; 3], turn: [f64; 4], with_sky: bool) -> (World, Renderer, ComponentId) {
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let renderer = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    gfx.use_graph(&frost_gfx::graph::Graph::implicit_3d()).unwrap();
    let c = |name: &str| world.component(name).unwrap();
    let (transform, eye, sky) = (c("Transform"), c("Camera"), c("Sky"));
    let viewer = world.spawn();
    world.insert(viewer, transform).unwrap();
    world.insert(viewer, eye).unwrap();
    for (field, value) in ["x", "y", "z"].iter().zip(at) {
        world.set(viewer, transform, field, Value::F32(value)).unwrap();
    }
    for (field, value) in ["qx", "qy", "qz", "qw"].iter().zip(turn) {
        world.set(viewer, transform, field, Value::F32(value as f32)).unwrap();
    }
    if !with_sky {
        return (world, renderer, transform);
    }
    let lit = world.spawn();
    world.insert(lit, sky).unwrap();
    world.set(lit, sky, "time", Value::F32(15.5)).unwrap();
    world.set(lit, sky, "shadows", Value::Bool(true)).unwrap();
    (world, renderer, transform)
}

/// A picture of `world` `width` by `height` pixels (RGBA, top row first), over blue.
fn picture(gfx: &mut Gfx, world: &World, renderer: &mut Renderer, (width, height): (u32, u32)) -> Vec<u8> {
    let target = gfx.target(width, height).unwrap();
    let frame = Camera { left: 0.0, right: width as f32, bottom: 0.0, top: height as f32 };
    renderer.render(world, gfx, &target, Color::rgb(0x0000ff), frame).unwrap();
    gfx.read(&target).unwrap()
}

/// A ground of 100 samples a side (99 cells: one whole tile and one of 35 a side) seen
/// whole from above one corner, its far edges against the blue: drawn in tiles, its shape is
/// the one mesh's, byte for byte, where nothing but a light that is everywhere lights it
/// (its colour does not depend on its normals). A tile's corners past the ground's edge are
/// on the edge, so their triangles have no area: one past it would draw ground over the blue.
/// Lit by the sun, the normals a tile keeps in 16 bits move a few pixels by 1 on so rough a
/// ground, never at its edge: how many is said and held under 0.2% of the picture.
#[test]
fn a_ground_not_a_whole_number_of_tiles_draws_its_one_mesh_s_picture() {
    let Some(mut gfx) = device("a_ground_not_a_whole_number_of_tiles") else { return };
    let side = 100;
    let size = [99.0, 99.0];
    let heights: Vec<f32> = (0..side * side)
        .map(|at| {
            let (x, z) = ((at % side) as f32, (at / side) as f32);
            3.0 + 2.5 * (x * 0.21).sin() * (z * 0.17).cos() + ((at * 7 % 13) as f32) * 0.03
        })
        .collect();
    // Above the ground's +x, +z corner, looking down at it all.
    let (at, turn) = ([70.0, 45.0, 70.0], frost_core::quat::turn(45.0, -32.0, 0.0));
    let shot = (160, 90);
    let pictures = |gfx: &mut Gfx, sun: bool| {
        let lights = |world: &mut World| {
            if !sun {
                let light = world.component("Light").unwrap();
                let everywhere = world.spawn();
                world.insert(everywhere, light).unwrap();
                world.set(everywhere, light, "kind", Value::Str("ambient".to_owned())).unwrap();
            }
        };
        let (mut world, mut tiled, transform) = new_world(gfx, at, turn, sun);
        lights(&mut world);
        tiled.set_ground("field.ground.toml", (side, size, &heights), Vec::new()).unwrap();
        let ground = world.component("Ground").unwrap();
        let field = world.spawn();
        world.insert(field, transform).unwrap();
        world.insert(field, ground).unwrap();
        world.set(field, ground, "file", Value::Str("field.ground.toml".to_owned())).unwrap();
        let in_tiles = picture(gfx, &world, &mut tiled, shot);
        let levels = tiled.ground_tiles_drawn();
        assert_eq!((levels[1], levels[2]), (0, 0), "every tile in full: {levels:?}");
        assert!(levels[0] >= 3, "more than one tile seen: {levels:?}");

        // The same world with the one mesh, in the ground's colour, in place of the ground.
        let (mut world, mut one, transform) = new_world(gfx, at, turn, sun);
        lights(&mut world);
        one.set_mesh("field.glb", one_mesh(side, size, &heights));
        let mesh = world.component("Mesh").unwrap();
        let field = world.spawn();
        world.insert(field, transform).unwrap();
        world.insert(field, mesh).unwrap();
        world.set(field, mesh, "file", Value::Str("field.glb".to_owned())).unwrap();
        world.set(field, mesh, "tint", Value::I32(0x7c8a5c)).unwrap();
        (in_tiles, picture(gfx, &world, &mut one, shot))
    };
    let blue = |pixel: &[u8]| pixel[..3] == [0, 0, 255];

    let (in_tiles, as_one) = pictures(&mut gfx, false);
    assert!(in_tiles.chunks(4).filter(|p| blue(p)).count() > 100, "the blue beyond the far edges");
    let differ = in_tiles.chunks(4).zip(as_one.chunks(4)).filter(|(a, b)| a != b).count();
    assert_eq!(differ, 0, "pixels that differ from the one mesh's picture, lit by what is everywhere");

    let (in_tiles, as_one) = pictures(&mut gfx, true);
    let differ: Vec<(&[u8], &[u8])> =
        in_tiles.chunks(4).zip(as_one.chunks(4)).filter(|(a, b)| a != b).collect();
    for (a, b) in &differ {
        assert!(!blue(a) && !blue(b), "nothing differs at the edge: {a:?} {b:?}");
        assert!(a.iter().zip(*b).all(|(a, b)| a.abs_diff(*b) <= 1), "by 1 at most: {a:?} {b:?}");
    }
    eprintln!("lit by the sun, {} of {} pixels differ by 1 from the one mesh's", differ.len(), 160 * 90);
    assert!(differ.len() * 500 <= 160 * 90, "{} pixels differ", differ.len());
}

/// A hill behind the camera, on a tile the eye does not see, in the sun's view: a low sun
/// behind the camera throws its shadow onto the ground in front, which is darker there
/// than with no hill. The sun's pass draws the tiles the sun sees, not the eye's.
#[test]
fn a_hill_behind_the_eye_still_shades_the_ground_in_front() {
    let Some(mut gfx) = device("a_hill_behind_the_eye") else { return };
    let side = 257;
    let size = [256.0, 256.0];
    let shot = (80, 80);
    let draw = |gfx: &mut Gfx, hill: f32| {
        // A hill 12 m behind the eye (+z), its top `hill` metres up, all on the tile behind.
        let heights: Vec<f32> = (0..side * side)
            .map(|at| {
                let (x, z) = ((at % side) as f32 - 128.0, (at / side) as f32 - 128.0);
                let d2 = x * x + (z - 12.0) * (z - 12.0);
                hill * (-d2 / 18.0).exp()
            })
            .collect();
        let (mut world, mut renderer, transform) =
            new_world(gfx, [0.0, 3.0, 0.0], [0.0, 0.0, 0.0, 1.0], false);
        // The sun low behind the camera, shining along -z and down.
        let light = world.component("Light").unwrap();
        let sun = world.spawn();
        world.insert(sun, transform).unwrap();
        world.insert(sun, light).unwrap();
        let turn = frost_core::quat::turn(0.0, -20.0, 0.0);
        for (field, value) in ["qx", "qy", "qz", "qw"].iter().zip(turn) {
            world.set(sun, transform, field, Value::F32(value as f32)).unwrap();
        }
        world.set(sun, light, "kind", Value::Str("sun".to_owned())).unwrap();
        world.set(sun, light, "shadows", Value::Bool(true)).unwrap();
        world.set(sun, light, "range", Value::F32(30.0)).unwrap();
        let ambient = world.spawn();
        world.insert(ambient, light).unwrap();
        world.set(ambient, light, "kind", Value::Str("ambient".to_owned())).unwrap();
        world.set(ambient, light, "energy", Value::F32(0.3)).unwrap();
        renderer.set_ground("field.ground.toml", (side, size, &heights), Vec::new()).unwrap();
        let ground = world.component("Ground").unwrap();
        let field = world.spawn();
        world.insert(field, transform).unwrap();
        world.insert(field, ground).unwrap();
        world.set(field, ground, "file", Value::Str("field.ground.toml".to_owned())).unwrap();
        picture(gfx, &world, &mut renderer, shot)
    };
    let flat = draw(&mut gfx, 0.0);
    let shaded = draw(&mut gfx, 8.0);
    // The ground in front, below the horizon: its lower third.
    let brightness = |rgba: &[u8]| -> u32 {
        (54 * 80..80 * 80).map(|at| u32::from(rgba[at * 4]) + u32::from(rgba[at * 4 + 1])).sum()
    };
    let (lit, dark) = (brightness(&flat), brightness(&shaded));
    assert!(dark * 20 < lit * 19, "the hill's shadow darkens the ground in front: {dark} against {lit}");
}
