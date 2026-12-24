//! Outlines through the real command builder: none built or drawn for a game with none;
//! each whole outlined run drawn again by its hull with its instances, right before it and
//! right after it.
use super::*;

fn mesh(outline: [f32; 4]) -> MeshDraw {
    MeshDraw {
        mesh: 0,
        rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.5]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.; 4],
        look: MeshDraw::MODEL_S,
        emission: [0.; 4],
        tile: None,
        skin: 0,
        dither: 0.,
        outline,
        uv: [0.0; 2],
        solid: false,
        impostors: false,
    }
}

/// The meshes pass's draws: each with whether it is an outline and the pipeline before it.
fn drawn(device: &Recorder) -> Vec<(u32, u32, bool, crate::raster::Mode)> {
    let pass = device.recorded.iter().find(|pass| pass.name == "meshes").unwrap();
    let mut pipeline = None;
    let mut out = Vec::new();
    for command in &pass.commands {
        match *command {
            Command::Pipeline(id) => pipeline = Some(id),
            Command::Mesh { first, count, outline, opaque, .. } => {
                let id = pipeline.unwrap();
                let (_, _, mode) = device.modes.iter().find(|(made, _, _)| *made == id).unwrap();
                assert!(!(outline && opaque), "a hull never seeds the depth prepass");
                out.push((first, count, outline, *mode));
            }
            _ => {}
        }
    }
    out
}

#[test]
fn a_game_with_no_outline_builds_and_draws_none() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let draws = [mesh(MeshDraw::NO_OUTLINE); 3];
    let batch = Batch { meshes: &draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert!(device.modes.iter().all(|(_, _, mode)| !mode.outline));
    assert_eq!(drawn(&device).len(), 1, "one run, drawn once");
}

#[test]
fn a_whole_outlined_run_is_drawn_again_by_its_hull_with_its_instances() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let line = [2., 0., 0., 0.];
    let plain = mesh(line);
    let mut mirrored = mesh(line);
    mirrored.rows[0][0] = -1.;
    let mut faded = mesh(line);
    faded.look[3] = 0.5;
    let draws = [plain, plain, mirrored, mesh(MeshDraw::NO_OUTLINE), faded];
    let batch = Batch { meshes: &draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    let draws_made = drawn(&device);
    let hulls: Vec<_> = draws_made.iter().filter(|(_, _, outline, _)| *outline).collect();
    // The two plain ones as one run, then the mirrored one, its faces wound the other way:
    // each before its run and after it.
    assert_eq!(hulls.len(), 4, "{draws_made:?}");
    let runs = [(0, 2, 1), (0, 2, 1), (2, 1, 2), (2, 1, 2)];
    assert_eq!(hulls.iter().map(|hull| (hull.0, hull.1, hull.3.faces)).collect::<Vec<_>>(), runs);
    for (at, hull) in draws_made.iter().enumerate().filter(|(_, (_, _, outline, _))| *outline) {
        assert!(hull.3.outline && !hull.3.over && !hull.3.coverage);
        // Before its run, which follows it; after it, which it follows.
        let lit = if hull.3.after { draws_made[at - 1] } else { draws_made[at + 1] };
        assert_eq!((lit.0, lit.1, lit.2), (hull.0, hull.1, false), "{at}: beside its own run");
    }
    // A masked part has no hull: its cards' would be drawn.
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, true)]);
    assert!(drawn(&device).iter().all(|(_, _, outline, _)| !outline));
}
