use super::*;
use crate::graph::Graph;

/// The clip of an eye at `eye` looking down -z with perspective, depth reversed (1 near):
/// 90 degrees up and across, near 0.1.
fn looking(eye: [f32; 3]) -> [f32; 16] {
    let near = 0.1;
    #[rustfmt::skip]
    let clip = [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 0.0, -1.0,
        -eye[0], -eye[1], near, eye[2],
    ];
    clip
}

/// Where `clip` puts the world point `p`, and how far ahead it is (its `w`).
fn seen(clip: &[f32; 16], p: [f32; 3]) -> ([f32; 2], f32) {
    let row = |r: usize| clip[r] * p[0] + clip[4 + r] * p[1] + clip[8 + r] * p[2] + clip[12 + r];
    ([row(0) / row(3), row(1) / row(3)], row(3))
}

#[test]
fn the_jitter_goes_round_eight_places_inside_a_pixel_none_twice() {
    let places: Vec<[f32; 2]> = (0..PLACES).map(jitter).collect();
    for (at, place) in places.iter().enumerate() {
        assert!(place.iter().all(|v| (-0.5..0.5).contains(v)), "{place:?}");
        assert!(!places[..at].contains(place), "{place:?} twice");
    }
    assert_eq!(jitter(PLACES), places[0], "round again");
    // On average in the middle of the pixel, within a sixteenth.
    let mean = places.iter().fold([0.0; 2], |sum, p| [sum[0] + p[0], sum[1] + p[1]]);
    assert!(mean.iter().all(|m| (m / PLACES as f32).abs() < 1.0 / 16.0), "{mean:?}");
}

#[test]
fn a_moved_clip_puts_every_point_the_same_way_aside_near_or_far() {
    let clip = looking([0.0, 1.0, 5.0]);
    let mut aside = clip;
    moved(&mut aside, [0.01, -0.02]);
    for p in [[0.3, 1.2, 4.0], [-2.0, 0.0, -30.0]] {
        let (was, _) = seen(&clip, p);
        let (now, _) = seen(&aside, p);
        assert!((now[0] - was[0] - 0.01).abs() < 1e-5 && (now[1] - was[1] + 0.02).abs() < 1e-5, "{p:?}");
    }
}

#[test]
fn the_reprojection_finds_where_a_surface_was_from_where_it_is_and_how_far() {
    let now = looking([0.0, 1.0, 5.0]);
    let before = looking([0.4, 1.1, 5.5]);
    let matrix = reprojection(&now, &before, [0.0, 1.0, 5.0]).unwrap();
    for p in [[0.3, 1.2, 4.0], [-2.0, 0.0, -30.0], [1.0, 2.0, 0.0]] {
        let (place, w) = seen(&now, p);
        let (expected, ahead) = seen(&before, p);
        let v = [place[0] * w, place[1] * w, w, 1.0];
        let row = |r: usize| (0..4).map(|c| matrix[c * 4 + r] * v[c]).sum::<f32>();
        let found = [row(0) / row(3), row(1) / row(3)];
        assert!((found[0] - expected[0]).abs() < 1e-4 && (found[1] - expected[1]).abs() < 1e-4, "{p:?}");
        assert!((row(3) - ahead).abs() < 1e-3 * ahead, "its distance then: {p:?}");
    }
    // A lens of no size sees nothing.
    assert_eq!(reprojection(&[0.0; 16], &before, [0.0; 3]), None);
}

#[test]
fn a_steadied_graph_compiles_with_taa_after_the_meshes_whatever_it_drew_into() {
    let names = |graph: &Graph| graph.passes.iter().map(|pass| pass.name.clone()).collect::<Vec<_>>();
    // The engine's 3D graph: the meshes into the frame, so through a scene and a copy.
    let plain = Graph::implicit_3d().steadied(1.0);
    assert_eq!(names(&plain), ["taa_seen", "meshes", "taa", "taa_shown", "layers"]);
    plain.compile().unwrap();
    // Its distance drawn into the meshes' own depth, which they then test; with four
    // samples, into one of its own.
    assert_eq!(plain.passes[0].depth, plain.passes[1].depth);
    let mut sampled = Graph::implicit_3d();
    sampled.raster.samples = 4;
    let sampled = sampled.steadied(1.0);
    assert_eq!(sampled.passes[0].depth.as_deref(), Some("taa_depth"));
    sampled.compile().unwrap();
    // With ambient occlusion its distance is read, and none drawn again.
    let occluded = Graph::implicit_sky().occluded(1.0, 1.0).steadied(1.0);
    assert!(!names(&occluded).contains(&"taa_seen".to_owned()), "{:?}", names(&occluded));
    let taa = occluded.passes.iter().find(|pass| pass.name == "taa").unwrap();
    assert_eq!(taa.read, ["taa_scene", "ao_distance"]);
    occluded.compile().unwrap();
    // A bloom's graph: `taa` before the bloom, which reads it in the scene's place.
    let bloomed = Graph::implicit_3d().bloomed(0.8, 1.0, false).steadied(0.5);
    let bright = bloomed.passes.iter().find(|pass| pass.name == "bright").unwrap();
    assert_eq!(bright.read, ["taa_steady"]);
    bloomed.compile().unwrap();
    // A 2D graph is as it was.
    assert_eq!(Graph::implicit().steadied(1.0), Graph::implicit());
}

#[test]
fn taa_into_the_frame_is_refused_for_it_cannot_be_kept() {
    let mut graph = Graph::implicit_3d().steadied(1.0);
    let at = graph.passes.iter().position(|pass| pass.name == "taa").unwrap();
    graph.passes[at].into = FRAME.to_owned();
    graph.passes.retain(|pass| pass.name != "taa_shown");
    let said = graph.compile().unwrap_err().to_string();
    assert!(said.contains("runs `taa` into `frame`"), "{said}");
}

#[test]
fn a_camera_that_moves_is_followed_and_one_that_jumps_is_a_cut() {
    let now = looking([0.0, 1.0, 5.0]);
    let near = reprojection(&now, &looking([0.05, 1.0, 5.1]), [0.0, 1.0, 5.0]).unwrap();
    assert!(!cut(&near), "a twentieth of a metre aside");
    let far = reprojection(&now, &looking([3.0, 1.0, 5.0]), [0.0, 1.0, 5.0]).unwrap();
    assert!(cut(&far), "three metres in a frame");
    let behind = reprojection(&now, &looking([0.0, 1.0, 3.5]), [0.0, 1.0, 5.0]).unwrap();
    assert!(cut(&behind), "the eye past the point");
}

/// A graph runs `taa` once at most: the runner keeps one picture, for one.
#[test]
fn a_graph_steadies_its_meshes_once() {
    let once = Graph::implicit_3d().steadied(1.0);
    let mut twice = once.clone();
    let taa = twice.passes.iter().find(|pass| steadies(&pass.work)).cloned().unwrap();
    twice.passes.push(PassSpec { name: "again".to_owned(), ..taa });
    assert!(once.compile().is_ok());
    assert!(twice.compile().unwrap_err().to_string().contains("runs `taa` a second time"));
}

/// In a graph with `taa` every distance pass writes each surface's motion beside its target
/// (`run/steady.rs`), which the frame has no room for: one into `frame` is refused, and the
/// same pass into a target compiles.
#[test]
fn a_distance_pass_into_the_frame_beside_taa_is_refused_for_its_motion_has_no_place() {
    let mut graph = Graph::implicit_3d().steadied(1.0);
    let seen = graph.passes.iter().find(|pass| pass.work == Work::Distance).cloned().unwrap();
    graph.passes.push(PassSpec {
        name: "shown_distance".to_owned(),
        into: FRAME.to_owned(),
        depth: None,
        ..seen
    });
    let said = graph.compile().unwrap_err().to_string();
    assert!(said.contains("draws distance into `frame`"), "{said}");
    let at = graph.passes.len() - 1;
    graph.passes[at].into = "taa_steady".to_owned();
    graph.compile().unwrap();
}
