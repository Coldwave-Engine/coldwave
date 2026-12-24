//! The camera's lens (`Graph::lensed`, `View3::lens`): what is in focus is as it was drawn, to
//! its edge, and none of it is on what is behind it; what is not is spread.
use super::*;

/// A white bar 2 metres ahead, `side` pixels wide each way of the middle, before a grey wall 40
/// metres ahead whose right half is dark, drawn 128 pixels square by `graph`; its grey levels.
fn picture(gfx: &mut Gfx, graph: &Graph, side: f32, lens: Option<[f32; 2]>, frames: usize) -> Vec<u8> {
    changed(gfx, graph, side, &vec![lens; frames])
}

/// The same, a frame for each of `lenses`, the last frame's grey levels.
fn changed(gfx: &mut Gfx, graph: &Graph, side: f32, lenses: &[Option<[f32; 2]>]) -> Vec<u8> {
    // Nothing `taa` kept of a picture before: its targets go with the graph.
    gfx.use_graph(&Graph::implicit()).unwrap();
    gfx.use_graph(graph).unwrap();
    let meshes = [[255, 255, 255, 255], [120, 120, 120, 255], [30, 30, 30, 255]]
        .map(|colour| gfx.mesh(&cube(colour), &Paint::default()).unwrap());
    let slab = |mesh, x, z, size: [f32; 3]| {
        let mut draw = placed(mesh, x, 0.0, z);
        for (axis, size) in size.into_iter().enumerate() {
            draw.rows[axis][axis] = size;
        }
        draw
    };
    // A pixel 2 metres ahead is a 32nd of a metre; the walls meet a quarter of the way right.
    let draws = [
        slab(0, 0.0, -2.005, [side / 16.0, 9.0, 0.01]),
        slab(1, -30.0, -41.0, [100.0, 200.0, 2.0]),
        slab(2, 70.0, -41.0, [100.0, 200.0, 2.0]),
    ];
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [1.0; 3],
        ..View3::default()
    };
    let target = gfx.target(128, 128).unwrap();
    for lens in lenses {
        let view = View3 { lens: *lens, ..view.clone() };
        let camera = Camera::pixels(128.0, 128.0);
        let batch = Batch { meshes: &draws, view, ..Batch::new(Color::rgb(0), camera, &[]) };
        gfx.render(&target, &batch, &[], &meshes);
    }
    let read = gfx.read(&target).unwrap();
    pixels(&read)[64 * 128..65 * 128].iter().map(|p| p[0]).collect()
}

#[test]
fn what_is_in_focus_keeps_its_edge_with_no_halo_and_what_is_behind_is_spread() {
    let Some(mut gfx) = gfx("what_is_in_focus_keeps_its_edge_with_no_halo_and_what_is_behind_is_spread")
    else {
        return;
    };
    let plain = Graph::implicit_3d();
    for samples in [1, 4] {
        let mut graph = plain.clone();
        graph.raster.samples = samples;
        let sharp = picture(&mut gfx, &graph, 10.0, None, 1);
        let lensed = graph.clone().lensed();
        assert_eq!(picture(&mut gfx, &lensed, 10.0, None, 1), sharp, "no lens: as it was");
        // A blur 10 pixels across, very far: the wall's is 9.5.
        let row = picture(&mut gfx, &lensed, 10.0, Some([2.0, 10.0 / 128.0]), 1);
        assert_eq!(row[54..74], sharp[54..74], "the bar, to its last pixel");
        for at in (20..54).chain(74..76) {
            assert!(row[at].abs_diff(120) <= 1, "white round the bar at {at}: {row:?}");
        }
        // The walls meet at 64 + 64 * 20 / 40.
        assert_eq!(sharp[95..97], [120, 30]);
        assert!(row[92..100].windows(2).all(|pair| pair[0] > pair[1]), "spread: {row:?}");
        assert!(row[92] > 100 && row[99] < 70, "{row:?}");
    }
}

#[test]
fn what_is_before_the_focus_is_spread_over_what_is_in_it() {
    let Some(mut gfx) = gfx("what_is_before_the_focus_is_spread_over_what_is_in_it") else { return };
    let graph = Graph::implicit_3d().lensed();
    // In focus at the wall: 40 metres is 20 times the bar's 2, so a small blur is a wide one
    // there, held to 0.03 of the height: 3.8 pixels each way.
    let row = picture(&mut gfx, &graph, 10.0, Some([40.0, 0.01]), 1);
    assert_eq!(row[95..97], [120, 30], "the wall is sharp");
    assert!(row[52] > 130 && row[52] < 245, "the bar's light past its edge: {row:?}");
    assert!(row[55] < 250 && row[64] > 250, "{row:?}");
    assert!(row[48].abs_diff(120) <= 1, "{row:?}");
    assert!(
        row[48..64].windows(2).all(|pair| pair[1].abs_diff(pair[0]) < 45),
        "and no step at its edge: {row:?}"
    );
}

/// Under `taa` a hair a third of a pixel wide in focus stays the faint line it was over a
/// background that is blurred, and a view that stands still settles.
#[test]
fn a_hair_thinner_than_a_pixel_stays_over_a_blurred_wall_and_does_not_tremble() {
    let Some(mut gfx) = gfx("a_hair_thinner_than_a_pixel_stays_over_a_blurred_wall_and_does_not_tremble")
    else {
        return;
    };
    let graph = Graph::implicit_3d().steadied(1.0);
    let lens = Some([2.0, 10.0 / 128.0]);
    let most = |row: &[u8]| *row[60..68].iter().max().unwrap();
    let sharp = most(&picture(&mut gfx, &graph, 1.0 / 6.0, None, 40));
    let lensed = graph.lensed();
    let (before, after) =
        (picture(&mut gfx, &lensed, 1.0 / 6.0, lens, 39), picture(&mut gfx, &lensed, 1.0 / 6.0, lens, 40));
    assert!(sharp > 135, "a line in the picture without a lens: {sharp}");
    assert!(most(&after).abs_diff(sharp) <= 12, "{} with, {sharp} without: {after:?}", most(&after));
    let moved = before.iter().zip(&after).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(moved < 8, "a still view moves {moved} levels a frame");
}

/// The subject changes with the eye still: nothing of the sharp picture stays in the blurred one.
#[test]
fn a_lens_that_jumps_to_another_focus_leaves_no_line_of_what_was_sharp() {
    let Some(mut gfx) = gfx("a_lens_that_jumps_to_another_focus_leaves_no_line_of_what_was_sharp") else {
        return;
    };
    let graph = Graph::implicit_3d().steadied(1.0).lensed();
    let (near, far) = (Some([2.0, 0.03]), Some([40.0, 0.03]));
    let mut lenses = vec![near; 30];
    lenses.push(far);
    let jumped = changed(&mut gfx, &graph, 1.0, &lenses);
    let alone = changed(&mut gfx, &graph, 1.0, &[far]);
    let most = jumped.iter().zip(&alone).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(most <= 12, "{most} levels from the picture alone: {jumped:?} {alone:?}");
}
