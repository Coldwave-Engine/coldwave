//! The evaluator: keys reached at their steps, smooth through them, a look that never
//! flips, a follow that sits on its thing, an orbit that comes back, a 2D rectangle.

use super::{shot, Lens, Paths, Shot};
use crate::film::{read_all, Track};

const LENS: Lens = Lens { aspect: 16.0 / 9.0, flat: None };

fn track(text: &str) -> Track {
    read_all(&[("shots.toml".into(), text.into())]).unwrap()
}

fn eye(shot: Shot) -> ([f64; 3], [f64; 4], Option<f32>) {
    match shot {
        Shot::Eye { at, turn, fov, .. } => (at, turn, fov),
        other => panic!("{other:?} is not an eye"),
    }
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-6)
}

/// A thing that walks along +x a unit a step, facing +x.
fn walker(steps: usize) -> Paths {
    let mut paths = Paths::default();
    let face = frost_core::quat::look(1.0, 0.0, 0.0);
    paths.things.insert("hero".into(), (0..=steps).map(|s| Some(([s as f64, 0.0, 0.0], face))).collect());
    paths
}

#[test]
fn each_key_is_reached_at_its_step_and_the_path_is_smooth_between() {
    let t = track(
        r#"[camera.wide]
keys = [
  { step = 0, at = [0, 10, 30], look = [0, 0, 0], fov = 50 },
  { step = 60, at = [20, 10, 20], fov = 30 },
  { step = 120, at = [30, 4, 0], ease = "linear" },
  { step = 200, at = [30, 4, -20], ease = "cut" },
]"#,
    );
    let (camera, paths) = (&t.cameras[0], Paths::default());
    for (step, at) in [
        (0.0, [0.0, 10.0, 30.0]),
        (60.0, [20.0, 10.0, 20.0]),
        (120.0, [30.0, 4.0, 0.0]),
        (200.0, [30.0, 4.0, -20.0]),
    ] {
        assert!(near(eye(shot(camera, &paths, step, step, LENS)).0, at), "at step {step}");
    }
    assert_eq!(eye(shot(camera, &paths, 60.0, 60.0, LENS)).2, Some(30.0));
    // Held before the first key and after the last; a cut jumps at its step.
    assert!(near(eye(shot(camera, &paths, 500.0, 500.0, LENS)).0, [30.0, 4.0, -20.0]));
    assert!(near(eye(shot(camera, &paths, 199.0, 199.0, LENS)).0, [30.0, 4.0, 0.0]));
    // No jump in place across a smooth key: a step either side moves little.
    let (a, b) =
        (eye(shot(camera, &paths, 59.5, 59.5, LENS)).0, eye(shot(camera, &paths, 60.5, 60.5, LENS)).0);
    let moved = ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    assert!(moved < 0.6, "moved {moved} over a step at a key");
}

#[test]
fn a_look_keeps_the_camera_upright() {
    let t =
        track("[camera.ring]\norbit = { around = [0, 0, 0], radius = 10, height = 8, speed = 90 }\nfov = 40");
    for step in 0..240 {
        let (at, turn, _) = eye(shot(&t.cameras[0], &Paths::default(), 0.0, f64::from(step), LENS));
        let up = frost_core::quat::rotate(turn, [0.0, 1.0, 0.0]);
        let ahead = frost_core::quat::rotate(turn, [0.0, 0.0, -1.0]);
        assert!(up[1] > 0.5, "upright at step {step}");
        // It looks at the middle: the way ahead points from where it is to the origin.
        let to = [-at[0], -at[1], -at[2]];
        let long = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
        assert!(
            ahead.iter().zip(&to).all(|(a, t)| (a - t / long).abs() < 1e-6),
            "looks at the middle at step {step}"
        );
    }
    // At 90 degrees a second it is back where it began after four seconds.
    let start = eye(shot(&t.cameras[0], &Paths::default(), 0.0, 0.0, LENS)).0;
    assert!(near(start, eye(shot(&t.cameras[0], &Paths::default(), 0.0, 240.0, LENS)).0));
}

#[test]
fn a_follow_with_no_lag_sits_behind_its_thing() {
    let t = track("[camera.chase]\nfollow = { of = \"hero\", back = 5, up = 2, side = 0 }");
    let paths = walker(100);
    for p in [0.0, 10.0, 42.5, 100.0] {
        let (at, _, _) = eye(shot(&t.cameras[0], &paths, p, p, LENS));
        assert!(near(at, [p - 5.0, 2.0, 0.0]), "{at:?} at {p}");
    }
    // Smoothed over a second each side, it stays behind a thing at an even speed.
    let lag = track("[camera.chase]\nfollow = { of = \"hero\", back = 5, up = 2, lag = 1 }");
    assert!(near(eye(shot(&lag.cameras[0], &paths, 50.0, 50.0, LENS)).0, [45.0, 2.0, 0.0]));
}

#[test]
fn a_2d_camera_is_a_rectangle_of_the_world() {
    let t = track(
        "[camera.side]\nkeys = [{ step = 0, at = [100, 50], ortho = 90 }, { step = 60, at = [300, 50] }]",
    );
    let flat = Lens { aspect: 2.0, flat: Some(180.0) };
    assert_eq!(shot(&t.cameras[0], &Paths::default(), 0.0, 0.0, flat), Shot::View([10.0, 5.0, 190.0, 95.0]));
    assert_eq!(
        shot(&t.cameras[0], &Paths::default(), 60.0, 60.0, flat),
        Shot::View([210.0, 5.0, 390.0, 95.0])
    );
}
