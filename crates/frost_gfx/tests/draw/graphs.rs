//! The frame graph and meshes: passes, targets, effects, lit meshes, materials, specks.

use frost_gfx::graph::{
    EffectSpec, Format, Graph, MaterialSpec, PassSpec, Size, Stage, TargetSpec, Work, BUILT_IN, EFFECTS,
    FRAME,
};
use frost_gfx::{MeshData, MeshDraw, Paint, PointLight, View3};

use super::*;

fn pass(name: &str, work: Work, into: &str, read: &[&str]) -> PassSpec {
    let read = read.iter().map(|read| (*read).to_owned()).collect();
    PassSpec { name: name.to_owned(), work, into: into.to_owned(), read, depth: None }
}

fn layers(from: i32, to: i32) -> Work {
    Work::Layers { from, to }
}

fn effect(name: &str) -> Work {
    Work::Effect { name: name.to_owned(), threshold: 0.5, strength: 1.0 }
}

fn scene(name: &str, size: Size) -> TargetSpec {
    TargetSpec { name: name.to_owned(), format: Format::Rgba8, size }
}

/// A frame with something of everything the quads do: flat, see-through, added, a
/// picture, turned; on three layers, and a bar over the right edge.
fn draw(gfx: &mut Gfx, target: &frost_gfx::Target) -> Vec<u8> {
    let image = gfx.image(2, 1, &[255, 255, 255, 255, 40, 200, 90, 128], Filter::Nearest).unwrap();
    let quads = [
        quad(10.0, 10.0, 12.0, 12.0, RED),
        Quad { color: Color { a: 128, ..SAND }, ..quad(14.0, 12.0, 10.0, 8.0, SAND) },
        Quad { image: Some(0), ..quad(24.0, 8.0, 8.0, 8.0, Color::rgb(0xffffff)) },
        Quad { add: 1.0, ..quad(20.0, 16.0, 10.0, 6.0, Color::rgb(0x303060)) },
        Quad { rotation: 0.5, ..quad(30.0, 14.0, 6.0, 2.0, SAND) },
        quad(38.0, 10.0, 4.0, 20.0, Color::rgb(0x101010)),
    ];
    let marks = [(-3, 0), (0, 2), (100, 4)];
    let batch =
        Batch { layers: &marks, over: 5, ..Batch::new(BACKGROUND, Camera::pixels(40.0, 20.0), &quads) };
    gfx.render(target, &batch, &[image], &[]);
    gfx.read(target).unwrap()
}

#[test]
fn a_graph_that_draws_through_targets_and_copies_is_the_implicit_graph_s_picture() {
    let Some(mut gfx) = gfx("a_graph_that_draws_through_targets_and_copies_is_the_implicit_graph_s_picture")
    else {
        return;
    };
    let target = gfx.target(40, 20).unwrap();
    let implicit = draw(&mut gfx, &target);
    let graph = Graph {
        targets: vec![scene("scene", Size::Frame), scene("unused", Size::Frame)],
        passes: vec![
            pass("world", layers(i32::MIN, 99), "scene", &[]),
            pass("debug", effect("copy"), "unused", &["scene"]),
            pass("show", effect("copy"), FRAME, &["scene"]),
            pass("ui", layers(100, i32::MAX), FRAME, &[]),
        ],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    };
    gfx.use_graph(&graph).unwrap();
    assert_eq!(gfx.graph().culled, ["debug"]);
    let built = gfx.pipelines_built();
    assert_eq!(pixels(&draw(&mut gfx, &target)), pixels(&implicit), "the same picture, pixel for pixel");
    // Another size of frame makes the targets again, and no pipeline.
    let wide = gfx.target(80, 20).unwrap();
    draw(&mut gfx, &wide);
    assert_eq!(pixels(&draw(&mut gfx, &target)), pixels(&implicit));
    assert_eq!(gfx.pipelines_built(), built, "targets are made, pipelines never, while drawing");
    // The same graph again costs nothing; the implicit one draws as it did.
    gfx.use_graph(&graph).unwrap();
    assert_eq!(gfx.pipelines_built(), built);
    gfx.use_graph(&Graph::implicit()).unwrap();
    assert_eq!(pixels(&draw(&mut gfx, &target)), pixels(&implicit));
}

#[test]
fn a_target_of_the_graph_reads_back_as_the_last_frame_left_it() {
    let Some(mut gfx) = gfx("a_target_of_the_graph_reads_back_as_the_last_frame_left_it") else {
        return;
    };
    let light = TargetSpec { name: "light".to_owned(), format: Format::Rgba16Float, size: Size::Divided(2) };
    let graph = Graph {
        targets: vec![scene("scene", Size::Frame), light],
        passes: vec![
            pass("world", layers(i32::MIN, i32::MAX), "scene", &[]),
            pass("half", effect("copy"), "light", &["scene"]),
            pass("show", effect("add"), FRAME, &["scene", "light"]),
        ],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    };
    gfx.use_graph(&graph).unwrap();
    let target = gfx.target(8, 4).unwrap();
    assert!(gfx.read_target("scene").is_err(), "nothing is drawn yet");
    let quads = [quad(2.0, 2.0, 4.0, 4.0, RED)];
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(8.0, 4.0), &quads), &[], &[]);
    let (width, height, scene) = gfx.read_target("scene").unwrap();
    assert_eq!(
        (width, height, pixel(&scene, 8, 1, 1), pixel(&scene, 8, 6, 1)),
        (8, 4, bytes(RED), bytes(BACKGROUND))
    );
    let (width, height, light) = gfx.read_target("light").unwrap();
    assert_eq!(
        (width, height, pixel(&light, 4, 0, 0)),
        (4, 2, bytes(RED)),
        "half the size, 16-bit, cut to bytes"
    );
    let refused = gfx.read_target("frame").unwrap_err().to_string();
    assert!(refused.contains("no target `frame`"), "{refused}");
}

#[test]
fn a_bright_quad_glows_over_its_edges_and_the_bars_do_not() {
    let Some(mut gfx) = gfx("a_bright_quad_glows_over_its_edges_and_the_bars_do_not") else {
        return;
    };
    let graph = Graph {
        targets: vec![
            scene("scene", Size::Frame),
            scene("glow", Size::Divided(4)),
            scene("soft", Size::Divided(4)),
        ],
        passes: vec![
            pass("world", layers(i32::MIN, i32::MAX), "scene", &[]),
            pass("bright", effect("bright"), "glow", &["scene"]),
            pass("soften", effect("blur"), "soft", &["glow"]),
            pass("bloom", effect("add"), FRAME, &["scene", "soft"]),
        ],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    };
    gfx.use_graph(&graph).unwrap();
    let target = gfx.target(64, 32).unwrap();
    let white = Color::rgb(0xffffff);
    // A white square in the middle, and a bar of the background down the left edge.
    let quads = [quad(32.0, 16.0, 8.0, 8.0, white), quad(4.0, 16.0, 8.0, 32.0, BACKGROUND)];
    let batch = Batch { over: 1, ..Batch::new(BACKGROUND, Camera::pixels(64.0, 32.0), &quads) };
    gfx.render(&target, &batch, &[], &[]);
    let rgba = gfx.read(&target).unwrap();
    assert_eq!(pixel(&rgba, 64, 32, 16), bytes(white), "the square itself");
    let beside = pixel(&rgba, 64, 38, 16);
    assert!(beside[0] > BACKGROUND.r + 20, "light spills past the square's edge: {beside:?}");
    let far = pixel(&rgba, 64, 60, 2);
    assert_eq!(far, bytes(BACKGROUND), "far from it nothing glows");
    assert_eq!(pixel(&rgba, 64, 4, 16), bytes(BACKGROUND), "the bar is drawn after the glow");
}

/// A unit cube about the origin, each face its own four corners.
pub(super) fn cube(color: [u8; 4]) -> MeshData {
    let mut mesh = MeshData::default();
    for axis in 0..3 {
        for side in [-1.0f32, 1.0] {
            let mut normal = [0.0; 3];
            normal[axis] = side;
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let first = mesh.positions.len() as u32;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut p = [0.0; 3];
                p[axis] = side * 0.5;
                p[u] = a * 0.5;
                p[v] = b * 0.5;
                mesh.positions.push(p);
                mesh.normals.push(normal);
                mesh.colors.push(color);
            }
            mesh.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        }
    }
    mesh
}

pub(super) fn placed(mesh: u32, x: f32, y: f32, z: f32) -> MeshDraw {
    MeshDraw {
        mesh,
        rows: [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.0; 4],
        look: MeshDraw::MODEL_S,
        emission: [0.0; 4],
        tile: None,
        skin: 0,
        dither: 0.0,
        outline: frost_gfx::MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
        impostors: false,
    }
}

#[test]
fn meshes_are_lit_and_the_nearer_hides_the_farther_whatever_their_order() {
    let Some(mut gfx) = gfx("meshes_are_lit_and_the_nearer_hides_the_farther_whatever_their_order") else {
        return;
    };
    let graph = Graph {
        targets: vec![TargetSpec { name: "depth".to_owned(), format: Format::Depth, size: Size::Frame }],
        passes: vec![PassSpec {
            name: "world".to_owned(),
            work: Work::Meshes,
            into: FRAME.to_owned(),
            read: vec![],
            depth: Some("depth".to_owned()),
        }],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    };
    gfx.use_graph(&graph).unwrap();
    let meshes = [
        gfx.mesh(&cube([255, 0, 0, 255]), &Paint::default()).unwrap(),
        gfx.mesh(&cube([0, 0, 255, 255]), &Paint::default()).unwrap(),
    ];
    let target = gfx.target(64, 64).unwrap();
    // Looking down -z from the origin, 90 degrees across: a lens of focal length 1.
    let mut view = View3::default();
    let near = 0.1;
    view.clip = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, near, 0.0];
    view.ambient = [1.0; 3];
    // The red cube near, the blue one behind it and to the right; drawn far first.
    let draws = [placed(0, 0.0, 0.0, -3.0), placed(1, 1.2, 0.0, -6.0)];
    let mut ordered = [draws[1], draws[0]];
    ordered.sort_by_key(|draw| draw.mesh);
    for draws in [ordered, [draws[1], draws[0]]] {
        let batch = Batch {
            meshes: &draws,
            view: view.clone(),
            ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[])
        };
        gfx.render(&target, &batch, &[], &meshes);
        let rgba = gfx.read(&target).unwrap();
        assert_eq!(pixel(&rgba, 64, 32, 32), [255, 0, 0, 255], "the near cube in the middle");
        assert_eq!(pixel(&rgba, 64, 39, 32), [0, 0, 255, 255], "the far one beside it");
        assert_eq!(pixel(&rgba, 64, 2, 2), bytes(BACKGROUND));
    }
    let built = gfx.pipelines_built();
    // The sun from straight ahead lights the faces that look at it, and no more.
    view.ambient = [0.0; 3];
    view.sun = [0.0, 0.0, -1.0];
    view.sun_color = [0.5, 0.5, 0.5];
    let batch =
        Batch { meshes: &draws[..1], view, ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[]) };
    gfx.render(&target, &batch, &[], &meshes);
    let rgba = gfx.read(&target).unwrap();
    let lit = pixel(&rgba, 64, 32, 32);
    // Half the sun on red, in linear light and written back as sRGB: 0.5 is 188, less
    // what the surface's shine takes (Fresnel); and the faint white shine a rough
    // plastic has, on every channel alike.
    assert!((182..=188).contains(&lit[0]), "half the sun on red: {lit:?}");
    assert!(lit[1] == lit[2] && (8..=24).contains(&lit[1]), "a faint white shine: {lit:?}");
    assert_eq!(gfx.pipelines_built(), built);
}

#[test]
fn a_paint_glows_without_light_and_leaves_out_what_its_mask_says() {
    let Some(mut gfx) = gfx("a_paint_glows_without_light_and_leaves_out_what_its_mask_says") else {
        return;
    };
    let graph = Graph {
        targets: vec![TargetSpec { name: "depth".to_owned(), format: Format::Depth, size: Size::Frame }],
        passes: vec![PassSpec {
            name: "world".to_owned(),
            work: Work::Meshes,
            into: FRAME.to_owned(),
            read: vec![],
            depth: Some("depth".to_owned()),
        }],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    };
    gfx.use_graph(&graph).unwrap();
    // No light at all but the glow; and a see-through picture under a mask.
    let glowing = Paint { glow_factor: [0.0, 1.0, 0.0, 0.0], ..Paint::default() };
    let glow = gfx.image(1, 1, &[255, 255, 255, 255], Filter::Nearest).unwrap();
    let glowing = Paint { glow: Some(&glow), ..glowing };
    let clear_picture = gfx.image(1, 1, &[255, 255, 255, 0], Filter::Nearest).unwrap();
    let masked = Paint { base: Some(&clear_picture), glow_factor: [1.0, 1.0, 1.0, 0.5], ..Paint::default() };
    let meshes = [
        gfx.mesh(&cube([255, 255, 255, 255]), &glowing).unwrap(),
        gfx.mesh(&cube([255, 255, 255, 255]), &masked).unwrap(),
    ];
    let target = gfx.target(64, 64).unwrap();
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ..View3::default()
    };
    let draws = [placed(0, -1.0, 0.0, -3.0), placed(1, 1.0, 0.0, -3.0)];
    let batch = Batch {
        meshes: &draws,
        view: view.clone(),
        ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[])
    };
    gfx.render(&target, &batch, &[], &meshes);
    let rgba = gfx.read(&target).unwrap();
    assert_eq!(pixel(&rgba, 64, 21, 32), [0, 255, 0, 255], "the glow, with no light to see it by");
    assert_eq!(pixel(&rgba, 64, 43, 32), bytes(BACKGROUND), "under its mask: not drawn");
}

/// glTF's emissive colour is its factor times its picture, and a material with no
/// picture glows by its factor alone (an ember's `emissiveFactor`): the part's glow
/// picture, when it has none, is white, as its base colour's is.
#[test]
fn a_glow_with_no_picture_glows_by_its_factor() {
    let Some(mut gfx) = gfx("a_glow_with_no_picture_glows_by_its_factor") else {
        return;
    };
    let graph = Graph {
        targets: vec![TargetSpec { name: "depth".to_owned(), format: Format::Depth, size: Size::Frame }],
        passes: vec![PassSpec {
            name: "world".to_owned(),
            work: Work::Meshes,
            into: FRAME.to_owned(),
            read: vec![],
            depth: Some("depth".to_owned()),
        }],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    };
    gfx.use_graph(&graph).unwrap();
    let glowing = Paint { glow_factor: [1.0, 0.0, 0.0, 0.0], ..Paint::default() };
    let dark = Paint::default();
    let meshes =
        [gfx.mesh(&cube([0, 0, 0, 255]), &glowing).unwrap(), gfx.mesh(&cube([0, 0, 0, 255]), &dark).unwrap()];
    let target = gfx.target(64, 64).unwrap();
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ..View3::default()
    };
    let draws = [placed(0, -1.0, 0.0, -3.0), placed(1, 1.0, 0.0, -3.0)];
    let batch = Batch {
        meshes: &draws,
        view: view.clone(),
        ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[])
    };
    gfx.render(&target, &batch, &[], &meshes);
    let rgba = gfx.read(&target).unwrap();
    assert_eq!(pixel(&rgba, 64, 21, 32), [255, 0, 0, 255], "the factor alone glows");
    assert_eq!(pixel(&rgba, 64, 43, 32), [0, 0, 0, 255], "no factor, no glow, no light: black");
}

#[test]
fn a_panini_pass_of_no_distance_is_the_picture_and_one_of_some_keeps_its_middle() {
    let Some(mut gfx) = gfx("a_panini_pass_of_no_distance_is_the_picture_and_one_of_some_keeps_its_middle")
    else {
        return;
    };
    let lens = |strength: f32| PassSpec {
        name: "lens".to_owned(),
        work: Work::Effect { name: "panini".to_owned(), threshold: 0.0, strength },
        into: FRAME.to_owned(),
        read: vec!["scene".to_owned()],
        depth: None,
    };
    let graph = |strength| Graph {
        targets: vec![scene("scene", Size::Frame)],
        passes: vec![pass("world", layers(i32::MIN, i32::MAX), "scene", &[]), lens(strength)],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    };
    // Stripes across a wide view: one pixel each of red, green, blue, a white middle.
    let colours = [0xff0000, 0x00ff00, 0x0000ff];
    let mut quads: Vec<Quad> =
        (0..64).map(|x| quad(x as f32 + 0.5, 16.0, 1.0, 32.0, Color::rgb(colours[x % 3]))).collect();
    quads.push(quad(32.0, 16.0, 2.0, 32.0, Color::rgb(0xffffff)));
    let view = View3 {
        clip: {
            let mut m = View3::default().clip;
            m[0] = 1.0 / 1.732;
            m
        },
        ..View3::default()
    };
    let target = gfx.target(64, 32).unwrap();
    let drawn = |gfx: &mut Gfx, strength| {
        gfx.use_graph(&graph(strength)).unwrap();
        let batch =
            Batch { view: view.clone(), ..Batch::new(BACKGROUND, Camera::pixels(64.0, 32.0), &quads) };
        gfx.render(&target, &batch, &[], &[]);
        gfx.read(&target).unwrap()
    };
    let plain = {
        let mut copy = graph(0.0);
        copy.passes[1].work = effect("copy");
        gfx.use_graph(&copy).unwrap();
        let batch =
            Batch { view: view.clone(), ..Batch::new(BACKGROUND, Camera::pixels(64.0, 32.0), &quads) };
        gfx.render(&target, &batch, &[], &[]);
        gfx.read(&target).unwrap()
    };
    assert_eq!(drawn(&mut gfx, 0.0), plain, "no distance: the picture as it was, every pixel");
    let bent = drawn(&mut gfx, 0.6);
    assert_eq!(pixel(&bent, 64, 32, 16), [255, 255, 255, 255], "the middle stays");
    assert_ne!(bent, plain, "the rest is bent");
}

pub(super) fn material(vertex: &str, fragment: Option<&str>) -> MaterialSpec {
    let stage = |file: &str, wgsl: &str| Stage { file: file.to_owned(), wgsl: wgsl.to_owned() };
    MaterialSpec {
        name: "shift".to_owned(),
        vertex: Some(stage("shaders/shift.wgsl", vertex)),
        fragment: fragment.map(|wgsl| stage("shaders/paint.wgsl", wgsl)),
        ..MaterialSpec::default()
    }
}

#[test]
fn a_material_moves_and_paints_what_it_draws_by_its_numbers_alone() {
    let Some(mut gfx) = gfx("a_material_moves_and_paints_what_it_draws_by_its_numbers_alone") else {
        return;
    };
    let shift = "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return world + vec3<f32>(p[0].x, 0.0, 0.0);\n}";
    let paint = "fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {\n    return vec4<f32>(p[1].xyz, 1.0);\n}";
    let graph = Graph {
        targets: vec![TargetSpec { name: "depth".to_owned(), format: Format::Depth, size: Size::Frame }],
        passes: vec![PassSpec {
            name: "world".to_owned(),
            work: Work::Meshes,
            into: FRAME.to_owned(),
            read: vec![],
            depth: Some("depth".to_owned()),
        }],
        materials: vec![material(shift, Some(paint))],
        effects: Vec::new(),
        raster: Default::default(),
    };
    gfx.use_graph(&graph).unwrap();
    let meshes = [gfx.mesh(&cube([255, 0, 0, 255]), &Paint::default()).unwrap()];
    let target = gfx.target(64, 64).unwrap();
    let mut materials = [[0.0; 16]; 8];
    // The material's numbers: moved 1.5 to the right, painted green.
    materials[0][..8].copy_from_slice(&[1.5, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [1.0; 3],
        materials,
        ..View3::default()
    };
    let plain = placed(0, 0.0, 0.0, -3.0);
    let draws = [plain, MeshDraw { material: 1, ..placed(0, 0.0, 2.0, -3.0) }];
    let batch = Batch {
        meshes: &draws,
        view: view.clone(),
        ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[])
    };
    gfx.render(&target, &batch, &[], &meshes);
    let rgba = gfx.read(&target).unwrap();
    assert_eq!(pixel(&rgba, 64, 32, 32), [255, 0, 0, 255], "the plain cube where it is, red");
    assert_eq!(pixel(&rgba, 64, 48, 11), [0, 255, 0, 255], "the other moved right and painted green");
    assert_eq!(pixel(&rgba, 64, 32, 11), bytes(BACKGROUND), "not where it is");
}

#[test]
fn a_material_s_light_is_what_each_light_gives_its_surface() {
    let Some(mut gfx) = gfx("a_material_s_light_is_what_each_light_gives_its_surface") else {
        return;
    };
    // Its numbers' colour wherever the light reaches, whatever the surface and the light are.
    let light = "fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return p[0].xyz * reach * step(0.5, dot(n, towards)) * step(0.5, radiance.r);\n}";
    let toon = MaterialSpec {
        name: "toon".to_owned(),
        light: Some(Stage { file: "toon.wgsl".to_owned(), wgsl: light.to_owned() }),
        ..MaterialSpec::default()
    };
    let graph = Graph {
        targets: vec![TargetSpec { name: "depth".to_owned(), format: Format::Depth, size: Size::Frame }],
        passes: vec![PassSpec {
            name: "world".to_owned(),
            work: Work::Meshes,
            into: FRAME.to_owned(),
            read: vec![],
            depth: Some("depth".to_owned()),
        }],
        materials: vec![toon],
        effects: Vec::new(),
        raster: Default::default(),
    };
    gfx.use_graph(&graph).unwrap();
    let meshes = [gfx.mesh(&cube([255, 0, 0, 255]), &Paint::default()).unwrap()];
    let target = gfx.target(64, 64).unwrap();
    let mut materials = [[0.0; 16]; 8];
    materials[0][..8].copy_from_slice(&[0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    // No light that is everywhere: a sun alone, shining on the faces turned to the eye.
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        sun: [0.0, 0.0, -1.0],
        sun_color: [1.0; 3],
        materials,
        ..View3::default()
    };
    let draws = [placed(0, 0.0, 0.0, -3.0), MeshDraw { material: 1, ..placed(0, 0.0, 2.0, -3.0) }];
    let batch = Batch { meshes: &draws, view, ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[]) };
    gfx.render(&target, &batch, &[], &meshes);
    let rgba = gfx.read(&target).unwrap();
    let [r, g, b, _] = pixel(&rgba, 64, 32, 32);
    assert!(r > 200 && g < 60 && b < 60, "the plain cube, red in the engine's own light: {r} {g} {b}");
    assert_eq!(pixel(&rgba, 64, 32, 11), [0, 255, 0, 255], "the other, what its own function says");
}

#[test]
fn each_thing_drawn_with_a_material_is_moved_and_painted_by_its_own_four_numbers() {
    let Some(mut gfx) = gfx("each_thing_drawn_with_a_material_is_moved_and_painted_by_its_own_four_numbers")
    else {
        return;
    };
    // One material for both cubes: each is painted its own `thing.xyz` and lifted by
    // its own `thing.w`.
    let lift = "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return world + vec3<f32>(0.0, thing.w, 0.0);\n}";
    let paint = "fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {\n    return vec4<f32>(thing.xyz, 1.0);\n}";
    let graph = Graph {
        targets: vec![TargetSpec { name: "depth".to_owned(), format: Format::Depth, size: Size::Frame }],
        passes: vec![PassSpec {
            name: "world".to_owned(),
            work: Work::Meshes,
            into: FRAME.to_owned(),
            read: vec![],
            depth: Some("depth".to_owned()),
        }],
        materials: vec![material(lift, Some(paint))],
        effects: Vec::new(),
        raster: Default::default(),
    };
    gfx.use_graph(&graph).unwrap();
    let meshes = [gfx.mesh(&cube([255, 255, 255, 255]), &Paint::default()).unwrap()];
    let target = gfx.target(64, 64).unwrap();
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [1.0; 3],
        ..View3::default()
    };
    let green = MeshDraw { material: 1, own: [0.0, 1.0, 0.0, 0.0], ..placed(0, -1.0, 0.0, -3.0) };
    let lifted_blue = MeshDraw { material: 1, own: [0.0, 0.0, 1.0, 2.0], ..placed(0, 1.0, 0.0, -3.0) };
    let draws = [green, lifted_blue];
    let batch = Batch {
        meshes: &draws,
        view: view.clone(),
        ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[])
    };
    gfx.render(&target, &batch, &[], &meshes);
    let rgba = gfx.read(&target).unwrap();
    assert_eq!(pixel(&rgba, 64, 21, 32), [0, 255, 0, 255], "the left cube, its own green, where it is");
    assert_eq!(
        pixel(&rgba, 64, 43, 11),
        [0, 0, 255, 255],
        "the right one, its own blue, lifted by its own 2"
    );
    assert_eq!(pixel(&rgba, 64, 43, 32), bytes(BACKGROUND), "not where it was placed");
}

/// A square one across facing +z, as a speck is drawn.
fn square() -> MeshData {
    let mut mesh = MeshData::default();
    for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        mesh.positions.push([x, y, 0.0]);
        mesh.normals.push([0.0, 0.0, 1.0]);
        mesh.colors.push([255, 255, 255, 255]);
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    mesh
}

/// A graph that draws the meshes and nothing else.
fn meshes_alone() -> Graph {
    Graph {
        targets: vec![TargetSpec { name: "depth".to_owned(), format: Format::Depth, size: Size::Frame }],
        passes: vec![PassSpec {
            name: "world".to_owned(),
            work: Work::Meshes,
            into: FRAME.to_owned(),
            read: vec![],
            depth: Some("depth".to_owned()),
        }],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    }
}

/// A batch's last `specks` draws are a 3D game's specks: drawn after every other mesh,
/// unlit (a paint whose glow alpha is below 0), their light added to what is behind them
/// and that covered by their alpha, and tested against depth without writing it, so one
/// behind a cube is hidden, one in front with alpha 0 adds its light to the cube's, and
/// one in front with alpha 1 covers it, faded by its opacity.
#[test]
fn specks_add_their_light_or_cover_the_meshes_and_hide_behind_them() {
    let Some(mut gfx) = gfx("specks_add_their_light_or_cover_the_meshes_and_hide_behind_them") else {
        return;
    };
    gfx.use_graph(&meshes_alone()).unwrap();
    let unlit = Paint { glow_factor: [0.0, 0.0, 0.0, -1.0], ..Paint::default() };
    let meshes =
        [gfx.mesh(&cube([255, 0, 0, 255]), &Paint::default()).unwrap(), gfx.mesh(&square(), &unlit).unwrap()];
    let target = gfx.target(64, 64).unwrap();
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [1.0; 3],
        ..View3::default()
    };
    let blue = Color { r: 0, g: 0, b: 128, a: 0 };
    let green = Color { r: 0, g: 128, b: 0, a: 0 };
    let grey = Color { r: 128, g: 128, b: 128, a: 255 };
    let half = [-1.0, -1.0, 0.0, 0.5];
    // A speck's light is its colour times its glow (`emission.x`), 1 for one that sets none.
    let speck = |x, y, z| MeshDraw { emission: [1.0, 0.0, 0.0, 0.0], ..placed(1, x, y, z) };
    let draws = [
        placed(0, 0.0, 0.0, -4.0),
        // In front of the cube, over its left half, and behind it, over its right half.
        MeshDraw { color: blue, ..speck(-0.5, 0.0, -2.5) },
        MeshDraw { color: green, ..speck(0.5, 0.0, -6.0) },
        // In front of the cube, over its top, covering it and half faded.
        MeshDraw { color: grey, look: half, ..speck(0.0, 0.6, -2.5) },
    ];
    let batch =
        Batch { meshes: &draws, specks: 3, view, ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[]) };
    gfx.render(&target, &batch, &[], &meshes);
    let rgba = gfx.read(&target).unwrap();
    assert_eq!(pixel(&rgba, 64, 30, 32), [255, 0, 128, 255], "the cube's red and the speck's blue, added");
    assert_eq!(pixel(&rgba, 64, 36, 32), [255, 0, 0, 255], "the green speck behind the cube is hidden");
    let [r, g, b, _] = pixel(&rgba, 64, 34, 29);
    assert!(
        r.abs_diff(192) <= 1 && g.abs_diff(64) <= 1 && b.abs_diff(64) <= 1,
        "half grey over red: {r} {g} {b}"
    );
}

/// A speck with a `dither` below 0 (`Emitter.lit`) shows the light that reaches it: the
/// view's own, a lamp's by how far off it is and a spot's inside its cone alone.
#[test]
fn a_lit_speck_shows_the_light_that_reaches_it_and_half_lit_half_its_own() {
    let Some(mut gfx) = gfx("a_lit_speck_shows_the_light_that_reaches_it_and_half_lit_half_its_own") else {
        return;
    };
    gfx.use_graph(&meshes_alone()).unwrap();
    let unlit = Paint { glow_factor: [0.0, 0.0, 0.0, -1.0], ..Paint::default() };
    let meshes = [gfx.mesh(&square(), &unlit).unwrap()];
    let target = gfx.target(64, 64).unwrap();
    let mut view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [0.125; 3],
        count: 1,
        ..View3::default()
    };
    let white = Color { r: 255, g: 255, b: 255, a: 255 };
    let mut shown = |lit: f32, light: PointLight, sky: Option<f32>| {
        view.lights[0] = light;
        // A physical sky, as bright from every side: its light's first harmonic alone.
        view.atmosphere = sky.map(|bright| {
            let mut sky = frost_gfx::SkyData::default();
            sky.sh[0] = [bright / 0.282095; 3];
            sky.prepare_upload();
            std::sync::Arc::new(sky)
        });
        let draws = [MeshDraw {
            color: white,
            emission: [1.0, 0.0, 0.0, 0.0],
            dither: 0.0 - lit,
            ..placed(0, 0.0, 0.0, -2.0)
        }];
        let view = view.clone();
        let batch = Batch {
            meshes: &draws,
            specks: 1,
            view,
            ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[])
        };
        gfx.render(&target, &batch, &[], &meshes);
        pixel(&gfx.read(&target).unwrap(), 64, 32, 32)[0]
    };
    // As sRGB writes a light of so much.
    let written = |light: f32| ((1.055 * light.powf(1.0 / 2.4) - 0.055) * 255.0).round() as u8;
    let lamp = PointLight { at: [0.0, 0.0, -1.0], range: 2.0, color: [1.0; 3], ..PointLight::default() };
    let spot = |aim| PointLight { cone: Some((aim, 0.9, 0.8)), ..lamp };
    for (lit, light, wanted) in [
        (0.0, lamp, 1.0),
        (1.0, lamp, 0.125 + 0.25),
        (0.5, lamp, 0.5 + 0.5 * 0.375),
        (1.0, PointLight { range: 0.5, ..lamp }, 0.125),
        (1.0, spot([0.0, 0.0, -1.0]), 0.375),
        (1.0, spot([1.0, 0.0, 0.0]), 0.125),
    ] {
        let got = shown(lit, light, None);
        assert!(got.abs_diff(written(wanted)) <= 1, "{lit} of {light:?}: {got}, not {}", written(wanted));
    }
    let got = shown(1.0, PointLight { range: 0.5, ..lamp }, Some(0.25));
    assert!(got.abs_diff(written(0.125 + 0.25)) <= 1, "and a physical sky's: {got}");
}

#[test]
fn a_material_whose_function_does_not_compile_is_refused_at_its_own_line() {
    let Some(mut gfx) = gfx("a_material_whose_function_does_not_compile_is_refused_at_its_own_line") else {
        return;
    };
    let broken = "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return world +;\n}";
    let graph = Graph {
        targets: Vec::new(),
        passes: vec![PassSpec {
            name: "world".to_owned(),
            work: Work::Meshes,
            into: FRAME.to_owned(),
            read: vec![],
            depth: None,
        }],
        materials: vec![material(broken, None)],
        effects: Vec::new(),
        raster: Default::default(),
    };
    let error = gfx.use_graph(&graph).unwrap_err().to_string();
    assert!(error.contains("material `shift`: shaders/shift.wgsl line 2: "), "{error}");
}

fn game_effect(name: &str, reads: usize, wgsl: &str) -> EffectSpec {
    let stage = Stage { file: format!("effects/{name}.wgsl"), wgsl: wgsl.to_owned() };
    EffectSpec { name: name.to_owned(), reads, stage, pictures: Vec::new() }
}

/// The graph that runs `effect` over a picture of a few quads, into a target copied to the
/// frame (`taa` writes no frame).
fn through(effect_name: &str, reads: usize, effects: Vec<EffectSpec>) -> Graph {
    let read: &[&str] = if reads == 2 { &["scene", "scene"] } else { &["scene"] };
    let mut run = pass("run", effect(effect_name), "out", read);
    if let Work::Effect { threshold, strength, .. } = &mut run.work {
        (*threshold, *strength) = (0.3, 0.7);
    }
    Graph {
        targets: vec![scene("scene", Size::Frame), scene("out", Size::Frame)],
        passes: vec![
            pass("world", layers(i32::MIN, i32::MAX), "scene", &[]),
            run,
            pass("show", effect("copy"), FRAME, &["out"]),
        ],
        materials: Vec::new(),
        effects,
        raster: Default::default(),
    }
}

#[test]
fn each_of_the_engine_s_effects_written_as_a_game_s_own_draws_the_same_pixels() {
    let Some(mut gfx) = gfx("each_of_the_engine_s_effects_written_as_a_game_s_own_draws_the_same_pixels")
    else {
        return;
    };
    let target = gfx.target(40, 20).unwrap();
    for (name, wgsl) in BUILT_IN {
        let reads = EFFECTS.iter().find(|(known, _)| *known == name).unwrap().1;
        gfx.use_graph(&through(name, reads, Vec::new())).unwrap();
        let engine = draw(&mut gfx, &target);
        gfx.use_graph(&through("mine", reads, vec![game_effect("mine", reads, wgsl)])).unwrap();
        assert_eq!(pixels(&draw(&mut gfx, &target)), pixels(&engine), "`{name}` copied into a game");
    }
}

#[test]
fn a_game_s_effect_that_does_not_compile_is_refused_at_its_own_line_with_or_without_a_device() {
    let broken = "fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {\n    return one(under_one(at)) *;\n}";
    let effects = vec![game_effect("scan", 1, broken)];
    let said = frost_gfx::graph::check_effect(&effects, "scan").unwrap_err();
    assert!(said.starts_with("effect `scan`: effects/scan.wgsl line 2: "), "{said}");
    let fine = vec![game_effect("scan", 1, BUILT_IN[0].1)];
    assert_eq!(frost_gfx::graph::check_effect(&fine, "scan"), Ok(()));
    let Some(mut gfx) = gfx("a_game_s_effect_that_does_not_compile_is_refused_at_its_own_line") else {
        return;
    };
    let error = gfx.use_graph(&through("scan", 1, effects)).unwrap_err().to_string();
    assert!(error.contains("effect `scan`: effects/scan.wgsl line 2: "), "{error}");
}

#[test]
fn a_game_s_effects_are_eight_at_most_named_apart_from_the_engine_s_and_read_one_or_two() {
    let wgsl = BUILT_IN[0].1;
    let refused =
        |effects: Vec<EffectSpec>, run: &str| through(run, 1, effects).compile().unwrap_err().to_string();
    let many: Vec<EffectSpec> = (0..9).map(|at| game_effect(&format!("e{at}"), 1, wgsl)).collect();
    assert_eq!(refused(many, "e0"), "effect `e8` is one of 9 effects, and a game has at most 8 of its own");
    assert_eq!(
        refused(vec![game_effect("blur", 1, wgsl)], "blur"),
        "effect `blur` has the name of one of the engine's effects: name it another way"
    );
    // Nor the one the runner keeps `taa`'s picture with, which no graph names.
    assert_eq!(
        refused(vec![game_effect("taa_keep", 1, wgsl)], "taa_keep"),
        "effect `taa_keep` has the name of one of the engine's effects: name it another way"
    );
    assert_eq!(
        refused(vec![game_effect("wide", 3, wgsl)], "wide"),
        "effect `wide` reads 3 targets: an effect reads 1 or 2"
    );
    let unknown = refused(vec![game_effect("scan", 1, wgsl)], "scam");
    assert!(
        unknown.ends_with(
            "which is not an effect: copy, bright, blur, add, panini, aces, ao, ao_blur, resample, glass_down, glass_up, taa, scan"
        ),
        "{unknown}"
    );
    let two = refused(vec![game_effect("mix", 2, wgsl)], "mix");
    assert_eq!(two, "pass `run` reads 1 targets, and `mix` reads 2");
    assert!(through("scan", 1, vec![game_effect("scan", 1, wgsl)]).compile().is_ok());
}

#[cfg(feature = "3d")]
#[path = "many_lights.rs"]
mod many_lights;
#[path = "skinned.rs"]
mod skinned;
#[path = "tonemap.rs"]
mod tonemap;

#[cfg(feature = "3d")]
#[path = "lens.rs"]
mod lens;

#[path = "occlusion.rs"]
mod occlusion;

#[path = "behind.rs"]
mod behind;

#[path = "moved.rs"]
mod moved;

#[cfg(feature = "3d")]
#[path = "steady.rs"]
mod steady;
