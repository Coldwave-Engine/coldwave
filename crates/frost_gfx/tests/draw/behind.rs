//! The sky behind the meshes (`run/sky.rs`): drawn by their pass after what hides it, it is
//! to the byte the picture of a sky drawn before them by a pass of its own.
use super::*;

/// A cube `size` metres each way with its middle at `at`, blended and as whole as `look` says.
fn block(mesh: u32, at: [f32; 3], size: [f32; 3], look: [f32; 2]) -> MeshDraw {
    let mut draw = placed(mesh, at[0], at[1], at[2]);
    for (axis, size) in size.into_iter().enumerate() {
        draw.rows[axis][axis] = size;
    }
    draw.look[2..].copy_from_slice(&look);
    draw
}

/// Three frames, 128 pixels square, of a camera moving across: a floor and a wall, whole, a
/// block `faded` stands between in the order they are drawn, a pane that is see-through and
/// one that adds its light, over a sky.
fn frames(gfx: &mut Gfx, graph: &Graph, faded: f32, outline: f32) -> Vec<Vec<u8>> {
    gfx.use_graph(graph).unwrap();
    let meshes = [
        gfx.mesh(&cube([200, 180, 160, 255]), &Paint::default()).unwrap(),
        gfx.mesh(&cube([90, 140, 200, 120]), &Paint::default()).unwrap(),
    ];
    let target = gfx.target(128, 128).unwrap();
    let whole = [0.0, 1.0];
    let mut draws = [
        block(0, [0.0, -1.5, -5.0], [6.0, 1.0, 8.0], whole),
        block(0, [-2.0, 0.5, -6.0], [2.0, 2.0, 1.0], [0.0, faded]),
        block(0, [1.0, 0.0, -8.0], [3.0, 3.0, 1.0], whole),
        block(1, [0.0, 0.5, -4.0], [2.0, 1.5, 0.2], [MeshDraw::BLEND, 1.0]),
        block(1, [1.5, 1.5, -4.5], [1.0, 1.0, 0.2], [MeshDraw::ADD, 1.0]),
    ];
    draws[2].outline = [outline, 1.0, 0.2, 0.1];
    let frame = |at: u8| {
        let x = f32::from(at) * 0.05;
        let sky = frost_gfx::SkyView {
            ahead: [0.0, 0.0, -1.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            zenith: [0.1, 0.3, 0.8],
            horizon: [0.8, 0.7, 0.6],
            ground: [0.2, 0.2, 0.1],
            towards: [0.0, 0.6, -0.8],
            glow: [0.9, 0.8, 0.5],
        };
        let view = View3 {
            clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, -x, 0.0, 0.1, 0.0],
            ambient: [0.6; 3],
            sky: Some(sky),
            ..View3::default()
        };
        let batch =
            Batch { meshes: &draws, view, ..Batch::new(BACKGROUND, Camera::pixels(128.0, 128.0), &[]) };
        gfx.render(&target, &batch, &[], &meshes);
        gfx.read(&target).unwrap()
    };
    (0..3).map(frame).collect()
}

#[test]
fn a_sky_drawn_behind_the_meshes_is_the_picture_of_one_drawn_before_them() {
    let Some(mut gfx) = gfx("a_sky_drawn_behind_the_meshes_is_the_picture_of_one_drawn_before_them") else {
        return;
    };
    let show = pass("show", effect("copy"), FRAME, &["scene"]);
    let mut graph = Graph::implicit_sky();
    graph.targets.push(scene("scene", Size::Frame));
    graph.passes[..2].iter_mut().for_each(|pass| pass.into = "scene".to_owned());
    graph.passes.insert(2, show.clone());
    let mut fine = graph.clone();
    fine.raster.samples = 4;
    // With `taa` the meshes test the depth its distance pass left, which holds what fades.
    for graph in [graph.clone(), graph.steadied(1.0), fine] {
        // Shown before the meshes are drawn too, so the sky is a pass of its own.
        let mut apart = graph.clone();
        let meshes = apart.passes.iter().position(|pass| pass.work == Work::Meshes).unwrap();
        apart.passes.insert(meshes, PassSpec { name: "first".to_owned(), ..show.clone() });
        for (faded, outline) in [(1.0, 0.0), (0.4, 0.0), (1.0, 3.0), (0.4, 3.0)] {
            let kept = frames(&mut gfx, &apart, faded, outline);
            assert!(gfx.graph().steps.iter().all(|step| step.within.is_none()));
            let behind = frames(&mut gfx, &graph, faded, outline);
            assert!(gfx.graph().steps.iter().any(|step| step.within.is_some()));
            for (at, (kept, behind)) in kept.iter().zip(&behind).enumerate() {
                let wrong = pixels(kept).iter().zip(pixels(behind)).filter(|(a, b)| a != b).count();
                assert_eq!(wrong, 0, "faded {faded}, outline {outline}, frame {at}");
            }
        }
    }
}
