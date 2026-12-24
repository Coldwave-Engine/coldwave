//! See-through meshes: a material's own alpha, how a thing is blended, and depth.

use frost_gfx::graph::{Format, Graph, MaterialSpec, PassSpec, Size, Stage, TargetSpec, Work, FRAME};
use frost_gfx::{MeshData, MeshDraw, Paint, View3};

use super::graphs::{cube, placed};
use super::*;

/// One meshes pass into `into`, tested against depth.
fn world(into: &str, materials: Vec<MaterialSpec>, targets: Vec<TargetSpec>) -> Graph {
    let mut targets = targets;
    targets.push(TargetSpec { name: "depth".to_owned(), format: Format::Depth, size: Size::Frame });
    Graph {
        targets,
        passes: vec![PassSpec {
            name: "world".to_owned(),
            work: Work::Meshes,
            into: into.to_owned(),
            read: vec![],
            depth: Some("depth".to_owned()),
        }],
        materials,
        effects: Vec::new(),
        raster: Default::default(),
    }
}

/// A square a unit wide that faces +z, in one colour.
fn sheet(color: [u8; 4]) -> MeshData {
    let mut mesh = MeshData::default();
    for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        mesh.positions.push([x, y, 0.0]);
        mesh.normals.push([0.0, 0.0, 1.0]);
        mesh.colors.push(color);
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    mesh
}

/// Looking down -z from the origin, lit by white light that is everywhere.
fn seen() -> View3 {
    View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [1.0; 3],
        ..View3::default()
    }
}

fn near(got: [u8; 4], want: [f32; 3], by: f32, what: &str) {
    for c in 0..3 {
        assert!((f32::from(got[c]) - want[c]).abs() <= by, "{what}: {got:?}, wanted about {want:?}");
    }
}

/// What a material's `fragment` returns as alpha is how much of a blended thing covers
/// what is behind it, pixel by pixel: 0 leaves the background, a half mixes.
#[test]
fn a_material_s_fragment_alpha_is_a_blended_thing_s_cover() {
    let Some(mut gfx) = gfx("a_material_s_fragment_alpha_is_a_blended_thing_s_cover") else {
        return;
    };
    let paint = "fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {\n    return vec4<f32>(color.rgb, thing.x);\n}";
    let glass = MaterialSpec {
        name: "glass".to_owned(),
        vertex: None,
        fragment: Some(Stage { file: "shaders/glass.wgsl".to_owned(), wgsl: paint.to_owned() }),
        ..MaterialSpec::default()
    };
    gfx.use_graph(&world(FRAME, vec![glass], Vec::new())).unwrap();
    let blended = Paint { blend: true, ..Paint::default() };
    let meshes = [
        gfx.mesh(&sheet([255, 255, 255, 255]), &blended).unwrap(),
        gfx.mesh(&sheet([255, 255, 255, 255]), &Paint::default()).unwrap(),
    ];
    let target = gfx.target(64, 64).unwrap();
    let with = |alpha: f32, mesh: u32, x: f32| MeshDraw {
        material: 1,
        own: [alpha, 0.0, 0.0, 0.0],
        ..placed(mesh, x, 0.0, -3.0)
    };
    // Clear, half, and a part that is not blended (its alpha says nothing: it is whole).
    let draws = [with(0.0, 0, -2.0), with(0.5, 0, 0.0), with(0.0, 1, 2.0)];
    let batch =
        Batch { meshes: &draws, view: seen(), ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[]) };
    gfx.render(&target, &batch, &[], &meshes);
    let rgba = gfx.read(&target).unwrap();
    let back = bytes(BACKGROUND);
    assert_eq!(pixel(&rgba, 64, 8, 32), back, "alpha 0: what is behind, untouched");
    let half = [0, 1, 2].map(|c| (255.0 + f32::from(back[c])) / 2.0);
    near(pixel(&rgba, 64, 32, 32), half, 2.0, "alpha a half: half of it over what is behind");
    assert_eq!(pixel(&rgba, 64, 56, 32), [255, 255, 255, 255], "a part that is not blended is whole");
}

/// A thing's look says how it is blended: over what is behind it by its alpha, its light
/// added to it, or over it with a colour that is already times its alpha.
#[test]
fn a_thing_is_blended_added_or_premultiplied_as_its_look_says() {
    let Some(mut gfx) = gfx("a_thing_is_blended_added_or_premultiplied_as_its_look_says") else {
        return;
    };
    gfx.use_graph(&world(FRAME, Vec::new(), Vec::new())).unwrap();
    // Grey at half alpha; its paint says nothing of blending, each thing's own look does.
    let meshes = [gfx.mesh(&sheet([100, 100, 100, 128]), &Paint::default()).unwrap()];
    let target = gfx.target(64, 64).unwrap();
    let with = |how: f32, x: f32| {
        let mut draw = placed(0, x, 0.0, -3.0);
        draw.look[2] = how;
        draw
    };
    let draws = [with(MeshDraw::BLEND, -2.0), with(MeshDraw::ADD, 0.0), with(MeshDraw::PREMULTIPLIED, 2.0)];
    let batch =
        Batch { meshes: &draws, view: seen(), ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[]) };
    gfx.render(&target, &batch, &[], &meshes);
    let rgba = gfx.read(&target).unwrap();
    let back = bytes(BACKGROUND).map(f32::from);
    let alpha = 128.0 / 255.0;
    let over = [0, 1, 2].map(|c| 100.0 * alpha + back[c] * (1.0 - alpha));
    near(pixel(&rgba, 64, 10, 32), over, 2.0, "blended: its colour times its alpha over the rest");
    let added = [0, 1, 2].map(|c| 100.0 * alpha + back[c]);
    near(pixel(&rgba, 64, 32, 32), added, 2.0, "added: what is behind stays whole");
    let premultiplied = [0, 1, 2].map(|c| 100.0 + back[c] * (1.0 - alpha));
    near(pixel(&rgba, 64, 56, 32), premultiplied, 2.0, "premultiplied: its colour as it is");
}

/// Added light is added in linear light in a graph that keeps it (a 16-bit float target
/// shown through `aces`): two beams of 1.5 are 3, well above white, before the tone curve.
#[test]
fn added_light_adds_up_above_white_in_a_float_target() {
    let Some(mut gfx) = gfx("added_light_adds_up_above_white_in_a_float_target") else {
        return;
    };
    let radiance = TargetSpec { name: "radiance".to_owned(), format: Format::Rgba16Float, size: Size::Frame };
    let mut graph = world("radiance", Vec::new(), vec![radiance]);
    graph.passes.push(PassSpec {
        name: "present".to_owned(),
        work: Work::Effect { name: "aces".to_owned(), threshold: 0.0, strength: 1.0 },
        into: FRAME.to_owned(),
        read: vec!["radiance".to_owned()],
        depth: None,
    });
    gfx.use_graph(&graph).unwrap();
    let meshes = [gfx.mesh(&sheet([0, 0, 0, 255]), &Paint::default()).unwrap()];
    let target = gfx.target(64, 64).unwrap();
    let beam = |x: f32, z: f32| {
        let mut draw = placed(0, x, 0.0, z);
        draw.look[2] = MeshDraw::ADD;
        draw.emission = [1.5, 1.5, 1.5, 0.0];
        draw
    };
    // The farther first; the nearer covers its right half.
    let draws = [beam(-0.25, -3.0), beam(0.25, -2.99)];
    let view = View3 { ambient: [0.0; 3], ..seen() };
    let batch = Batch { meshes: &draws, view, ..Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[]) };
    gfx.render(&target, &batch, &[], &meshes);
    let rgba = gfx.read(&target).unwrap();
    // The fitted tone curve and sRGB, worked out apart from the shader.
    let aces = |x: f64| {
        let y = ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0);
        let encoded = if y <= 0.0031308 { 12.92 * y } else { 1.055 * y.powf(1.0 / 2.4) - 0.055 };
        (encoded * 255.0) as f32
    };
    near(pixel(&rgba, 64, 26, 32), [aces(1.5); 3], 1.5, "one beam alone");
    near(pixel(&rgba, 64, 32, 32), [aces(3.0); 3], 1.5, "two beams: their light added, 3");
    assert_eq!(pixel(&rgba, 64, 4, 32), [0, 0, 0, 255], "beside them: black");
}

/// Two see-through sheets that cross (two beams of light through each other): each is
/// seen through the other on both sides of where they meet. A see-through thing tests
/// depth and does not write it, so the one drawn first cuts no notch into the other;
/// one that is asked to write depth does, as every see-through thing did before.
#[test]
fn see_through_things_that_cross_cut_no_notch_into_each_other() {
    let Some(mut gfx) = gfx("see_through_things_that_cross_cut_no_notch_into_each_other") else {
        return;
    };
    gfx.use_graph(&world(FRAME, Vec::new(), Vec::new())).unwrap();
    let meshes = [
        gfx.mesh(&sheet([255, 0, 0, 128]), &Paint::default()).unwrap(),
        gfx.mesh(&sheet([0, 255, 0, 128]), &Paint::default()).unwrap(),
        gfx.mesh(&sheet([0, 0, 255, 255]), &Paint::default()).unwrap(),
    ];
    let target = gfx.target(64, 64).unwrap();
    // Red faces the eye at z = -3. Green is turned 30 degrees about y through red's
    // middle: its left half is nearer than red, its right half farther.
    let (c, s) = (0.866_025_4f32, 0.5f32);
    let crossing = |how: f32| {
        let mut red = placed(0, 0.0, 0.0, -3.0);
        let mut green =
            MeshDraw { rows: [[c, 0.0, s, 0.0], [0.0, 1.0, 0.0, 0.0], [-s, 0.0, c, -3.0]], ..red };
        green.mesh = 1;
        red.look[2] = how;
        green.look[2] = how;
        // A whole blue sheet nearer than both hides their lower part.
        let blue = MeshDraw {
            rows: [[1.0, 0.0, 0.0, 0.0], [0.0, 0.3, 0.0, -0.35], [0.0, 0.0, 1.0, -2.0]],
            ..placed(2, 0.0, 0.0, 0.0)
        };
        [blue, red, green]
    };
    let drawn = |gfx: &mut Gfx, how: f32| {
        let draws = crossing(how);
        let batch = Batch {
            meshes: &draws,
            view: seen(),
            ..Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[])
        };
        gfx.render(&target, &batch, &[], &meshes);
        gfx.read(&target).unwrap()
    };
    let half = 128.0 / 255.0;
    let (red, green) = (255.0 * half, 255.0 * half);
    let rgba = drawn(&mut gfx, MeshDraw::BLEND);
    // Left of the crossing green is in front: green over red over black.
    near(pixel(&rgba, 64, 29, 28), [red * (1.0 - half), green, 0.0], 3.0, "green in front of red");
    // Right of it green is behind red, and still there: drawn after red, it is over it.
    near(pixel(&rgba, 64, 34, 28), [red * (1.0 - half), green, 0.0], 3.0, "green behind red: no notch");
    assert_eq!(pixel(&rgba, 64, 32, 37), [0, 0, 255, 255], "what is whole and nearer still hides both");
    // Asked to write depth, red hides the part of green behind it: the notch.
    let rgba = drawn(&mut gfx, MeshDraw::BLEND + MeshDraw::WRITES_DEPTH);
    near(pixel(&rgba, 64, 29, 28), [red * (1.0 - half), green, 0.0], 3.0, "green in front of red");
    near(pixel(&rgba, 64, 34, 28), [red, 0.0, 0.0], 3.0, "writing depth: green behind red is cut away");
}

/// A closed thing that is see-through writes no depth, so it is drawn far side first and
/// then near side: with an alpha of 1 it is the picture of the same thing drawn whole,
/// whatever order its triangles come in, also mirrored (its faces turn the other way).
#[test]
fn a_closed_see_through_thing_is_drawn_far_side_first() {
    let Some(mut gfx) = gfx("a_closed_see_through_thing_is_drawn_far_side_first") else {
        return;
    };
    gfx.use_graph(&world(FRAME, Vec::new(), Vec::new())).unwrap();
    // The same box with its triangles in the other order: one of the two has a near
    // face before a far one.
    let mut forwards = cube([200, 120, 60, 255]);
    // Every face wound the same way seen from outside (the helper's three low faces are not).
    for face in forwards.indices.chunks_mut(6).step_by(2) {
        face.swap(1, 2);
        face.swap(4, 5);
    }
    let mut backwards = forwards.clone();
    backwards.indices = forwards.indices.chunks(3).rev().flatten().copied().collect();
    let meshes =
        [gfx.mesh(&forwards, &Paint::default()).unwrap(), gfx.mesh(&backwards, &Paint::default()).unwrap()];
    let target = gfx.target(64, 64).unwrap();
    let view = View3 { ambient: [0.2; 3], sun: [-0.5, -0.7, -0.5], sun_color: [0.8; 3], ..seen() };
    // Turned so that three of its sides are seen; `flip` mirrors it left to right.
    let (c, s) = (0.8f32, 0.6f32);
    let turned = |mesh: u32, how: f32, flip: f32| MeshDraw {
        rows: [[c * flip, 0.0, s * flip, 0.0], [0.36, 0.8, -0.48, 0.0], [-0.48, 0.6, 0.64, -3.0]],
        look: [-1.0, -1.0, how, 1.0],
        ..placed(mesh, 0.0, 0.0, 0.0)
    };
    let mut picture = |draw: MeshDraw| {
        let batch = Batch {
            meshes: &[draw],
            view: view.clone(),
            ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[])
        };
        gfx.render(&target, &batch, &[], &meshes);
        gfx.read(&target).unwrap()
    };
    for flip in [1.0, -1.0] {
        let whole = picture(turned(0, -1.0, flip));
        assert_ne!(pixel(&whole, 64, 32, 32), [0, 0, 0, 255], "the box is in the frame");
        for mesh in [0, 1] {
            let through = picture(turned(mesh, MeshDraw::BLEND, flip));
            let apart = pixels(&whole)
                .iter()
                .zip(pixels(&through))
                .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 1))
                .count();
            assert_eq!(apart, 0, "mesh {mesh}, flipped {flip}: {apart} pixels are its far side");
        }
    }
}

/// The see-through pipelines are made in the first frame drawn after a see-through mesh
/// is loaded, though nothing draws it yet: the frame that first shows it builds none. A
/// game with no such mesh builds none at all.
#[test]
fn a_see_through_mesh_loaded_has_its_pipelines_made_before_it_is_drawn() {
    let Some(mut gfx) = gfx("a_see_through_mesh_loaded_has_its_pipelines_made_before_it_is_drawn") else {
        return;
    };
    gfx.use_graph(&world(FRAME, Vec::new(), Vec::new())).unwrap();
    let target = gfx.target(32, 32).unwrap();
    let frame = |gfx: &mut Gfx, meshes: &[frost_gfx::Mesh], draws: &[MeshDraw]| {
        let batch =
            Batch { meshes: draws, view: seen(), ..Batch::new(BACKGROUND, Camera::pixels(32.0, 32.0), &[]) };
        gfx.render(&target, &batch, &[], meshes);
        gfx.pipelines_built()
    };
    let whole = [gfx.mesh(&sheet([255; 4]), &Paint::default()).unwrap()];
    let opened = gfx.pipelines_built();
    assert_eq!(
        frame(&mut gfx, &whole, &[placed(0, 0.0, 0.0, -3.0)]),
        opened,
        "nothing see-through, none made"
    );
    let glass = Paint { blend: true, ..Paint::default() };
    let both =
        [gfx.mesh(&sheet([255; 4]), &Paint::default()).unwrap(), gfx.mesh(&sheet([255; 4]), &glass).unwrap()];
    let loaded = frame(&mut gfx, &both, &[placed(0, 0.0, 0.0, -3.0)]);
    assert!(loaded > opened, "made once a see-through mesh is loaded, before any is drawn");
    // As a scene's thing is drawn: see-through by its model's paint, writing no depth.
    let pane = MeshDraw { look: [-1.0, -1.0, MeshDraw::BLEND, 1.0], ..placed(1, 0.0, 0.0, -2.0) };
    let shown = frame(&mut gfx, &both, &[placed(0, 0.0, 0.0, -3.0), pane]);
    assert_eq!(shown, loaded, "the frame that first shows it builds none");
}
