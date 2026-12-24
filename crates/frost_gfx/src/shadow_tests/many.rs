//! The lights past the strongest through the real runner: a game that says it can have more has
//! them in every lit pipeline and room for them from its load on, so the first frame with more
//! makes nothing, and a frame with none writes the view's block alone; a game that does not say
//! so makes the pipelines and the buffer it made before there were more.
use super::*;
use crate::{grid::TAIL_BYTES, PointLight, LIGHTS};

fn mesh() -> MeshDraw {
    MeshDraw {
        mesh: 0,
        rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., -3.]],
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
        impostors: false,
    }
}

/// The modes of the pipelines the meshes pass of the last frame drew its runs with.
pub(super) fn lit_with(device: &Recorder) -> Vec<crate::raster::Mode> {
    drawn_with(device, "meshes")
}

/// The same of the last frame's pass named `pass`.
pub(super) fn drawn_with(device: &Recorder, pass: &str) -> Vec<crate::raster::Mode> {
    let pass = device.recorded.iter().rev().find(|recorded| recorded.name == pass).unwrap();
    let mut pipeline = None;
    let mut out = Vec::new();
    for command in &pass.commands {
        match *command {
            Command::Pipeline(id) => pipeline = Some(id),
            Command::Mesh { .. } => {
                let id = pipeline.unwrap();
                out.push(device.modes.iter().find(|(made, _, _)| *made == id).unwrap().2);
            }
            _ => {}
        }
    }
    out
}

fn lamp(i: usize) -> PointLight {
    PointLight { at: [i as f32 * 0.5 - 4.0, 1.0, -3.0], range: 3.0, color: [1.0; 3], cone: None, fog: 0.0 }
}

/// Whether every lit pipeline `device` made lights by those past the strongest, and that none
/// of any other kind does.
fn all_many(device: &Recorder) -> bool {
    let lit = |kind: &PipelineKind| matches!(kind, PipelineKind::Meshes(..));
    assert!(device.modes.iter().all(|(_, kind, mode)| lit(kind) || !mode.many), "a lit one alone");
    device.modes.iter().filter(|(_, kind, _)| lit(kind)).all(|(_, _, mode)| mode.many)
}

#[test]
fn the_first_frame_past_the_strongest_makes_nothing_in_a_game_that_can_have_it() {
    let mut device = Recorder::default();
    let graph = Graph::implicit_3d().many_lit().compile().unwrap();
    let mut runner = Runner::new(&mut device, graph).unwrap();
    // Every variant a game can draw with, a posed thing's, a physical sky's and fur's too.
    let every =
        crate::Warm { posed: true, doors: true, over: true, sky: true, fur: true, ..Default::default() };
    runner.warm(&mut device, every);
    assert!(all_many(&device));
    let fur = |kind: &PipelineKind| matches!(kind, PipelineKind::Meshes(_, _, crate::stage::FUR, _));
    assert!(device.modes.iter().any(|(_, kind, mode)| fur(kind) && mode.many), "a shot lights fur");
    let draws = [mesh(); 2];
    let mut batch = Batch { meshes: &draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    batch.view.count = LIGHTS as u32;
    (0..LIGHTS).for_each(|i| batch.view.lights[i] = lamp(i));
    let view = runner.meshes.as_ref().unwrap().view;
    assert_eq!(device.buffers[&view].len() as u64, VIEW_BYTES + TAIL_BYTES, "room from the start");
    let mut writes = |device: &mut Recorder, more: usize| -> Vec<usize> {
        batch.view.more = (0..more).map(|i| (100 + i as u32, lamp(i))).collect();
        device.uploads.clear();
        runner.frame(device, &(), (64, 64), &batch, &[], &[(false, false)]);
        assert_eq!(runner.meshes.as_ref().unwrap().view, view, "the view's buffer kept");
        device.uploads.iter().filter(|(at, _)| *at == view).map(|(_, n)| *n).collect()
    };
    let (block, tail) = (VIEW_BYTES as usize, TAIL_BYTES as usize);
    assert_eq!(writes(&mut device, 0), [block], "the block alone");
    let made = (device.next, device.modes.len());
    // Four guns fire, and are done, and fire again: nothing is made.
    assert_eq!(writes(&mut device, 20), [block, tail]);
    assert!(lit_with(&device).iter().all(|mode| mode.many));
    assert_eq!(writes(&mut device, 0), [block], "none again, which the block says");
    assert_eq!(writes(&mut device, 3), [block, tail]);
    assert_eq!((device.next, device.modes.len()), made, "nothing made while it plays");
}

#[test]
fn a_game_that_cannot_have_more_has_the_pipelines_and_the_view_it_had() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    runner.warm(&mut device, crate::Warm { sky: true, ..Default::default() });
    assert!(device.modes.iter().all(|(_, _, mode)| !mode.many));
    let view = runner.meshes.as_ref().unwrap().view;
    assert_eq!(device.buffers[&view].len() as u64, VIEW_BYTES);
}
