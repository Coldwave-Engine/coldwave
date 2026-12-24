//! The sun's map in cascades: each drawn into its square of the one map, by a pass of its
//! own after the nearest clears the map, with what was made for the first frame kept.
use super::*;
use crate::{ShadowFace, CASCADES, SHADOW_SIDE};

fn mesh() -> MeshDraw {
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
        outline: MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
        impostors: false,
    }
}

/// A sun's pass: the depth map it drew into and whether it cleared it, and the square it
/// drew into first.
type SunPass = (Option<(u32, bool)>, Option<([u32; 2], u32)>);

/// The sun's passes of the last frame.
fn sun_passes(device: &Recorder) -> Vec<SunPass> {
    let last = device.recorded.iter().rposition(|pass| pass.name == "meshes").unwrap();
    let first = device.recorded[..last].iter().rposition(|pass| pass.name == "meshes").map_or(0, |at| at + 1);
    device.recorded[first..last]
        .iter()
        .filter(|pass| pass.name == "shadow.sun")
        .map(|pass| {
            let square = pass.commands.iter().find_map(|command| match *command {
                Command::Viewport { at, side } => Some((at, side)),
                _ => None,
            });
            (pass.depth, square)
        })
        .collect()
}

#[test]
fn each_cascade_is_drawn_into_its_square_of_the_one_map_and_only_the_nearest_clears_it() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let draws = [mesh(); 2];
    let mut batch = Batch { meshes: &draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    let shadow = Shadow { clip: batch.view.clip, lift: 0.01, bias: 0.0001 };
    let side = SHADOW_SIDE / 2;
    for k in 0..CASCADES as u32 {
        let at = [(k % 2) * side, (k / 2) * side];
        batch.view.cascades[k as usize] = Some(ShadowFace { shadow, at, side });
    }
    batch.view.shadow = Some(shadow);
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    let passes = sun_passes(&device);
    let map = passes[0].0.unwrap().0;
    let expected: Vec<_> =
        (0..4u32).map(|k| (Some((map, k == 0)), Some(([(k % 2) * side, (k / 2) * side], side)))).collect();
    assert_eq!(passes, expected);
    assert_eq!(device.targets.iter().filter(|size| **size == (SHADOW_SIDE, SHADOW_SIDE)).count(), 1);
    // Each pass draws the casters.
    let drawn =
        device.recorded.iter().filter(|pass| pass.name == "shadow.sun").all(|pass| {
            pass.commands.iter().any(|command| matches!(command, Command::Mesh { count: 2, .. }))
        });
    assert!(drawn);
    let made = device.next;
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(device.next, made, "the map, the buffers and the groups are kept");
    assert_eq!(sun_passes(&device), [], "nothing moved: every square is kept (`kept.rs`)");
    runner.forget_shadows();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(sun_passes(&device), expected);
    // One map again: one pass over the whole of it, no square.
    batch.view.cascades = [None; CASCADES];
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(sun_passes(&device), [(Some((map, true)), None)]);
}

/// The frame's picture of floats made again, taller for more joints, is what every shadow
/// is drawn with from then on: the sun's nearest cascade, each of its others and each face
/// of the atlas, whose groups were made before it.
#[test]
fn every_shadow_group_is_bound_again_to_the_frame_s_floats_made_again() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let draws = [mesh(); 2];
    let mut batch = Batch { meshes: &draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    let shadow = Shadow { clip: batch.view.clip, lift: 0.01, bias: 0.0001 };
    let side = SHADOW_SIDE / 2;
    for k in 0..CASCADES as u32 {
        let at = [(k % 2) * side, (k / 2) * side];
        batch.view.cascades[k as usize] = Some(ShadowFace { shadow, at, side });
    }
    batch.view.shadow = Some(shadow);
    for k in 0..2 {
        batch.view.faces[k] = Some(ShadowFace { shadow, at: [k as u32 * 512, 0], side: 512 });
    }
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    let first = runner.meshes.as_ref().unwrap().joints.0;
    // Six thousand texels: eight rows, where the picture had one.
    let many = vec![[0.0; 4]; 6_000];
    batch.joints = &many;
    runner.forget_shadows();
    let from = device.recorded.len();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    let joints = runner.meshes.as_ref().unwrap().joints.0;
    assert_ne!(joints, first, "made again");
    let mut groups = 0;
    for pass in device.recorded[from..].iter().filter(|pass| pass.name.starts_with("shadow.")) {
        for command in &pass.commands {
            if let Command::View(group) = command {
                assert_eq!(device.shadow_groups.get(group), Some(&joints), "{}", pass.name);
                groups += 1;
            }
        }
    }
    assert!(groups >= CASCADES + 2, "the sun's four squares and two faces: {groups}");
}
