//! Ambient occlusion: a floor meeting a wall, the light that is everywhere shaded in the
//! crease and nowhere else, and no other light shaded at all.
use super::*;

/// A cube `size` metres each way with its middle at `at`.
fn slab(at: [f32; 3], size: [f32; 3]) -> MeshDraw {
    let mut draw = placed(0, at[0], at[1], at[2]);
    for (axis, size) in size.into_iter().enumerate() {
        draw.rows[axis][axis] = size;
    }
    draw
}

/// A floor a metre under the eye and a wall five and a half metres ahead of it, seen down
/// -z through a lens of 90 degrees, 256 pixels each way: they meet at row 151.
fn room(gfx: &mut Gfx, graph: &Graph, view: &View3) -> Vec<u8> {
    gfx.use_graph(graph).unwrap();
    let meshes = [gfx.mesh(&cube([255, 255, 255, 255]), &Paint::default()).unwrap()];
    let target = gfx.target(256, 256).unwrap();
    let draws = [slab([0.0, -1.5, -5.0], [40.0, 1.0, 40.0]), slab([0.0, 0.0, -6.0], [40.0, 40.0, 1.0])];
    let batch = Batch {
        meshes: &draws,
        view: view.clone(),
        ..Batch::new(BACKGROUND, Camera::pixels(256.0, 256.0), &[])
    };
    gfx.render(&target, &batch, &[], &meshes);
    gfx.read(&target).unwrap()
}

fn lens() -> View3 {
    View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ..View3::default()
    }
}

#[test]
fn the_light_that_is_everywhere_is_shaded_in_a_crease_and_nowhere_else() {
    let Some(mut gfx) = gfx("the_light_that_is_everywhere_is_shaded_in_a_crease_and_nowhere_else") else {
        return;
    };
    let view = View3 { ambient: [1.0; 3], ..lens() };
    let plain = room(&mut gfx, &Graph::implicit_3d(), &view);
    assert!(pixels(&plain).iter().all(|p| *p == [255; 4]), "white in white light, everywhere");
    let built = gfx.pipelines_built();
    let shaded = room(&mut gfx, &Graph::implicit_3d().occluded(1.0, 1.0), &view);
    let made = gfx.pipelines_built();
    // In the open, floor and wall are as they were, to the byte.
    for (x, y) in [(128, 230), (40, 215), (128, 60), (200, 20)] {
        assert_eq!(pixel(&shaded, 256, x, y), [255; 4], "open at {x},{y}");
    }
    // Where they meet, both are darker, the darker the nearer the crease, and grey.
    let floor: Vec<u8> = (152..=160).map(|y| pixel(&shaded, 256, 128, y)[0]).collect();
    let wall: Vec<u8> = (140..=150).rev().map(|y| pixel(&shaded, 256, 128, y)[0]).collect();
    for side in [&floor, &wall] {
        assert!(side[0] < 235, "darker by the crease: {side:?}");
        assert!(
            side.windows(2).all(|pair| pair[0] <= pair[1].saturating_add(2)),
            "lighter away from it: {side:?}"
        );
    }
    let [r, g, b, a] = pixel(&shaded, 256, 128, 153);
    assert!(r == g && g == b && a == 255);
    // The same picture again, and no pipeline built by drawing.
    assert_eq!(room(&mut gfx, &Graph::implicit_3d().occluded(1.0, 1.0), &view), shaded);
    assert_eq!(gfx.pipelines_built(), made);
    assert!(made > built, "its pipelines were built when its graph was made ready");
    // What the lit pass read, half the frame each way: white in the open, grey in the
    // crease (the frame's row 152 is its row 76).
    let (width, height, ao) = gfx.read_target("ao").unwrap();
    assert_eq!((width, height), (128, 128));
    assert_eq!(pixel(&ao, 128, 64, 115)[0], 255);
    assert!(pixel(&ao, 128, 64, 76)[0] < 215);
    // No strength: no shade.
    let none = room(&mut gfx, &Graph::implicit_3d().occluded(1.0, 0.0), &view);
    assert_eq!(none, plain);
}

#[test]
fn direct_light_and_a_glow_are_untouched_by_ambient_occlusion() {
    let Some(mut gfx) = gfx("direct_light_and_a_glow_are_untouched_by_ambient_occlusion") else {
        return;
    };
    // No light that is everywhere: a low sun, and a lamp in the crease.
    let mut view = View3 { sun: [0.3, -0.5, -0.8], sun_color: [0.7, 0.6, 0.5], ..lens() };
    view.lights[0] = frost_gfx::PointLight {
        at: [0.5, -0.6, -5.0],
        range: 4.0,
        color: [0.2, 0.5, 0.9],
        cone: None,
        fog: 0.0,
    };
    view.count = 1;
    let plain = room(&mut gfx, &Graph::implicit_3d(), &view);
    let shaded = room(&mut gfx, &Graph::implicit_3d().occluded(1.0, 1.0), &view);
    assert!(pixel(&plain, 256, 128, 153)[0] > 20, "the crease is lit: {:?}", pixel(&plain, 256, 128, 153));
    assert_eq!(shaded, plain, "with no light that is everywhere, occlusion changes no pixel");
}

/// With four samples and faces culled, the distance is still drawn one sample a pixel, so
/// the occlusion the lit pass reads is the single-sampled one to the byte, and the crease
/// is shaded as it is there.
#[test]
fn four_samples_and_culled_faces_read_the_same_occlusion() {
    let Some(mut gfx) = gfx("four_samples_and_culled_faces_read_the_same_occlusion") else {
        return;
    };
    let view = View3 { ambient: [1.0; 3], ..lens() };
    let single = room(&mut gfx, &Graph::implicit_3d().occluded(1.0, 1.0), &view);
    let (_, _, ao) = gfx.read_target("ao").unwrap();
    let mut graph = Graph::implicit_3d().occluded(1.0, 1.0);
    graph.raster = frost_gfx::Raster { samples: 4, cull: true, ..frost_gfx::Raster::default() };
    let multi = room(&mut gfx, &graph, &view);
    assert_eq!(gfx.read_target("ao").unwrap().2, ao, "one sample a pixel, whatever the frame's");
    for (x, y) in [(128, 153), (128, 148), (60, 200), (128, 230)] {
        let (a, b) = (pixel(&single, 256, x, y), pixel(&multi, 256, x, y));
        assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1), "at {x},{y}: {a:?} and {b:?}");
    }
    assert!(pixel(&multi, 256, 128, 153)[0] < 235, "the crease is shaded");
}

/// An effect of a game's own that names `distance` beside the picture reads, at a pixel, how
/// many metres ahead the surface there is, and far past any where there is none; and the
/// picture under it is the one a graph without it draws.
#[test]
fn a_game_s_effect_reads_how_far_ahead_each_surface_is() {
    use frost_gfx::graph::{EffectSpec, Stage};
    let Some(mut gfx) = gfx("a_game_s_effect_reads_how_far_ahead_each_surface_is") else { return };
    let head =
        "fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {\nreturn ";
    // Metres in the red, a tenth each a level; what is past 1000 in the green.
    let metres = "vec4<f32>(ahead_at(under_two(at)) * 10.0 / 255.0, step(1000.0, ahead_at(under_two(at))), 0.0, 1.0);\n}";
    let shown = "one(under_one(at));\n}";
    let target = gfx.target(64, 64).unwrap();
    let mesh = [gfx.mesh(&cube([255, 255, 255, 255]), &Paint::default()).unwrap()];
    let view = View3 { ambient: [0.5; 3], ..lens() };
    for samples in [1, 4] {
        let mut drawn = |wgsl: &str, read: &[&str]| {
            let target_of =
                |name: &str, format| TargetSpec { name: name.to_owned(), format, size: Size::Frame };
            let own = |name: &str, work, into: &str, read: &[&str], depth: Option<&str>| PassSpec {
                name: name.to_owned(),
                work,
                into: into.to_owned(),
                read: read.iter().map(|read| (*read).to_owned()).collect(),
                depth: depth.map(str::to_owned),
            };
            let lens = Work::Effect { name: "lens".to_owned(), threshold: 0.0, strength: 1.0 };
            let stage = Stage { file: "lens.wgsl".to_owned(), wgsl: format!("{head}{wgsl}") };
            let graph = Graph {
                targets: vec![target_of("scene", Format::Rgba8), target_of("depth", Format::Depth)],
                passes: vec![
                    own("world", Work::Meshes, "scene", &[], Some("depth")),
                    own("lens", lens, FRAME, read, None),
                ],
                materials: Vec::new(),
                effects: vec![EffectSpec {
                    name: "lens".to_owned(),
                    reads: read.len(),
                    stage,
                    pictures: Vec::new(),
                }],
                raster: frost_gfx::Raster { samples, ..Default::default() },
            };
            gfx.use_graph(&graph).unwrap();
            // A cube a metre across whose front is 3.5 metres ahead, and one 7.5.
            let draws = [placed(0, -1.0, 0.0, -4.0), placed(0, 2.0, 0.0, -8.0)];
            let camera = Camera::pixels(64.0, 64.0);
            let batch = Batch { meshes: &draws, view: view.clone(), ..Batch::new(BACKGROUND, camera, &[]) };
            gfx.render(&target, &batch, &[], &mesh);
            gfx.read(&target).unwrap()
        };
        let read = drawn(metres, &["scene", "distance"]);
        let at = |x| pixel(&read, 64, x, 32);
        // The first cube's front spans x from -1.5 to -0.5 at 3.5 metres: pixels 18 to 27.
        assert_eq!(at(22), [35, 0, 0, 255], "{samples} samples: 3.5 metres");
        // The second's from 1.5 to 2.5 at 7.5 metres: pixels 38 to 43.
        assert_eq!(at(40), [75, 0, 0, 255], "7.5 metres");
        assert_eq!(at(60), [255, 255, 0, 255], "nothing there");
        assert!(drawn(shown, &["scene", "distance"]) == drawn(shown, &["scene"]), "the picture is as it was");
    }
}
