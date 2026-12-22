//! The many-lights twin through the real runner: a frame with no more lights than the
//! strongest makes no twin, grows no buffer and writes the view's block alone, as before
//! there were more; a frame with more grows the view's buffer once, writes the tail after
//! the block and draws every lit run with its twin; and the next frame with no more draws
//! with the plain pipelines again, making nothing.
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
    }
}

/// The modes of the pipelines the meshes pass of the last frame drew its runs with.
fn lit_with(device: &Recorder) -> Vec<crate::raster::Mode> {
    let pass = device.recorded.iter().rev().find(|pass| pass.name == "meshes").unwrap();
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
    PointLight { at: [i as f32 * 0.5 - 4.0, 1.0, -3.0], range: 3.0, color: [1.0; 3], cone: None }
}

#[test]
fn sixteen_lights_make_no_twin_and_more_draw_with_twins_after_growing_the_view_once() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let draws = [mesh(); 2];
    let mut batch = Batch { meshes: &draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    batch.view.count = LIGHTS as u32;
    (0..LIGHTS).for_each(|i| batch.view.lights[i] = lamp(i));
    let view = runner.meshes.as_ref().unwrap().view;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert!(device.modes.iter().all(|(_, _, mode)| !mode.many), "no twin made");
    assert!(lit_with(&device).iter().all(|mode| !mode.many));
    assert_eq!(runner.meshes.as_ref().unwrap().view, view, "the view's buffer kept");
    assert_eq!(device.buffers[&view].len() as u64, VIEW_BYTES);
    let writes: Vec<usize> = device.uploads.iter().filter(|(at, _)| *at == view).map(|(_, n)| *n).collect();
    assert_eq!(writes, [VIEW_BYTES as usize], "the block alone");

    // Twenty more: the view's buffer made again with room, the tail written after the
    // block, every lit run drawn by its twin.
    batch.view.more = (0..20).map(|i| (100 + i as u32, lamp(i))).collect();
    device.uploads.clear();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    let grown = runner.meshes.as_ref().unwrap().view;
    assert_ne!(grown, view);
    assert_eq!(device.buffers[&grown].len() as u64, VIEW_BYTES + TAIL_BYTES);
    let writes: Vec<usize> = device.uploads.iter().filter(|(at, _)| *at == grown).map(|(_, n)| *n).collect();
    assert_eq!(writes, [VIEW_BYTES as usize, TAIL_BYTES as usize]);
    let modes = lit_with(&device);
    assert!(!modes.is_empty() && modes.iter().all(|mode| mode.many), "{modes:?}");
    let made = device.next;

    // None again: the plain pipelines, the grown buffer kept, nothing made.
    batch.view.more.clear();
    device.uploads.clear();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert!(lit_with(&device).iter().all(|mode| !mode.many));
    assert_eq!(device.next, made, "nothing made");
    let writes: Vec<usize> = device.uploads.iter().filter(|(at, _)| *at == grown).map(|(_, n)| *n).collect();
    assert_eq!(writes, [VIEW_BYTES as usize], "the block alone");
    // And more again: the twins made before, nothing made.
    batch.view.more = (0..3).map(|i| (100 + i as u32, lamp(i))).collect();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert!(lit_with(&device).iter().all(|mode| mode.many));
    assert_eq!(device.next, made, "nothing made");
}

#[test]
fn a_warm_list_with_many_makes_the_twins_before_the_first_frame() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    runner.warm(&mut device, crate::Warm { many: true, sky: true, ..Default::default() });
    let twins = device.modes.iter().filter(|(_, _, mode)| mode.many).count();
    let lit = device
        .modes
        .iter()
        .filter(|(_, kind, mode)| matches!(kind, PipelineKind::Meshes(..)) && !mode.many)
        .count();
    assert_eq!(twins, lit, "one twin for each lit pipeline, physical ones too");
    assert!(device.modes.iter().any(|(_, _, mode)| mode.many && mode.physical));
}
