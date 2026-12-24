//! A thing that begins to fade is drawn by another pipeline, with everything in its run: one
//! that blends, and whose shader can throw a pixel away. Nothing jumps when it changes.
use super::*;
use frost_gfx::{graph::Graph, MeshData, MeshDraw, Paint, View3, Warm};

/// A dome of `rings` rings of `around` corners about the way it faces, so that every pixel of
/// it is lit its own way.
fn dome(rings: u32, around: u32) -> MeshData {
    let mut data = MeshData::default();
    for ring in 0..=rings {
        for at in 0..around {
            let (up, turn) = (
                ring as f32 / rings as f32 * std::f32::consts::FRAC_PI_2,
                at as f32 / around as f32 * std::f32::consts::TAU,
            );
            let normal = [up.sin() * turn.cos(), up.sin() * turn.sin(), up.cos()];
            data.positions.push([normal[0], normal[1], normal[2]]);
            data.normals.push(normal);
            data.colors.push([255, 200, (at * 37 % 256) as u8, 255]);
            if ring < rings {
                let (here, next) = (ring * around + at, ring * around + (at + 1) % around);
                data.indices.extend([here, here + around, next + around, here, next + around, next]);
            }
        }
    }
    data
}

#[test]
fn a_thing_that_starts_to_fade_changes_its_pipeline_without_a_jump() {
    let Some(mut gfx) = gfx("a_thing_that_starts_to_fade_changes_its_pipeline_without_a_jump") else {
        return;
    };
    for samples in [1, 4] {
        let mut graph = Graph::implicit_3d();
        graph.raster.samples = samples;
        if gfx.use_graph(&graph).is_err() {
            continue;
        }
        gfx.warm(Warm { doors: true, ..Warm::default() });
        let meshes = [gfx.mesh(&dome(12, 24), &Paint::default()).unwrap()];
        let target = gfx.target(192, 96).unwrap();
        let built = gfx.pipelines_built();
        // Three domes side by side, one run, each before a part of the next; the middle one at
        // `door` and `opacity`. Depth is 1 at the eye, as the engine has it.
        let mut drawn = |door: f32, opacity: f32| {
            let one = |x: f32, deep: f32| MeshDraw {
                mesh: 0,
                rows: [[0.36, 0., 0., x], [0., 0.72, 0., 0.], [0., 0., 0.1, deep]],
                color: Color::rgb(0xffffff),
                material: 0,
                own: [0.; 4],
                look: MeshDraw::MODEL_S,
                emission: [0.; 4],
                tile: None,
                skin: 0,
                dither: 0.0,
                outline: MeshDraw::NO_OUTLINE,
                uv: [0.0; 2],
                solid: false,
                impostors: false,
            };
            let middle = MeshDraw { dither: door, look: [-1., -1., 0., opacity], ..one(0.0, 0.5) };
            let draws = [one(-0.55, 0.3), middle, one(0.55, 0.7)];
            let clip = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
            let (sun, sun_color) = ([-0.5, -0.4, -0.77], [0.8; 3]);
            let view = View3 { clip, ambient: [0.2; 3], sun, sun_color, ..View3::default() };
            let batch =
                Batch { meshes: &draws, view, ..Batch::new(BACKGROUND, Camera::pixels(192., 96.), &[]) };
            gfx.render(&target, &batch, &[], &meshes);
            gfx.read(&target).unwrap()
        };
        let whole = drawn(0.0, 1.0);
        let lit: std::collections::BTreeSet<[u8; 4]> = pixels(&whole).iter().copied().collect();
        assert!(lit.len() > 20, "{} colours", lit.len());
        // The first of a door's steps still keeps every pixel: the same picture, to the byte.
        assert!(drawn(0.99, 1.0) == whole, "{samples} samples: another picture by the other pipeline");
        // A hundredth of its opacity gone: it alone differs, by no more than that.
        let faded = drawn(0.0, 0.99);
        let mut differing = 0;
        for (at, (was, now)) in pixels(&whole).iter().zip(pixels(&faded)).enumerate() {
            let most = was.iter().zip(now).map(|(was, now)| was.abs_diff(*now)).max().unwrap();
            assert!(most <= 3, "{samples} samples: {was:?} to {now:?}");
            let x = at % 192;
            assert!(most == 0 || (60..132).contains(&x), "{samples} samples: {x} is not the middle one's");
            differing += usize::from(most > 0);
        }
        assert!(differing > 100, "{differing} pixels of the middle one faded");
        assert_eq!(gfx.pipelines_built(), built, "no pipeline is made while it plays");
    }
}
