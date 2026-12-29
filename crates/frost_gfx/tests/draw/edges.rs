//! Raster behaviour on a real adapter. No screenshots are accepted by these tests.
use super::*;
use frost_gfx::graph::{Graph, MaterialSpec};
use frost_gfx::{MeshData, MeshDraw, Paint, Raster, View3};

fn draw(gfx: &mut Gfx, raster: Raster, double: bool, back: bool, mirror: bool, mask: bool) -> Vec<u8> {
    let mut graph = Graph::implicit_3d();
    graph.raster = raster;
    gfx.use_graph(&graph).unwrap();
    let data = MeshData {
        positions: vec![[-0.83, -0.77, 0.5], [0.76, -0.67, 0.5], [-0.33, 0.84, 0.5]],
        normals: vec![[0., 0., 1.]; 3],
        colors: vec![[255; 4]; 3],
        indices: if back { vec![0, 2, 1] } else { vec![0, 1, 2] },
        ..MeshData::default()
    };
    let paint = Paint {
        double_sided: double,
        glow_factor: [1., 1., 1., if mask { 0.5 } else { 0. }],
        ..Paint::default()
    };
    let meshes = [gfx.mesh(&data, &paint).unwrap()];
    let draws = [MeshDraw {
        mesh: 0,
        rows: [[if mirror { -1. } else { 1. }, 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.; 4],
        look: MeshDraw::MODEL_S,
        emission: [0.; 4],
        tile: None,
        skin: 0,
        dither: 0.0,
        outline: frost_gfx::MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
        impostors: false,
    }];
    let view =
        View3 { clip: [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.], ..View3::default() };
    let batch = Batch { meshes: &draws, view, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    let target = gfx.target(64, 64).unwrap();
    let built = gfx.pipelines_built();
    gfx.render(&target, &batch, &[], &meshes);
    assert_eq!(gfx.pipelines_built(), built, "no pipeline compiled while drawing");
    gfx.read(&target).unwrap()
}

#[test]
fn single_sided_back_faces_are_culled_and_mirrors_keep_the_front() {
    let Some(mut gfx) = gfx("single_sided_back_faces_are_culled_and_mirrors_keep_the_front") else { return };
    let mode = Raster { cull: true, ..Raster::default() };
    let visible = |image: &[u8]| image.as_chunks::<4>().0.iter().filter(|p| p[0] > 0).count();
    assert!(visible(&draw(&mut gfx, mode, false, false, false, false)) > 0);
    assert_eq!(visible(&draw(&mut gfx, mode, false, true, false, false)), 0);
    assert!(visible(&draw(&mut gfx, mode, true, true, false, false)) > 0);
    assert!(visible(&draw(&mut gfx, mode, false, false, true, false)) > 0);
    assert_eq!(visible(&draw(&mut gfx, mode, false, true, true, false)), 0);
    assert!(visible(&draw(&mut gfx, Raster::default(), false, true, false, false)) > 0);
}

#[test]
fn four_samples_add_partial_edge_pixels_for_solid_and_masked_meshes() {
    let Some(mut gfx) = gfx("four_samples_add_partial_edge_pixels_for_solid_and_masked_meshes") else {
        return;
    };
    for mask in [false, true] {
        let single = draw(&mut gfx, Raster::default(), true, false, false, mask);
        let multi = draw(&mut gfx, Raster { samples: 4, ..Raster::default() }, true, false, false, mask);
        let partial =
            |image: &[u8]| image.as_chunks::<4>().0.iter().filter(|p| p[0] > 0 && p[0] < 255).count();
        assert_eq!(partial(&single), 0);
        assert!(partial(&multi) > 0, "edges resolve coverage between the white triangle and black clear");
    }
}

#[test]
fn each_texture_slot_uses_its_sampler_and_legacy_sampling_stays_repeat() {
    use frost_gfx::{Sampler, Wrap};
    let Some(mut gfx) = gfx("each_texture_slot_uses_its_sampler_and_legacy_sampling_stays_repeat") else {
        return;
    };
    for (enabled, wrap, expected) in [
        (false, Wrap::Clamp, [255, 0, 0, 255]),
        (true, Wrap::Repeat, [255, 0, 0, 255]),
        (true, Wrap::Mirror, [0, 255, 0, 255]),
        (true, Wrap::Clamp, [0, 255, 0, 255]),
    ] {
        let mut graph = Graph::implicit_3d();
        graph.raster.samplers = enabled;
        gfx.use_graph(&graph).unwrap();
        let image = gfx.image(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255], Filter::Nearest).unwrap();
        let mut samplers = [Sampler::default(); 5];
        samplers[3] = Sampler { wrap: [wrap; 2], mag: Filter::Nearest, min: Filter::Nearest, mip: None };
        let paint = Paint { glow: Some(&image), glow_factor: [1., 1., 1., 0.], samplers, ..Paint::default() };
        let data = MeshData {
            positions: vec![[-1., -1., 0.5], [1., -1., 0.5], [0., 1., 0.5]],
            normals: vec![[0., 0., 1.]; 3],
            colors: vec![[255; 4]; 3],
            uvs: vec![[1.25, 0.5]; 3],
            indices: vec![0, 1, 2],
            ..MeshData::default()
        };
        let meshes = [gfx.mesh(&data, &paint).unwrap()];
        let draws = [MeshDraw {
            mesh: 0,
            rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]],
            color: Color::rgb(0xffffff),
            material: 0,
            own: [0.; 4],
            look: MeshDraw::MODEL_S,
            emission: [0.; 4],
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: frost_gfx::MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
            impostors: false,
        }];
        let view = View3 {
            clip: [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.],
            ..View3::default()
        };
        let batch =
            Batch { meshes: &draws, view, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
        let target = gfx.target(64, 64).unwrap();
        gfx.render(&target, &batch, &[], &meshes);
        assert_eq!(pixel(&gfx.read(&target).unwrap(), 64, 32, 32), expected, "{enabled} {wrap:?}");
    }
}

#[test]
fn a_shader_text_is_parsed_once_however_many_pipelines_are_built_of_it() {
    let Some(mut gfx) = gfx("a_shader_text_is_parsed_once_however_many_pipelines_are_built_of_it") else {
        return;
    };
    // Culled faces: each mesh pipeline is built three ways (both faces, the front, the
    // mirrored front), and the three are one text with another setting.
    let mut graph = Graph::implicit_3d();
    graph.raster = Raster { cull: true, ..Raster::default() };
    gfx.use_graph(&graph).unwrap();
    let (built, parsed) = (gfx.pipelines_built(), gfx.modules_parsed());
    assert!(parsed > 0 && parsed + 2 <= built, "{parsed} texts parsed for {built} pipelines");
    // Without culling it is fewer pipelines of the same texts: none is parsed again.
    gfx.use_graph(&Graph::implicit_3d()).unwrap();
    assert!(gfx.pipelines_built() > built);
    assert_eq!(gfx.modules_parsed(), parsed);
}

#[test]
fn pipelines_are_built_beside_the_caller_and_a_frame_is_drawn_with_every_one() {
    let Some(mut gfx) = gfx("pipelines_are_built_beside_the_caller_and_a_frame_is_drawn_with_every_one")
    else {
        return;
    };
    let mut graph = Graph::implicit_3d();
    graph.raster = Raster { cull: true, ..Raster::default() };
    gfx.use_graph(&graph).unwrap();
    // Asked for, each with its number, and none waited for.
    let (ready, of) = gfx.pipelines_ready();
    assert!(of > 0 && ready <= of, "{ready} of {of}");
    let target = gfx.target(8, 8).unwrap();
    gfx.render(&target, &Batch::new(Color::rgb(0), Camera::pixels(8.0, 8.0), &[]), &[], &[]);
    assert_eq!(gfx.pipelines_ready(), (of, of), "a frame waits for all of them");
}

/// At a pixel `msaa` smooths, a triangle's colours are asked for at the pixel's middle, which may
/// lie outside it, where what its corners say goes on past them: a material is told of no colour
/// a colour cannot be. Its paint is white wherever it was told of one, and black elsewhere.
#[test]
fn no_material_is_told_of_a_colour_past_its_corners_at_a_smoothed_edge() {
    let Some(mut gfx) = gfx("no_material_is_told_of_a_colour_past_its_corners_at_a_smoothed_edge") else {
        return;
    };
    let tells = "fn past(c: vec4<f32>) -> f32 {\n    return f32(any(c > vec4<f32>(1.00001)) || any(c < vec4<f32>(-0.00001)));\n}\nfn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {\n    return vec4<f32>(past(color), past(corner_color), 0.0, 1.0);\n}";
    let mut graph = Graph::implicit_3d();
    graph.raster.samples = 4;
    graph.materials = vec![MaterialSpec { vertex: None, ..super::graphs::material("", Some(tells)) }];
    gfx.use_graph(&graph).unwrap();
    // One corner white, two black: a few pixels across, so its colour runs steeply.
    let data = MeshData {
        positions: vec![[-0.83, -0.77, 0.5], [0.76, -0.67, 0.5], [-0.33, 0.84, 0.5]],
        normals: vec![[0., 0., 1.]; 3],
        colors: vec![[255; 4], [0, 0, 0, 255], [0, 0, 0, 255]],
        indices: vec![0, 1, 2],
        ..MeshData::default()
    };
    let meshes = [gfx.mesh(&data, &Paint::default()).unwrap()];
    let target = gfx.target(16, 16).unwrap();
    let view = View3 { ambient: [1.; 3], ..View3::default() };
    let draws = [MeshDraw { material: 1, ..super::graphs::placed(0, 0., 0., 0.) }];
    let batch = Batch { meshes: &draws, view, ..Batch::new(Color::rgb(0), Camera::pixels(16., 16.), &[]) };
    gfx.render(&target, &batch, &[], &meshes);
    let rgba = gfx.read(&target).unwrap();
    let past: Vec<_> = pixels(&rgba).iter().filter(|at| at[0] > 0 || at[1] > 0).collect();
    assert!(past.is_empty(), "{} pixels told of a colour past its corners: {past:?}", past.len());
}
