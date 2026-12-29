//! Skinning on the device: a mesh bent by the frame's joints is the picture, and casts the
//! shadow, of the same mesh bent on the CPU first.
use super::*;
use frost_gfx::Shadow;

/// Two joints: a slide to the right and up, and a turn about y of 36.87 degrees (a 3, 4,
/// 5 triangle) with a stretch along x.
const JOINTS: [[[f32; 4]; 3]; 2] = [
    [[1.0, 0.0, 0.0, 0.4], [0.0, 1.0, 0.0, 0.2], [0.0, 0.0, 1.0, 0.0]],
    [[1.2, 0.0, 0.6, -0.2], [0.0, 1.0, 0.0, 0.0], [-0.96, 0.0, 0.8, 0.0]],
];

/// The cube's corners at the back follow the first joint; the rest are a quarter each of
/// it and three quarters of the second.
fn skinned_cube() -> MeshData {
    let mut cube = cube([200, 60, 40, 255]);
    for p in &cube.positions {
        let back = p[2] < 0.0;
        cube.joints.push(if back { [0, 0, 0, 0] } else { [0, 1, 0, 0] });
        cube.weights.push(if back { [1.0, 0.0, 0.0, 0.0] } else { [0.25, 0.75, 0.0, 0.0] });
    }
    cube
}

/// The same cube, some of whose corners six joints hold: the same moves, shared out among more
/// of them, so it is the same cube bent.
fn held_by_six() -> MeshData {
    let mut cube = skinned_cube();
    cube.more = vec![Default::default(); cube.positions.len() - 1];
    for at in 0..cube.more.len() {
        if cube.weights[at][1] == 0.0 {
            continue;
        }
        (cube.joints[at], cube.weights[at]) = ([0, 1, 1, 1], [0.25, 0.25, 0.125, 0.125]);
        cube.more[at] = ([1, 1, 0, 0], [0.125, 0.125, 0.0, 0.0]);
    }
    cube
}

/// The same cube bent on the CPU, as posing did it before the device could.
fn bent_on_the_cpu(cube: &MeshData) -> MeshData {
    let mut out = MeshData { joints: Vec::new(), weights: Vec::new(), ..cube.clone() };
    for at in 0..cube.positions.len() {
        let mut m = [[0.0f32; 4]; 3];
        for k in 0..4 {
            let w = cube.weights[at][k];
            if w != 0.0 {
                let joint = JOINTS[cube.joints[at][k] as usize];
                for (row, from) in m.iter_mut().zip(joint) {
                    row.iter_mut().zip(from).for_each(|(sum, v)| *sum += w * v);
                }
            }
        }
        let place = |p: [f32; 3], w: f32| m.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3] * w);
        // The normal as a placement turns one: this sum does not scale every way alike.
        let n = frost_gfx::lit::turned_normal(m.map(|r| [r[0], r[1], r[2]]), cube.normals[at]);
        let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        out.positions[at] = place(cube.positions[at], 1.0);
        out.normals[at] = n.map(|c| c / long);
    }
    out
}

#[test]
fn a_mesh_bent_by_its_joints_on_the_device_is_the_picture_and_the_shadow_of_one_bent_on_the_cpu() {
    let Some(mut gfx) =
        gfx("a_mesh_bent_by_its_joints_on_the_device_is_the_picture_and_the_shadow_of_one_bent_on_the_cpu")
    else {
        return;
    };
    gfx.use_graph(&Graph::implicit_3d()).unwrap();
    let skinned = skinned_cube();
    let meshes = [
        gfx.mesh(&skinned, &Paint::default()).unwrap(),
        gfx.mesh(&bent_on_the_cpu(&skinned), &Paint::default()).unwrap(),
        gfx.mesh(&cube([180, 180, 180, 255]), &Paint::default()).unwrap(),
        gfx.mesh(&held_by_six(), &Paint::default()).unwrap(),
    ];
    let target = gfx.target(96, 96).unwrap();
    // A sun straight down, casting the cube's shadow onto a floor under it.
    let clip = [0.25, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, -0.25, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0];
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [0.25; 3],
        sun: [0.0, -1.0, 0.0],
        sun_color: [0.8; 3],
        shadow: Some(Shadow { clip, lift: 0.01, bias: 0.0001 }),
        ..View3::default()
    };
    let floor = MeshDraw {
        rows: [[4.0, 0.0, 0.0, 0.0], [0.0, 0.05, 0.0, -1.2], [0.0, 0.0, 4.0, -4.0]],
        ..placed(2, 0.0, 0.0, 0.0)
    };
    // A first joint that is no one's: the cube's are the frame's second and third.
    let mut joints: Vec<[f32; 4]> = vec![[9.0; 4]; 3];
    joints.extend(JOINTS.iter().flatten());
    let mut picture = |draws: &[MeshDraw]| {
        let batch = Batch {
            meshes: draws,
            view: view.clone(),
            joints: &joints,
            ..Batch::new(BACKGROUND, Camera::pixels(96.0, 96.0), &[])
        };
        gfx.render(&target, &batch, &[], &meshes);
        gfx.read(&target).unwrap()
    };
    let on_the_device = picture(&[MeshDraw { skin: 2, ..placed(0, 0.0, 0.0, -4.0) }, floor]);
    let by_six = picture(&[MeshDraw { skin: 2, ..placed(3, 0.0, 0.0, -4.0) }, floor]);
    let on_the_cpu = picture(&[placed(1, 0.0, 0.0, -4.0), floor]);
    let unbent = picture(&[placed(0, 0.0, 0.0, -4.0), floor]);
    let differing = |a: &[u8], b: &[u8]| {
        pixels(a)
            .iter()
            .zip(pixels(b))
            .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 1))
            .count()
    };
    assert_eq!(differing(&on_the_device, &on_the_cpu), 0, "bent on the device as on the CPU");
    assert_eq!(differing(&by_six, &on_the_cpu), 0, "and by more than four joints a corner");
    let bent = differing(&on_the_device, &unbent);
    assert!(bent > 40, "and bent: skin 0 draws the mesh as it is ({bent} pixels differ)");
    let shadowed = |rgba: &[u8]| pixels(rgba).iter().filter(|p| p[0] < 110 && p[0] == p[1]).count();
    assert!(shadowed(&on_the_device) > 20, "the bent cube's shadow on the floor");
    assert_eq!(shadowed(&on_the_device), shadowed(&on_the_cpu));
}

#[test]
fn dense_skinned_depth_prepass_keeps_the_sparse_picture() {
    let Some(mut gfx) = gfx("dense_skinned_depth_prepass_keeps_the_sparse_picture") else {
        return;
    };
    gfx.use_graph(&Graph::implicit_3d()).unwrap();
    let meshes = [gfx.mesh(&skinned_cube(), &Paint::default()).unwrap()];
    let target = gfx.target(64, 64).unwrap();
    let joints: Vec<_> = JOINTS.into_iter().flatten().collect();
    let draws = vec![MeshDraw { skin: 1, ..placed(0, 0., 0., -4.) }; 5000];
    let view = View3 {
        clip: [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 0., -1., 0., 0., 0.1, 0.],
        ambient: [1.; 3],
        ..View3::default()
    };
    let mut batch = Batch {
        meshes: &draws[..1],
        joints: &joints,
        view,
        ..Batch::new(BACKGROUND, Camera::pixels(64., 64.), &[])
    };
    gfx.render(&target, &batch, &[], &meshes);
    let sparse = gfx.read(&target).unwrap();
    frost_profile::end_frame();
    // 5,000 cubes cross both prepass thresholds. The coplanar copies add no pixels.
    batch.meshes = &draws;
    gfx.render(&target, &batch, &[], &meshes);
    let dense = gfx.read(&target).unwrap();
    frost_profile::end_frame();
    assert!(frost_profile::last_frame()
        .counters
        .iter()
        .any(|c| c.name == "depth_prepass_draws" && c.value > 0));
    assert_eq!(dense, sparse);
}

#[test]
fn depth_prepass_keeps_coplanar_first_writers_and_nearly_equal_depths() {
    let Some(mut gfx) = gfx("depth_prepass_keeps_coplanar_first_writers_and_nearly_equal_depths") else {
        return;
    };
    gfx.use_graph(&Graph::implicit_3d()).unwrap();
    let meshes = [
        gfx.mesh(&cube([220, 30, 20, 255]), &Paint::default()).unwrap(),
        gfx.mesh(&cube([20, 220, 30, 255]), &Paint::default()).unwrap(),
    ];
    let target = gfx.target(64, 64).unwrap();
    let view = View3 {
        clip: [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 0., -1., 0., 0., 0.1, 0.],
        ambient: [1.; 3],
        ..View3::default()
    };
    for (first, z) in [(0, -4.0), (1, -4.0), (0, f32::from_bits((-4.0f32).to_bits() - 1))] {
        let sparse = [placed(first, 0., 0., -4.), placed(1 - first, 0., 0., z)];
        let mut batch = Batch {
            meshes: &sparse,
            view: view.clone(),
            ..Batch::new(BACKGROUND, Camera::pixels(64., 64.), &[])
        };
        gfx.render(&target, &batch, &[], &meshes);
        let expected = gfx.read(&target).unwrap();
        let mut dense = vec![sparse[0]; 5000];
        dense.push(sparse[1]);
        batch.meshes = &dense;
        frost_profile::end_frame();
        gfx.render(&target, &batch, &[], &meshes);
        let got = gfx.read(&target).unwrap();
        frost_profile::end_frame();
        assert!(frost_profile::last_frame()
            .counters
            .iter()
            .any(|c| c.name == "depth_prepass_draws" && c.value > 0));
        assert_eq!(got, expected, "first mesh {first}, second depth {z}");
    }
}

/// Shapes: a corner is moved by those its body weighs before its joints bend it, in the
/// picture and in its shadow, and a body that weighs none is drawn to the bit as a mesh with none.
#[test]
fn a_mesh_moved_by_its_shapes_on_the_device_is_one_moved_on_the_cpu_first() {
    let Some(mut gfx) = gfx("a_mesh_moved_by_its_shapes_on_the_device_is_one_moved_on_the_cpu_first") else {
        return;
    };
    gfx.use_graph(&Graph::implicit_3d()).unwrap();
    let bare = skinned_cube();
    let count = bare.positions.len() as u32;
    // The first moves the corners at the front out; the last, one of its own; fourteen
    // of them, two more than are drawn at once.
    let mut shapes: Vec<frost_gfx::ShapeMoves> = (0..13)
        .map(|shape| {
            let corners = (0..count)
                .filter(|corner| bare.positions[*corner as usize][2] > 0.0 && corner % 9 >= shape / 2);
            let corners =
                corners.map(|corner| (corner, [0.05 * shape as f32, 0.12, 0.02], [0.0, 0.25, -0.125]));
            frost_gfx::ShapeMoves { shape, corners: corners.collect() }
        })
        .collect();
    shapes.push(frost_gfx::ShapeMoves { shape: 13, corners: vec![(count - 1, [0.0, 0.3, 0.0], [0.0; 3])] });
    let shaped = MeshData { shapes: shapes.clone(), ..bare.clone() };
    let weights = [0.01, 0.5, -0.25, 0.75, 0.3, 0.4, -0.5, 0.35, -0.02, 0.1, -0.1, 0.12, -0.12, 1.0];
    let mut moved = bare.clone();
    // Those of most weight: all but the first and the ninth.
    for moves in shapes.iter().filter(|moves| ![0, 8].contains(&moves.shape)) {
        for (corner, place, normal) in &moves.corners {
            let (at, weight) = (*corner as usize, weights[moves.shape as usize]);
            for c in 0..3 {
                moved.positions[at][c] += weight * place[c];
                // As the device keeps it: 127ths.
                moved.normals[at][c] += weight * (normal[c] * 127.0).round() / 127.0;
            }
        }
    }
    let bent = MeshData { shapes: Vec::new(), ..bent_on_the_cpu(&moved) };
    let meshes = [&shaped, &bent, &bare, &cube([180, 180, 180, 255])]
        .map(|data| gfx.mesh(data, &Paint::default()).unwrap());
    let target = gfx.target(96, 96).unwrap();
    let clip = [0.25, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, -0.25, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0];
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [0.25; 3],
        sun: [0.0, -1.0, 0.0],
        sun_color: [0.8; 3],
        shadow: Some(Shadow { clip, lift: 0.01, bias: 0.0001 }),
        ..View3::default()
    };
    let floor = MeshDraw {
        rows: [[4.0, 0.0, 0.0, 0.0], [0.0, 0.05, 0.0, -1.2], [0.0, 0.0, 4.0, -4.0]],
        ..placed(3, 0.0, 0.0, 0.0)
    };
    let mut picture = |draw: MeshDraw, weights: &[f32]| {
        // A body's weights lie before its first joint.
        let mut joints: Vec<[f32; 4]> = frost_gfx::shape_texels(weights).to_vec();
        joints.extend(JOINTS.concat());
        let batch = Batch {
            meshes: &[draw, floor],
            view: view.clone(),
            joints: &joints,
            ..Batch::new(BACKGROUND, Camera::pixels(96.0, 96.0), &[])
        };
        gfx.render(&target, &batch, &[], &meshes);
        gfx.read(&target).unwrap()
    };
    let skin = frost_gfx::SHAPE_JOINTS + 1;
    let shown = picture(MeshDraw { skin, ..placed(0, 0.0, 0.0, -4.0) }, &weights);
    let by_hand = picture(placed(1, 0.0, 0.0, -4.0), &[]);
    let differing = |a: &[u8], b: &[u8]| {
        let far = |(a, b): (&[u8; 4], &[u8; 4])| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 1);
        pixels(a).iter().zip(pixels(b)).filter(|(a, b)| far((a, b))).count()
    };
    assert!(differing(&shown, &by_hand) <= 2, "{} pixels differ", differing(&shown, &by_hand));
    let still = picture(MeshDraw { skin, ..placed(0, 0.0, 0.0, -4.0) }, &[0.0; 14]);
    let plain = picture(MeshDraw { skin, ..placed(2, 0.0, 0.0, -4.0) }, &[]);
    assert_eq!(still, plain, "none weighed is the mesh as it is, to the bit");
    assert!(differing(&shown, &still) > 40, "and weighed it moves");
}
