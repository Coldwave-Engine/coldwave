//! A scatter's far places through the real runner: a game with none makes nothing for them;
//! a frame that draws some draws them, and them alone, by the twins that read their corners
//! as places, in the picture and in the sun's map.
use super::*;

fn mesh(impostors: bool) -> MeshDraw {
    MeshDraw {
        mesh: u32::from(impostors),
        rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.5]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.; 4],
        look: MeshDraw::MODEL_S,
        emission: [0.; 4],
        tile: None,
        skin: 0,
        dither: 0.,
        outline: MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
        impostors,
    }
}

/// The mesh each draw of the first pass called `name` is of, and the pipeline before it.
fn drawn(device: &Recorder, name: &str) -> Vec<(u32, u32)> {
    let pass = device.recorded.iter().find(|pass| pass.name == name).unwrap();
    let mut pipeline = None;
    let mut out = Vec::new();
    for command in &pass.commands {
        match *command {
            Command::Pipeline(id) => pipeline = Some(id),
            Command::Mesh { mesh, .. } => out.push((mesh, pipeline.unwrap())),
            _ => {}
        }
    }
    out
}

#[test]
fn only_a_frame_with_far_places_makes_their_twins_and_only_they_are_drawn_by_them() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let draws = [mesh(false), mesh(true)];
    let meshes = [(false, false), (true, true)];
    let shadow = Shadow {
        clip: Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]).view.clip,
        lift: 0.01,
        bias: 0.0001,
    };
    let mut batch = Batch { meshes: &draws[..1], ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    batch.view.shadow = Some(shadow);
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &meshes);
    assert!(device.modes.iter().all(|(_, _, mode)| !mode.impostors), "none for a game with none");
    assert_eq!(runner.skinned.far.cards, None);

    batch.meshes = &draws;
    device.recorded.clear();
    let before = device.modes.len();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &meshes);
    let made: Vec<_> = device.modes[before..].iter().filter(|(_, _, mode)| mode.impostors).collect();
    assert!(!made.is_empty());
    for (_, _, mode) in &made {
        // Through each place's own door, both faces of its square, cut out as its picture is.
        assert!(mode.dither && mode.mask && !mode.coverage && mode.faces == 0, "{mode:?}");
    }
    let twin = |id: u32| made.iter().any(|(made, _, _)| *made == id);
    let lit = drawn(&device, "meshes");
    assert_eq!(lit.iter().map(|(mesh, _)| *mesh).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(lit.iter().map(|(_, id)| twin(*id)).collect::<Vec<_>>(), [false, true]);
    // The sun's map: the model by the plain pipeline, the places by their cards'.
    let cards = runner.skinned.far.cards.expect("a pipeline for their cards");
    let cast = drawn(&device, "shadow.sun");
    assert_eq!(
        cast.iter().map(|(mesh, id)| (*mesh, *id == cards)).collect::<Vec<_>>(),
        [(0, false), (1, true)]
    );

    let made = device.next;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &meshes);
    assert_eq!(device.next, made, "once");
}

#[test]
fn a_warm_list_with_far_places_makes_their_twins_for_every_sky_and_light_before_the_first_frame() {
    for many in [false, true] {
        let graph = Graph::implicit_3d();
        let mut graph = if many { graph.many_lit() } else { graph };
        graph.raster.samples = 4;
        let mut device = Recorder::default();
        let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
        let wanted =
            crate::Warm { impostors: true, sky: true, over: true, outline: true, ..Default::default() };
        runner.warm(&mut device, wanted);
        let far: Vec<_> =
            device.modes.iter().filter(|(_, _, mode)| mode.impostors).map(|(_, _, mode)| mode).collect();
        for physical in [false, true] {
            assert!(
                far.iter().any(|mode| (mode.physical, mode.many) == (physical, many)),
                "{physical} {many}"
            );
        }
        // At four samples a pixel, cut out by how much of each its picture covers; and neither
        // blended over nor outlined, which a far place never is.
        assert!(far.iter().all(|mode| mode.coverage && !mode.mask && !mode.over && !mode.outline));
    }
}
