//! Bindings and empty compute work, checked through the real command builder.
use super::*;

pub(super) fn mesh() -> MeshDraw {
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
        outline: crate::MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
        impostors: false,
    }
}

#[test]
fn a_view_without_testable_bounds_records_no_culling_pass() {
    let mut device = Recorder { compute: true, ..Recorder::default() };
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    // More than a frame the CPU selects whatever the device.
    let count = instances::FEW + 1;
    let draws = vec![mesh(); count];
    let mut batch = Batch { meshes: &draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    // First exercise actual culling, then an unbounded view on the same buffers.
    let seen = vec![[0., 0., 0.5, 0.1]; count];
    batch.bounds = &seen;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(device.plans.len(), 1);
    let (always, unknown) = (vec![[0., 0., 0., -1.]; count], vec![[f32::NAN, 0., 0., 1.]; count]);
    for bounds in [&[][..], &always, &unknown] {
        device.plans.clear();
        device.recorded.clear();
        batch.bounds = bounds;
        runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
        assert!(device.plans.is_empty());
        let pass = device.recorded.iter().find(|p| p.name == "meshes").unwrap();
        let mut expected = Vec::new();
        crate::batch::pack_meshes(&draws, &[], &mut expected);
        assert_eq!(pass.instances, expected, "fallback still transfers every instance");
    }
}

#[test]
fn mesh_variants_bind_the_view_and_cookie_before_every_colour_draw() {
    let mut device = Recorder { compute: true, ..Recorder::default() };
    let mut graph = Graph::implicit_3d();
    graph.materials.push(MaterialSpec { name: "own".into(), ..MaterialSpec::default() });
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    let mut draws = vec![mesh(); 600];
    draws.extend([MeshDraw { skin: 1, ..mesh() }; 600]);
    let mut transparent = MeshDraw { skin: 1, ..mesh() };
    transparent.look[2] = MeshDraw::BLEND;
    draws.extend([transparent, MeshDraw { skin: 1, material: 1, ..mesh() }]);
    let bounds = vec![[0., 0., 0.5, 0.1]; draws.len()];
    let joints = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
    let mut batch = Batch {
        meshes: &draws,
        bounds: &bounds,
        joints: &joints,
        ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[])
    };
    batch.view.cookie = Some(0);
    let shadow = Shadow { clip: batch.view.clip, lift: 0., bias: 0. };
    batch.view.shadow = Some(shadow);
    batch.view.spot_shadow = Some(SpotShadow { light: 0, shadow });
    runner.frame(&mut device, &(), (64, 64), &batch, &[()], &[(false, false)]);
    for pass in &device.recorded {
        let (mut view, mut cookie, mut pipeline) = (false, None, None);
        for command in &pass.commands {
            match *command {
                Command::Pipeline(id) => {
                    pipeline = Some(id);
                    view = false;
                }
                Command::View(_) => view = true,
                Command::Cookie(id) => cookie = Some(id),
                Command::Mesh { first, .. } => {
                    assert!(view && pipeline.is_some(), "{}: view precedes draw {first}", pass.name);
                    if pass.name == "meshes" {
                        assert_eq!(cookie, Some(1));
                        let (_, _, mode) =
                            device.modes.iter().find(|(id, _, _)| Some(*id) == pipeline).unwrap();
                        assert_eq!(mode.skin, draws[first as usize].skin != 0);
                    }
                }
                _ => {}
            }
        }
    }
    assert!(device.recorded.iter().any(|p| p.name == "shadow.sun"));
    assert!(device.recorded.iter().any(|p| p.name == "shadow.spot"));
    assert!(!device.joints_written.is_empty());
}
