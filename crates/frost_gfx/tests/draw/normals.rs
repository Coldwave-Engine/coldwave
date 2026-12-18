//! Normals under a placement that does not scale every way alike: a thing stretched one
//! way is lit as its stretched surface lies.

use frost_gfx::graph::Graph;
use frost_gfx::{MeshData, MeshDraw, Paint, View3};

use super::graphs::placed;
use super::*;

/// A ball of radius a half, `scale`d along x, y and z as it is made: its corners where the
/// stretched ball has them and its normals standing on that surface (a point's place over
/// the square of each scale). `scale` of 1 each way is the plain ball.
fn ball(scale: [f32; 3]) -> MeshData {
    let (rings, around) = (24u32, 48u32);
    let mut mesh = MeshData::default();
    for ring in 0..=rings {
        let polar = std::f32::consts::PI * ring as f32 / rings as f32;
        for step in 0..=around {
            let turn = std::f32::consts::TAU * step as f32 / around as f32;
            let on = [polar.sin() * turn.cos(), polar.cos(), polar.sin() * turn.sin()];
            mesh.positions.push([0, 1, 2].map(|k| on[k] * 0.5 * scale[k]));
            let stands = [0, 1, 2].map(|k| on[k] / scale[k]);
            let long = stands.iter().map(|c| c * c).sum::<f32>().sqrt();
            mesh.normals.push(stands.map(|c| c / long));
            mesh.colors.push([255, 255, 255, 255]);
        }
    }
    for ring in 0..rings {
        for step in 0..around {
            let a = ring * (around + 1) + step;
            let b = a + around + 1;
            mesh.indices.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    mesh
}

/// The pixels of two pictures that differ by more than `by` in a channel, and the most
/// any does.
fn differing(a: &[u8], b: &[u8], by: u8) -> (usize, u8) {
    let most = |(a, b): (&[u8; 4], &[u8; 4])| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
    let each: Vec<u8> = pixels(a).iter().zip(pixels(b)).map(most).collect();
    (each.iter().filter(|d| **d > by).count(), each.iter().copied().max().unwrap_or(0))
}

/// A ball placed three times as tall as it is wide and lit from the side is the picture
/// of a ball made that tall, whose normals are its surface's own: drawn alone, as one of
/// a run of instances, and bent that tall by a joint.
#[test]
fn a_ball_placed_three_times_as_tall_is_lit_as_one_made_that_tall() {
    let Some(mut gfx) = gfx("a_ball_placed_three_times_as_tall_is_lit_as_one_made_that_tall") else {
        return;
    };
    gfx.use_graph(&Graph::implicit_3d()).unwrap();
    let tall = [1.0, 3.0, 1.0];
    let mut boned = ball([1.0; 3]);
    boned.joints = vec![[0; 4]; boned.positions.len()];
    boned.weights = vec![[1.0, 0.0, 0.0, 0.0]; boned.positions.len()];
    let meshes = [
        gfx.mesh(&ball([1.0; 3]), &Paint::default()).unwrap(),
        gfx.mesh(&ball(tall), &Paint::default()).unwrap(),
        gfx.mesh(&boned, &Paint::default()).unwrap(),
    ];
    let target = gfx.target(128, 128).unwrap();
    // The sun from the right and a little above and in front; a little light everywhere.
    let towards = [-0.8f32, -0.36, -0.48];
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [0.05; 3],
        sun: towards,
        sun_color: [0.9; 3],
        ..View3::default()
    };
    let stretched = |mesh: u32, x: f32| MeshDraw {
        rows: [[1.0, 0.0, 0.0, x], [0.0, 3.0, 0.0, 0.0], [0.0, 0.0, 1.0, -4.0]],
        ..placed(mesh, 0.0, 0.0, 0.0)
    };
    // The one joint: three times as tall. A first joint that is no one's comes before it.
    let mut joints: Vec<[f32; 4]> = vec![[9.0; 4]; 3];
    joints.extend([[1.0, 0.0, 0.0, 0.0], [0.0, 3.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]);
    let mut picture = |draws: &[MeshDraw]| {
        let batch = Batch {
            meshes: draws,
            view: view.clone(),
            joints: &joints,
            ..Batch::new(BACKGROUND, Camera::pixels(128.0, 128.0), &[])
        };
        gfx.render(&target, &batch, &[], &meshes);
        gfx.read(&target).unwrap()
    };
    let made = picture(&[placed(1, -1.0, 0.0, -4.0), placed(1, 1.0, 0.0, -4.0)]);
    // Two of one mesh: one instanced draw.
    let placed_tall = picture(&[stretched(0, -1.0), stretched(0, 1.0)]);
    let (count, most) = differing(&placed_tall, &made, 3);
    assert_eq!(count, 0, "placed tall is lit as made tall: {count} pixels differ, by up to {most}");
    let bent = picture(&[
        MeshDraw { skin: 2, ..placed(2, -1.0, 0.0, -4.0) },
        MeshDraw { skin: 2, ..placed(2, 1.0, 0.0, -4.0) },
    ]);
    let (count, most) = differing(&bent, &made, 3);
    assert_eq!(count, 0, "bent tall by a joint too: {count} pixels differ, by up to {most}");
    // And it is lit: the side towards the sun is bright, the other dark.
    let (lit, dark) = (pixel(&made, 128, 85, 64), pixel(&made, 128, 75, 64));
    assert!(lit[0] > 150 && dark[0] < 90, "lit from the right: {lit:?} and {dark:?}");
}
