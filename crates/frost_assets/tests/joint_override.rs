//! Local edits feed the hierarchy before skinning.
use frost_assets::rig::{Local, Node, Rig};

#[test]
fn overriding_a_local_joint_moves_its_descendants_before_skinning() {
    let rig = Rig {
        nodes: vec![
            Node {
                name: "shoulder".into(),
                parent: None,
                rest: Local::Parts { t: [0.0; 3], r: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] },
            },
            Node {
                name: "hand".into(),
                parent: Some(0),
                rest: Local::Parts { t: [0.0, 2.0, 0.0], r: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] },
            },
        ],
        ..Default::default()
    };
    let posed = rig.pose_with(None, None, 1.0, |at, local| {
        if at == 0 {
            *local = Local::Parts { t: [3.0, 0.0, 0.0], r: [0.0, 0.0, 1.0, 1.0], s: [1.0; 3] };
        }
    });
    assert!((posed[1][12] - 1.0).abs() < 1e-6);
    assert!(posed[1][13].abs() < 1e-6);
    let rest = rig.pose(None, 0.0);
    assert_eq!(&rest[1][12..15], &[0.0, 2.0, 0.0]);
}
