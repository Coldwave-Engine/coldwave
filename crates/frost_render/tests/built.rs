//! Meshes a script builds, drawn from the world: a mesh written again is written over its
//! own buffers on the device, holding no more of it while it is no larger, and every
//! picture is the one a renderer that never saw the mesh before draws of the same world.
//! On a machine with no adapter the test says so and passes without drawing.

use frost_core::{Built, Value, World};
use frost_gfx::{Camera, Color, Gfx, GfxError};
use frost_render::Renderer;

/// A ribbon of `long` squares along x, a unit high, its middle at `y`, facing the eye.
fn ribbon(long: u32, y: f32, color: u32) -> Built {
    let mut mesh = Built::default();
    for i in 0..=long {
        let x = i as f32 - long as f32 / 2.0;
        mesh.points.extend([[x, y - 0.5, 0.0], [x, y + 0.5, 0.0]]);
        mesh.colors.extend([color, color]);
    }
    for i in 0..long {
        let a = i * 2;
        mesh.triangles.extend([[a, a + 2, a + 1], [a + 1, a + 2, a + 3]]);
    }
    mesh
}

/// A 3D world seen by a camera at the origin, lit everywhere, with a thing whose `Mesh`
/// names the mesh `ribbon` four units ahead, and what draws it.
fn world() -> (World, Renderer) {
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let renderer = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    let c = |name: &str| world.component(name).unwrap();
    let (transform, mesh, light, camera) = (c("Transform"), c("Mesh"), c("Light"), c("Camera"));
    let eye = world.spawn();
    world.insert(eye, transform).unwrap();
    world.insert(eye, camera).unwrap();
    world.set(eye, camera, "fov", Value::F32(90.0)).unwrap();
    let lamp = world.spawn();
    world.insert(lamp, light).unwrap();
    world.set(lamp, light, "kind", Value::Str("ambient".to_owned())).unwrap();
    let thing = world.spawn();
    world.insert(thing, transform).unwrap();
    world.insert(thing, mesh).unwrap();
    world.set(thing, transform, "z", Value::F32(-4.0)).unwrap();
    world.set(thing, mesh, "file", Value::Str("ribbon".to_owned())).unwrap();
    (world, renderer)
}

fn picture(renderer: &mut Renderer, world: &World, gfx: &mut Gfx) -> Vec<u8> {
    let target = gfx.target(48, 48).unwrap();
    let camera = Camera { left: 0.0, right: 48.0, bottom: 0.0, top: 48.0 };
    renderer.render(world, gfx, &target, Color::rgb(0x15171c), camera).unwrap();
    gfx.read(&target).unwrap()
}

/// What a renderer that never saw the world before draws of the same world with the
/// ribbon `world` has.
fn anew(world: &World, gfx: &mut Gfx) -> Vec<u8> {
    let (mut fresh, mut renderer) = self::world();
    if let Some(ribbon) = world.mesh("ribbon") {
        fresh.make_mesh("ribbon", ribbon.clone()).unwrap();
    }
    picture(&mut renderer, &fresh, gfx)
}

#[test]
fn a_mesh_written_again_is_written_over_on_the_device_and_drawn_as_new() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED a_mesh_written_again_is_written_over_on_the_device_and_drawn_as_new: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    gfx.use_graph(&frost_gfx::graph::Graph::implicit_3d()).unwrap();
    let (mut world, mut renderer) = world();
    world.make_mesh("ribbon", ribbon(4, -1.0, 0xff0000)).unwrap();
    let first = picture(&mut renderer, &world, &mut gfx);
    assert_eq!(first, anew(&world, &mut gfx));
    let held = renderer.mesh_device_bytes();
    assert!(held > 0, "the ribbon is on the device");
    // Every frame the ribbon's corners move: written over, the device holds what it held.
    let mut seen = vec![first];
    for frame in 1..=6 {
        let moved: Vec<[f32; 3]> = ribbon(4, -1.0 + frame as f32 * 0.25, 0).points;
        world.rewrite_mesh("ribbon", &moved, &[]).unwrap();
        let drawn = picture(&mut renderer, &world, &mut gfx);
        assert_eq!(drawn, anew(&world, &mut gfx), "frame {frame} is drawn as a new renderer draws it");
        assert_eq!(renderer.mesh_device_bytes(), held, "frame {frame} made no buffer");
        seen.push(drawn);
    }
    seen.dedup();
    assert_eq!(seen.len(), 7, "each frame's ribbon is somewhere else");
    // Made again, longer and green: larger buffers, once.
    world.make_mesh("ribbon", ribbon(6, 0.0, 0x00ff00)).unwrap();
    assert_eq!(picture(&mut renderer, &world, &mut gfx), anew(&world, &mut gfx));
    let grown = renderer.mesh_device_bytes();
    assert!(grown > held);
    world.make_mesh("ribbon", ribbon(5, 0.5, 0x0000ff)).unwrap();
    assert_eq!(picture(&mut renderer, &world, &mut gfx), anew(&world, &mut gfx));
    assert_eq!(renderer.mesh_device_bytes(), grown, "a shorter one fits the buffers it has");
    // A world put back to before it was made again is drawn as it was then.
    let mut earlier = world.clone();
    earlier.make_mesh("ribbon", ribbon(4, -1.0, 0xff0000)).unwrap();
    assert_eq!(picture(&mut renderer, &earlier, &mut gfx), seen[0]);
    // Taken away, it is drawn no more.
    world.make_mesh("ribbon", Built::default()).unwrap();
    let gone = picture(&mut renderer, &world, &mut gfx);
    assert!(gone.chunks(4).all(|pixel| pixel[..3] == [0x15, 0x17, 0x1c]), "nothing but the background");
}

/// A cube a unit on a side with hard edges: each face its own four corners and normal.
fn cube() -> Built {
    let mut mesh = Built::default();
    for axis in 0..3 {
        for side in [-1.0f32, 1.0] {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let first = mesh.points.len() as u32;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut at = [0.0; 3];
                (at[axis], at[u], at[v]) = (side * 0.5, a * 0.5, b * 0.5);
                mesh.points.push(at);
                let mut normal = [0.0; 3];
                normal[axis] = side;
                mesh.normals.push(normal);
            }
            let [a, b, c, d] = [0, 1, 2, 3].map(|k| first + k);
            mesh.triangles.extend(if side > 0.0 { [[a, b, c], [a, c, d]] } else { [[a, c, b], [a, d, c]] });
        }
    }
    mesh
}

#[test]
fn a_script_mesh_with_hard_edges_has_its_outline_closed_by_the_cooks_seams() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED a_script_mesh_with_hard_edges_has_its_outline_closed: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    gfx.use_graph(&frost_gfx::graph::Graph::implicit_3d().outlined()).unwrap();
    let (mut world, mut renderer) = world();
    world.make_mesh("ribbon", cube()).unwrap();
    // Turned to show three faces, and outlined three pixels wide in magenta.
    let thing = world.entities(world.component("Mesh").unwrap()).next().unwrap();
    let (transform, outline) = (world.component("Transform").unwrap(), world.component("Outline").unwrap());
    let (s, c) = (0.3f32.sin(), 0.3f32.cos());
    let (t, d) = (0.4f32.sin(), 0.4f32.cos());
    // A turn about y by 0.6 rad and then about x by 0.8 rad, as one quaternion.
    let turn = [c * t, s * d, -s * t, c * d];
    for (field, value) in ["qx", "qy", "qz", "qw"].iter().zip(turn) {
        world.set(thing, transform, field, Value::F32(value)).unwrap();
    }
    world.set(thing, transform, "z", Value::F32(-1.6)).unwrap();
    world.insert(thing, outline).unwrap();
    world.set(thing, outline, "color", Value::I32(0xff00ff)).unwrap();
    world.set(thing, outline, "width", Value::F32(3.0)).unwrap();
    let drawn = picture(&mut renderer, &world, &mut gfx);
    let pixel = |x: usize, y: usize| <[u8; 3]>::try_from(&drawn[(y * 48 + x) * 4..][..3]).unwrap();
    let background = [0x15, 0x17, 0x1c];
    let line = |p: [u8; 3]| p[0] > 0xc0 && p[1] < 0x40 && p[2] > 0xc0;
    // Every row with the cube in it meets the line first from either side: no gap at a
    // corner, where the faces' own normals would have parted the hull.
    let mut rows = 0;
    for y in 0..48 {
        let row: Vec<[u8; 3]> = (0..48).map(|x| pixel(x, y)).collect();
        let Some(first) = row.iter().position(|p| *p != background) else { continue };
        let last = row.iter().rposition(|p| *p != background).unwrap();
        if row[first..=last].iter().all(|p| line(*p)) {
            continue;
        }
        rows += 1;
        assert!(line(row[first]) && line(row[last]), "row {y}: {:?} .. {:?}", row[first], row[last]);
    }
    let seen = (0..48 * 48).filter(|at| pixel(at % 48, at / 48) != background).count();
    assert!(rows > 10, "the cube is seen: {rows} rows, {seen} pixels, {:?}", pixel(24, 24));
}
