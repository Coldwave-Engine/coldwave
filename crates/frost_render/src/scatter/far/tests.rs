use super::*;
use crate::lods::Model;

/// A model `side` metres wide from `low` to `high`, and what its far places are made of.
fn shape(low: f32, high: f32) -> (Model, Shape) {
    let (low, high) = ([-1.0, low, -1.0], [1.0, high, 1.0]);
    let kind = impostor::Kind { low, high, reach: 6.0, frames: 8, alpha: 255 };
    (Model::of([(0, 1); 3], low, high), Shape { kind, card: [0.5; 5], look: crate::Look::default() })
}

/// A view from `eye` looking along -z, 90 degrees tall, square.
fn view(eye: [f32; 3]) -> View3 {
    // x, y as they are over -z; w = -z.
    let clip = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, -eye[0], -eye[1], 0.1, eye[2]];
    View3 { clip, eye, ..View3::default() }
}

/// Rows leaning by `lean` toward the way `way`, `scale` times as large, at `at`.
fn stood(lean: f32, way: f32, scale: f32, at: [f32; 3]) -> [[f32; 4]; 3] {
    let (x, z, w) = ((lean / 2.0).sin() * way.cos(), (lean / 2.0).sin() * way.sin(), (lean / 2.0).cos());
    crate::scatter::rows_of(&frost_assets::scatter::Placed { at, turn: [x, 0.0, z, w], scale: [scale; 3] })
}

/// Where the device finds the middle of a place's box.
fn middle(data: &MeshData) -> [f32; 3] {
    std::array::from_fn(|a| data.positions[0][a] + data.tangents[0][a])
}

/// How large the device finds a place from its square's corner, one where it changes, as
/// `impostor.wgsl` does: by its longest side, over how far ahead its middle is.
fn found(data: &MeshData, ahead: f32, view: &View3) -> f32 {
    let (middle, long) = (middle(data), data.uv2s[0][1]);
    let depth: f32 = (0..3).map(|a| view.clip[a * 4 + 3] * middle[a]).sum::<f32>() + view.clip[15];
    long * ahead / depth
}

/// The processor leaves a place out as a model by the matrix it stands by, the device draws
/// it as a square by what its corners say. Whatever way it leans and however far off it is,
/// a kind whose size is just between what the two find has it drawn by one of them at least,
/// once the eye rests and the band has closed.
#[test]
fn a_place_at_the_size_it_changes_at_is_never_drawn_by_neither() {
    let (model, shape) = shape(-0.4, 9.6);
    let view = view([0.0, 30.0, 0.0]);
    let band = crate::far::band(0.0);
    for step in 0..2_000u32 {
        // Leaning up to a radian any way, off to a side, 20 to 420 metres off.
        let n = |k: u32| (step * 7_919 + k * 40_503) as f32 % 65_521.0 / 65_521.0;
        let at = [n(4) * 100.0 - 50.0, 0.0, -20.0 - 400.0 * n(5)];
        let rows = stood(n(1), n(2) * 6.3, 0.5 + n(3) * 2.0, at);
        let mut data = MeshData::default();
        impostor::square(&shape.kind, &rows, &mut data);
        let here = model.share(&rows, middle(&data), &view.clip);
        let there = found(&data, ahead(1.0, &view), &view);
        assert!((here - there).abs() < here * band / 10.0, "{rows:?}: {here} here, {there} there");
        for size in [here, there, (here + there) / 2.0, here * (1.0 - band), here * (1.0 + band)] {
            let asked = impostor::Asked { ahead: ahead(size, &view), band, door: false, far: [0.0; 2] };
            let square = found(&data, asked.ahead, &view) < 1.0 + band;
            assert!(square || asked.model(here / size) == Some(0.0), "{rows:?}, {size}");
        }
    }
}

/// While the eye moves a place in the band is both, its model through the door's other part; once it
/// rests both are whole in what is left of the band, and out of it a place is ever one of them.
#[test]
fn a_place_shares_the_door_with_its_square_only_while_the_eye_moves() {
    let asked = |band: f32, door: bool| impostor::Asked { ahead: 1.0, band, door, far: [0.0; 2] };
    let (moves, rests) = (asked(crate::far::band(0.25), true), asked(crate::far::band(0.0), false));
    let half = Some(impostor::GRAIN + 0.5);
    assert_eq!([0.5, 0.75, 1.0, 1.25].map(|size| moves.model(size)), [None, None, half, Some(0.0)]);
    assert_eq!([0.75, 0.99, 1.0, 1.01].map(|size| rests.model(size)), [None, None, Some(0.0), Some(0.0)]);
    assert_eq!((moves.said().1[2], rests.said().1[2]), (1.0, 0.0), "the device is told");
}

#[test]
fn a_ball_is_all_past_only_when_no_place_in_it_could_be_nearer() {
    let (model, _) = shape(0.0, 10.0);
    let view = view([0.0; 3]);
    // Every place of a ball is tried against the bound: none it calls far is not.
    for (middle, reach) in
        [([0.0, 0.0, -400.0], 50.0), ([300.0, 20.0, -500.0], 120.0), ([0.0, 0.0, -30.0], 40.0)]
    {
        for under in [0.02, 0.05, 0.2] {
            let all = all_past((middle, reach), 20.0, ahead(under, &view), &view);
            let mut most = 0.0f32;
            for step in 0..512 {
                let n = step as f32;
                let way = [
                    (n * 0.7).sin() * (n * 0.13).cos(),
                    (n * 0.13).sin(),
                    (n * 0.7).cos() * (n * 0.13).cos(),
                ];
                let at: [f32; 3] = std::array::from_fn(|a| middle[a] + way[a] * reach);
                let rows = stood(0.0, 0.0, 2.0, at);
                most = most.max(model.share(&rows, [at[0], at[1] + 10.0, at[2]], &view.clip));
            }
            assert!(!all || most < under, "{middle:?} {reach} {under}: {most}");
        }
    }
    // And a far ball of small places is; one that reaches behind the eye is not.
    assert!(all_past(([0.0, 0.0, -2000.0], 50.0), 20.0, ahead(0.05, &view), &view));
    assert!(!all_past(([0.0, 0.0, -30.0], 40.0), 20.0, ahead(0.05, &view), &view));
}

/// A block is as many draws as its places need, each no more than a device can hold.
#[test]
fn a_block_of_more_places_than_a_draw_holds_is_more_draws() {
    let rows: Vec<_> = (0..MANY + 3).map(|n| stood(0.0, 0.0, 1.0, [(n % 100) as f32, 0.0, 0.0])).collect();
    let (_, shape) = shape(0.0, 1.0);
    let (far, parts) = Far::of((&shape, 0.05), (&rows, 16.0, true), "f#far0".to_owned());
    // Of each block its squares, then its cards, and two corners more for its box.
    let corners: Vec<usize> = parts.iter().map(|(mesh, _)| mesh.positions.len() - 2).collect();
    assert_eq!((far.blocks.len(), corners), (2, vec![MANY * 4, MANY * 10, 3 * 4, 3 * 10]));
}

/// Toward its kind's end a place shrinks to where it stands, which stays to the bit: a
/// material's `chance(origin)` is the same all the way.
#[test]
fn a_place_shrinks_into_the_ground_where_it_stands() {
    let rows = stood(0.3, 1.0, 2.0, [5.0, 1.0, -3.0]);
    let small = shrunk(rows, 0.25);
    assert_eq!(small.map(|row| row[3]), [5.0, 1.0, -3.0]);
    assert!((0..3).all(|row| (0..3).all(|column| small[row][column] == rows[row][column] * 0.25)));
}
