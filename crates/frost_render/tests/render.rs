//! Draws a world loaded the way a game makes one, on a real graphics adapter. On a
//! machine with no adapter the test says so and passes without drawing.

use frost_core::{Value, World};
use frost_gfx::graph::{PassSpec, Work};
use frost_gfx::{Camera, Color, Gfx, GfxError};
use frost_render::Renderer;

#[test]
fn a_world_is_drawn_with_layers_in_order() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED a_world_is_drawn_with_layers_in_order: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let mut world = World::new();
    let mut renderer = Renderer::new(&mut world).unwrap();
    let (transform, rect) = (world.component("Transform").unwrap(), world.component("Rect").unwrap());
    // The small red square is spawned first but sits on a higher layer than the bar.
    for (x, y, w, h, color, layer) in
        [(10.0, 10.0, 4.0, 4.0, 0xf2364b, 1), (10.0, 10.0, 20.0, 2.0, 0x5d616b, 0)]
    {
        let e = world.spawn();
        world.insert(e, transform).unwrap();
        world.insert(e, rect).unwrap();
        for (component, field, value) in
            [(transform, "x", x), (transform, "y", y), (rect, "w", w), (rect, "h", h)]
        {
            world.set(e, component, field, Value::F32(value)).unwrap();
        }
        world.set(e, rect, "color", Value::I32(color)).unwrap();
        world.set(e, rect, "layer", Value::I32(layer)).unwrap();
    }

    let target = gfx.target(20, 20).unwrap();
    let camera = Camera { left: 0.0, right: 20.0, bottom: 0.0, top: 20.0 };
    renderer.render(&world, &mut gfx, &target, Color::rgb(0x15171c), camera).unwrap();
    let rgba = gfx.read(&target).unwrap();
    let pixel = |x: usize, y: usize| &rgba[(y * 20 + x) * 4..][..4];
    assert_eq!(pixel(10, 10), [0xf2, 0x36, 0x4b, 255], "the square is over the bar");
    assert_eq!(pixel(10, 8), [0xf2, 0x36, 0x4b, 255], "the square alone");
    assert_eq!(pixel(2, 10), [0x5d, 0x61, 0x6b, 255], "the bar alone");
    assert_eq!(pixel(2, 2), [0x15, 0x17, 0x1c, 255], "the background");
}

#[test]
fn a_target_of_another_shape_shows_the_frame_unstretched_between_bars() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED a_target_of_another_shape_shows_the_frame_unstretched_between_bars: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let mut world = World::new();
    let mut renderer = Renderer::new(&mut world).unwrap();
    let (transform, rect) = (world.component("Transform").unwrap(), world.component("Rect").unwrap());
    // A square that fills the lower left quarter of a 20 by 20 frame, and a wide bar
    // that reaches far outside the frame on both sides.
    for (x, y, w, h, color) in [(5.0, 5.0, 10.0, 10.0, 0xf2364b), (10.0, 17.0, 200.0, 2.0, 0xd9b98a)] {
        let e = world.spawn();
        world.insert(e, transform).unwrap();
        world.insert(e, rect).unwrap();
        for (component, field, value) in
            [(transform, "x", x), (transform, "y", y), (rect, "w", w), (rect, "h", h)]
        {
            world.set(e, component, field, Value::F32(value)).unwrap();
        }
        world.set(e, rect, "color", Value::I32(color)).unwrap();
    }
    let (red, sand, clear) = ([0xf2, 0x36, 0x4b, 255], [0xd9, 0xb9, 0x8a, 255], [0x15, 0x17, 0x1c, 255]);
    let camera = Camera { left: 0.0, right: 20.0, bottom: 0.0, top: 20.0 };

    // Twice as wide as the frame: the frame is the middle 20 pixels, at one pixel a unit.
    let target = gfx.target(40, 20).unwrap();
    renderer.render(&world, &mut gfx, &target, Color::rgb(0x15171c), camera).unwrap();
    let rgba = gfx.read(&target).unwrap();
    let pixel = |x: usize, y: usize| &rgba[(y * 40 + x) * 4..][..4];
    assert_eq!((pixel(10, 15), pixel(19, 10)), (&red[..], &red[..]), "the square is still square");
    assert_eq!((pixel(20, 15), pixel(15, 9)), (&clear[..], &clear[..]), "and ten pixels each way");
    assert_eq!((pixel(10, 3), pixel(29, 3)), (&sand[..], &sand[..]), "the bar, inside the frame");
    assert_eq!(
        (pixel(9, 3), pixel(30, 3), pixel(0, 15)),
        (&clear[..], &clear[..], &clear[..]),
        "nothing in the bars"
    );

    // Twice as tall: the frame is the middle 20 rows.
    let target = gfx.target(20, 40).unwrap();
    renderer.render(&world, &mut gfx, &target, Color::rgb(0x15171c), camera).unwrap();
    let rgba = gfx.read(&target).unwrap();
    let pixel = |x: usize, y: usize| &rgba[(y * 20 + x) * 4..][..4];
    assert_eq!((pixel(0, 20), pixel(9, 29)), (&red[..], &red[..]));
    assert_eq!((pixel(0, 19), pixel(0, 30), pixel(10, 25)), (&clear[..], &clear[..], &clear[..]));
    assert_eq!((pixel(0, 13), pixel(19, 13)), (&sand[..], &sand[..]), "the bar spans the frame");
}

#[test]
fn the_reference_s_table_is_the_components_the_renderer_declares() {
    let mut world = World::new();
    Renderer::new(&mut world).unwrap();
    // What the world holds, as the table writes it: a line for what each component is
    // (its field cell empty), then a line a field.
    let mut declared = Vec::new();
    for component in world.components() {
        let schema = world.schema(component);
        declared.push(format!("`{}` | | | ", schema.name()));
        for field in schema.fields() {
            let (kind, default) = match &field.default {
                Value::F32(number) => ("number", number.to_string()),
                Value::F64(number) => ("number", number.to_string()),
                Value::I32(number) if field.role == frost_core::Role::Color => {
                    ("whole number", format!("`0x{number:06x}`"))
                }
                Value::I32(number) => ("whole number", number.to_string()),
                Value::U32(number) => ("whole number", number.to_string()),
                Value::Bool(flag) => ("true or false", flag.to_string()),
                Value::Str(text) => ("text", format!("`\"{text}\"`")),
            };
            declared.push(format!("`{}` | `{}` | {kind} | {default}", schema.name(), field.name));
        }
    }
    let cells = |line: &str| line.split('|').take(4).map(str::trim).collect::<Vec<_>>().join(" | ");
    let declared: Vec<String> = declared.iter().map(|line| cells(line)).collect();
    // A row of a run of fields, `p0`..`p7`, is a line for each.
    let run = |line: String| -> Vec<String> {
        let Some((before, after)) = line.split_once("`p0`..`p7`") else { return vec![line] };
        (0..8).map(|at| format!("{before}`p{at}`{after}")).collect()
    };
    let table: Vec<String> = frost_render::REFERENCE
        .lines()
        .filter(|line| line.starts_with("| `"))
        .flat_map(|line| run(cells(&line[1..])))
        .collect();
    assert_eq!(table, declared, "every field, with its type and default, in the order declared");
}

/// A cube one unit each way, about its middle, one colour, each face its own corners.
fn cube(color: [u8; 4]) -> frost_render::MeshData {
    let mut mesh = frost_render::MeshData::default();
    for axis in 0..3 {
        for side in [-1.0f32, 1.0] {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let first = mesh.positions.len() as u32;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut p = [0.0; 3];
                (p[axis], p[u], p[v]) = (side * 0.5, a * 0.5, b * 0.5);
                let mut normal = [0.0; 3];
                normal[axis] = side;
                mesh.positions.push(p);
                mesh.normals.push(normal);
                mesh.colors.push(color);
            }
            mesh.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        }
    }
    mesh
}

#[test]
fn a_3d_world_draws_its_meshes_as_its_camera_sees_them_lit_with_its_text_over_them() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED a_3d_world_draws_its_meshes: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let mut renderer = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    gfx.use_graph(&frost_gfx::graph::Graph::implicit_3d()).unwrap();
    renderer.set_mesh("cube.glb", cube([255, 0, 0, 255]));
    let c = |name: &str| world.component(name).unwrap();
    let (transform, mesh, light, camera, rect) =
        (c("Transform"), c("Mesh"), c("Light"), c("Camera"), c("Rect"));
    let screen = c("Screen");
    let thing = |world: &mut World,
                 parts: &[frost_core::ComponentId],
                 fields: &[(frost_core::ComponentId, &str, Value)]| {
        let e = world.spawn();
        for part in parts {
            world.insert(e, *part).unwrap();
        }
        for (component, field, value) in fields {
            world.set(e, *component, field, value.clone()).unwrap();
        }
        e
    };
    // A cube 3 ahead of a camera at the origin (put there by the shelf it is under), a
    // nearer one 2 ahead to the right, lit by a light that is everywhere; a dark square of
    // the interface in a corner.
    let text = |s: &str| Value::Str(s.to_owned());
    let parent = world.declare(frost_core::parent_schema()).unwrap();
    let shelf = thing(&mut world, &[transform], &[(transform, "z", Value::F32(-3.0))]);
    world.name(shelf, "shelf").unwrap();
    thing(
        &mut world,
        &[transform, mesh, parent],
        &[(mesh, "file", text("cube.glb")), (parent, "of", text("shelf"))],
    );
    thing(
        &mut world,
        &[transform, mesh],
        &[
            (transform, "x", Value::F32(0.9)),
            (transform, "z", Value::F32(-2.0)),
            (mesh, "file", text("cube.glb")),
            (mesh, "tint", Value::I32(0x0000ff)),
        ],
    );
    thing(&mut world, &[transform, camera], &[(camera, "fov", Value::F32(90.0))]);
    thing(&mut world, &[light], &[(light, "kind", text("ambient"))]);
    thing(
        &mut world,
        &[transform, rect, screen],
        &[
            (transform, "x", Value::F32(2.0)),
            (transform, "y", Value::F32(2.0)),
            (rect, "w", Value::F32(4.0)),
            (rect, "h", Value::F32(4.0)),
            (rect, "color", Value::I32(0x101010)),
        ],
    );
    let target = gfx.target(40, 40).unwrap();
    renderer
        .render(
            &world,
            &mut gfx,
            &target,
            Color::rgb(0x15171c),
            Camera { left: 0.0, right: 40.0, bottom: 0.0, top: 40.0 },
        )
        .unwrap();
    let rgba = gfx.read(&target).unwrap();
    let pixel =
        |x: usize, y: usize| [rgba[(y * 40 + x) * 4], rgba[(y * 40 + x) * 4 + 1], rgba[(y * 40 + x) * 4 + 2]];
    assert_eq!(pixel(18, 20), [255, 0, 0], "the far cube, red, where its shelf puts it");
    assert_eq!(pixel(31, 20), [0, 0, 0], "the near one, tinted blue on red: nothing left of red");
    assert_eq!(pixel(20, 4), [0x15, 0x17, 0x1c], "below the cubes, the background");
    assert_eq!(pixel(1, 38), [0x10, 0x10, 0x10], "the interface's square over it all, in its own corner");
}

#[test]
fn a_material_is_given_its_numbers_by_one_thing_and_named_only_when_declared() {
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let mut renderer = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    renderer.set_materials(
        &[frost_gfx::graph::MaterialSpec { name: "road".to_owned(), ..Default::default() }],
        &[],
    );
    let (mesh, material) = (world.component("Mesh").unwrap(), world.component("Material").unwrap());
    let thing = |world: &mut World, name: &str, part, field: &str, value: &str| {
        let e = world.spawn();
        world.name(e, name).unwrap();
        world.insert(e, part).unwrap();
        world.set(e, part, field, Value::Str(value.to_owned())).unwrap();
        e
    };
    thing(&mut world, "numbers", material, "of", "road");
    thing(&mut world, "crate", mesh, "material", "road");
    assert_eq!(renderer.check_materials(&world), Ok(()));
    let stray = thing(&mut world, "beam", mesh, "material", "glass");
    assert_eq!(
        renderer.check_materials(&world).unwrap_err(),
        "`beam.Mesh` is drawn with material `glass`, and [render.materials] declares road"
    );
    assert!(world.despawn(stray));
    thing(&mut world, "more", material, "of", "road");
    assert_eq!(
        renderer.check_materials(&world).unwrap_err(),
        "`more.Material` gives the numbers of material `road`, which `numbers.Material` already gives: one thing gives a material its numbers"
    );
}

#[test]
fn a_pass_is_given_its_numbers_by_one_thing_and_only_when_the_graph_has_it() {
    let mut world = World::new();
    let mut renderer = Renderer::new(&mut world).unwrap();
    let pass = |name: &str, work| PassSpec {
        name: name.to_owned(),
        work,
        into: String::new(),
        read: Vec::new(),
        depth: None,
    };
    let add = Work::Effect { name: "add".to_owned(), threshold: 0.0, strength: 1.0 };
    renderer.set_passes(&[pass("world", Work::Meshes), pass("bloom", add)]);
    let pass = world.component("Pass").unwrap();
    let thing = |world: &mut World, name: &str, of: &str| {
        let e = world.spawn();
        world.name(e, name).unwrap();
        world.insert(e, pass).unwrap();
        world.set(e, pass, "of", Value::Str(of.to_owned())).unwrap();
        e
    };
    let glow = thing(&mut world, "glow", "bloom");
    assert_eq!(renderer.check_passes(&world), Ok(()));
    let stray = thing(&mut world, "lens", "panini");
    assert_eq!(
        renderer.check_passes(&world).unwrap_err(),
        "`lens.Pass` gives the numbers of pass `panini`, and the frame graph's passes are world, bloom"
    );
    assert!(world.despawn(stray));
    let more = thing(&mut world, "more", "bloom");
    assert_eq!(
        renderer.check_passes(&world).unwrap_err(),
        "`more.Pass` gives the numbers of pass `bloom`, which `glow.Pass` already gives: one thing gives a pass its numbers"
    );
    assert!(world.despawn(more));
    // A pass that draws may rest; an effect may not.
    let still = thing(&mut world, "still", "world");
    world.set(still, pass, "on", Value::Bool(false)).unwrap();
    assert_eq!(renderer.check_passes(&world), Ok(()));
    world.set(glow, pass, "on", Value::Bool(false)).unwrap();
    assert!(renderer.check_passes(&world).unwrap_err().starts_with("`glow.Pass` puts pass `bloom` to rest"));
}

#[test]
fn a_model_s_picture_goes_up_with_its_levels_lets_its_pixels_go_and_is_asked_for_again_on_a_new_device() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED a_model_s_picture_goes_up_with_its_levels: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let mut renderer = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    let levels = || vec![vec![200; 4 * 4 * 4], vec![150; 2 * 2 * 4], vec![100; 4]];
    renderer.set_model_picture("crate.glb#0", 4, 4, levels()).unwrap();
    // Wrong levels are refused before anything is drawn.
    assert!(renderer.set_model_picture("bad", 4, 4, vec![vec![0; 64], vec![0; 3]]).is_ok());
    let target = gfx.target(8, 8).unwrap();
    let camera = Camera { left: 0.0, right: 8.0, bottom: 0.0, top: 8.0 };
    assert!(
        renderer.render(&world, &mut gfx, &target, Color::rgb(0), camera).is_err(),
        "a level of the wrong size"
    );
    renderer.set_model_picture("bad", 4, 4, levels()).unwrap();
    assert!(!renderer.model_pictures_lost());
    renderer.render(&world, &mut gfx, &target, Color::rgb(0), camera).unwrap();
    assert!(!renderer.model_pictures_lost(), "on the device, its pixels let go");
    renderer.device_changed();
    assert!(renderer.model_pictures_lost(), "a new device: they are asked for again");
    renderer.set_model_picture("crate.glb#0", 4, 4, levels()).unwrap();
    renderer.set_model_picture("bad", 4, 4, levels()).unwrap();
    assert!(!renderer.model_pictures_lost());
    renderer.render(&world, &mut gfx, &target, Color::rgb(0), camera).unwrap();
}

#[test]
fn a_sky_is_drawn_behind_the_meshes_by_its_time_and_lights_them_and_none_draws_nothing() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED a_sky_is_drawn_behind_the_meshes: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let mut renderer = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    gfx.use_graph(&frost_gfx::graph::Graph::implicit_sky()).unwrap();
    renderer.set_mesh("cube.glb", cube([255, 255, 255, 255]));
    let c = |name: &str| world.component(name).unwrap();
    let (transform, mesh, camera, sky) = (c("Transform"), c("Mesh"), c("Camera"), c("Sky"));
    let e = world.spawn();
    world.insert(e, transform).unwrap();
    world.insert(e, camera).unwrap();
    world.set(e, camera, "fov", Value::F32(90.0)).unwrap();
    // A white cube 3 ahead, a little up, its face to the camera.
    let cube_thing = world.spawn();
    world.insert(cube_thing, transform).unwrap();
    world.insert(cube_thing, mesh).unwrap();
    world.set(cube_thing, transform, "z", Value::F32(-3.0)).unwrap();
    world.set(cube_thing, transform, "y", Value::F32(1.0)).unwrap();
    world.set(cube_thing, mesh, "file", Value::Str("cube.glb".to_owned())).unwrap();
    let target = gfx.target(40, 40).unwrap();
    let mut draw = |world: &World| {
        let frame = Camera { left: 0.0, right: 40.0, bottom: 0.0, top: 40.0 };
        renderer.render(world, &mut gfx, &target, Color::rgb(0x15171c), frame).unwrap();
        let rgba = gfx.read(&target).unwrap();
        move |x: usize, y: usize| [0, 1, 2].map(|c| rgba[(y * 40 + x) * 4 + c])
    };
    let none = draw(&world);
    assert_eq!(none(20, 2), [0x15, 0x17, 0x1c], "no Sky: the sky pass draws nothing over the background");
    assert_eq!(none(20, 10), [0, 0, 0], "and the cube is lit by nothing");

    let the_sky = world.spawn();
    world.insert(the_sky, sky).unwrap();
    // Noon, the sun's path turned round so that it is behind the camera.
    world.set(the_sky, sky, "time", Value::F32(12.0)).unwrap();
    world.set(the_sky, sky, "turn", Value::F32(180.0)).unwrap();
    let noon = draw(&world);
    let (top, middle, bottom) = (noon(20, 0), noon(20, 19), noon(20, 39));
    assert!(u16::from(top[2]) > u16::from(top[0]) + 120, "straight up is deep blue: {top:?}");
    assert!(u16::from(middle[0]) > u16::from(top[0]) + 80, "the horizon is pale: {middle:?}");
    let ground = [0x5d, 0x5a, 0x52];
    assert!(bottom.iter().zip(ground).all(|(a, b)| a.abs_diff(b) <= 1), "below, the ground: {bottom:?}");
    let lit_at_noon = noon(20, 10);
    assert!(lit_at_noon.iter().all(|c| *c > 60), "the cube is lit by the sky and the sun: {lit_at_noon:?}");

    world.set(the_sky, sky, "time", Value::F32(24.0)).unwrap();
    let midnight = draw(&world);
    assert!(midnight(20, 0).iter().all(|c| *c < 30), "a night sky: {:?}", midnight(20, 0));
    let lit_at_midnight = midnight(20, 10);
    assert!(
        lit_at_midnight[0] < lit_at_noon[0] / 3 && lit_at_midnight[2] > lit_at_midnight[0],
        "by night the cube is dim and blue: {lit_at_midnight:?}"
    );
}
