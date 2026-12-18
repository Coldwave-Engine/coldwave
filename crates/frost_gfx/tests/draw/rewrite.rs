//! A mesh written over on the device (`Gfx::rewrite`): a mesh a script rewrites every
//! frame. Its picture is that of a mesh made anew with the same corners, and while the new
//! corners and triangles fit its buffers it holds no more of the device than before.

use frost_gfx::graph::Graph;
use frost_gfx::{MeshData, Paint, View3};

use super::graphs::placed;
use super::*;

/// Squares facing the eye, a unit a side, each `[x, y]` its lower left corner, in one
/// colour each.
fn squares(at: &[([f32; 2], [u8; 4])]) -> MeshData {
    let mut mesh = MeshData::default();
    for &([x, y], color) in at {
        let first = mesh.positions.len() as u32;
        for [dx, dy] in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
            mesh.positions.push([x + dx, y + dy, 0.0]);
            mesh.normals.push([0.0, 0.0, 1.0]);
            mesh.colors.push(color);
        }
        mesh.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    mesh
}

#[test]
fn a_mesh_written_over_is_drawn_as_one_made_anew_and_grows_only_when_it_must() {
    let Some(mut gfx) = gfx("a_mesh_written_over_is_drawn_as_one_made_anew_and_grows_only_when_it_must")
    else {
        return;
    };
    gfx.use_graph(&Graph::implicit_3d()).unwrap();
    let target = gfx.target(64, 64).unwrap();
    let view = View3 {
        clip: [0.25, 0.0, 0.0, 0.0, 0.0, 0.25, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [1.0; 3],
        ..View3::default()
    };
    let picture = |gfx: &mut Gfx, mesh: &frost_gfx::Mesh| {
        let draws = [placed(0, 0.0, 0.0, -2.0)];
        let batch = Batch {
            meshes: &draws,
            view: view.clone(),
            ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[])
        };
        gfx.render(&target, &batch, &[], std::slice::from_ref(mesh));
        gfx.read(&target).unwrap()
    };
    let (red, green) = ([220, 40, 40, 255], [40, 220, 40, 255]);
    let first = squares(&[([-2.0, -2.0], red)]);
    let moved = squares(&[([1.0, 0.5], green)]);
    let mut kept = gfx.mesh(&first, &Paint::default()).unwrap();
    let held = kept.device_bytes();
    let before = picture(&mut gfx, &kept);
    gfx.rewrite(&mut kept, &moved).unwrap();
    assert_eq!(kept.device_bytes(), held, "the same corners' count fits the buffers it had");
    let anew = gfx.mesh(&moved, &Paint::default()).unwrap();
    let (written, made) = (picture(&mut gfx, &kept), picture(&mut gfx, &anew));
    assert_eq!(written, made, "written over, it is the mesh made anew");
    assert_ne!(written, before, "and not the one it was");
    // Fewer corners and triangles fit too; more grow its buffers, once.
    let fewer = MeshData { indices: moved.indices[..3].to_vec(), ..moved.clone() };
    gfx.rewrite(&mut kept, &fewer).unwrap();
    assert_eq!(kept.device_bytes(), held);
    assert_eq!(kept.triangles(), 1);
    let more = squares(&[([-2.0, -2.0], red), ([1.0, 0.5], green), ([-1.5, 1.0], green)]);
    gfx.rewrite(&mut kept, &more).unwrap();
    assert!(kept.device_bytes() > held, "three squares need more than one held");
    let anew = gfx.mesh(&more, &Paint::default()).unwrap();
    assert_eq!(picture(&mut gfx, &kept), picture(&mut gfx, &anew));
    // A triangle that names a corner the mesh has not is refused, and the mesh kept.
    let wrong = MeshData { indices: vec![0, 1, 99], ..more.clone() };
    assert!(gfx.rewrite(&mut kept, &wrong).is_err());
    assert_eq!(kept.triangles(), 6);
}
