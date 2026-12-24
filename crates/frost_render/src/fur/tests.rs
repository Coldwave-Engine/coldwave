//! A model's coat, worked out with no graphics device: where hair grows, how long, which way
//! it lies and in what order it is drawn.

use super::coat::{Coat, Comb, PIECES, ROWS};
use super::{CoatOf, Growing};
use crate::meshes::{Look, Parts};
use frost_gfx::MeshData;

/// A coat grown in one go.
fn grow(body: &Parts, (count, length): (usize, f32), comb: Option<Comb>) -> Option<Coat> {
    let of = CoatOf { file: String::new(), comb: String::new(), density: 1.0, length };
    let comb = comb.map(|(wide, high, pixels)| (wide, high, pixels.to_vec(), None));
    Growing::new(of, count, std::sync::Arc::new(body.clone()), comb).on(None).unwrap()
}

/// A sheet two units square facing +y, `side` squares a side, u along +x and v along +z, bent
/// by joint 0 where x < 0 and by joint 1 past it.
fn sheet(side: usize) -> MeshData {
    let mut data = MeshData::default();
    for (row, column) in (0..=side).flat_map(|row| (0..=side).map(move |column| (row, column))) {
        let [u, v] = [column, row].map(|n| n as f32 / side as f32);
        data.positions.push([u * 2.0 - 1.0, 0.0, v * 2.0 - 1.0]);
        data.normals.push([0.0, 1.0, 0.0]);
        data.uvs.push([u, v]);
        data.joints.push([u32::from(u >= 0.5), 0, 0, 0]);
        data.weights.push([1.0, 0.0, 0.0, 0.0]);
    }
    for (row, column) in (0..side).flat_map(|row| (0..side).map(move |column| (row, column))) {
        let at = (row * (side + 1) + column) as u32;
        let below = at + side as u32 + 1;
        data.indices.extend([at, below, at + 1, at + 1, below, below + 1]);
    }
    data
}

fn pictured() -> Look {
    Look { base: Some("coat.png".into()), ..Look::default() }
}

/// A way the coat packed in one number, as the shader takes it back.
fn unpacked(code: f32) -> [f32; 3] {
    let word = code as u32;
    let [x, y] = [word & 4095, word >> 12].map(|n| n as f32 / 4095.0 * 2.0 - 1.0);
    let z = 1.0 - x.abs() - y.abs();
    let fold = (-z).max(0.0);
    let [x, y] = [x, y].map(|n| if n >= 0.0 { n - fold } else { n + fold });
    let long = (x * x + y * y + z * z).sqrt();
    [x / long, y / long, z / long]
}

/// The roots of the tufts of one of a coat's meshes, in the order they are drawn.
fn rooted(data: &MeshData) -> Vec<[f32; 3]> {
    data.positions.iter().zip(&data.uv2s).filter(|(_, own)| own[0] == -1.0).map(|(at, _)| *at).collect()
}

/// Every tuft's root, by the pieces of a coat's first level.
fn roots(coat: &Coat) -> Vec<[f32; 3]> {
    coat.parts[..PIECES].iter().flat_map(|(data, _)| rooted(data)).collect()
}

/// A comb of two pixels beside each other, the left half's and the right's.
fn halves(left: [u8; 4], right: [u8; 4]) -> Vec<u8> {
    [left, right].concat()
}

#[test]
fn a_coat_has_the_tufts_asked_for_and_the_first_of_them_cover_the_body_too() {
    let body: Parts = vec![(sheet(8), pictured())];
    let coat = grow(&body, (4000, 0.1), None).unwrap();
    assert_eq!(coat.count, 4000);
    assert_eq!(coat.parts.len(), ROWS.len() * PIECES);
    assert_eq!(roots(&coat).len(), 4000);
    // Of the third level, a sixteenth of them, some in each of 64 squares: none bare, none
    // with three times its share.
    let mut squares = [0; 64];
    for at in coat.parts[2 * PIECES..].iter().flat_map(|(data, _)| rooted(data)) {
        let [x, _, z] = at.map(|n| (((n + 1.0) * 4.0) as usize).min(7));
        squares[z * 8 + x] += 1;
    }
    assert_eq!(squares.iter().sum::<i32>(), 250);
    assert!(squares.iter().all(|n| (1..12).contains(n)), "{squares:?}");
}

#[test]
fn a_comb_says_where_hair_grows_and_a_plain_coloured_part_has_none() {
    // Long and thick on the left; none on the right, thick 0.
    let comb = halves([255, 128, 255, 255], [255, 128, 255, 0]);
    let mut pad = sheet(2);
    pad.positions.iter_mut().for_each(|at| at[1] = 1.0);
    let body: Parts = vec![(sheet(8), pictured()), (pad, Look::default())];
    let coat = grow(&body, (2000, 0.1), Some((2, 1, &comb))).unwrap();
    let roots = roots(&coat);
    assert!(roots.iter().all(|at| at[0] <= 0.0 && at[1] == 0.0), "hair where the comb has none");
    // No comb says where, and it grows on both.
    let both = grow(&body, (2000, 0.1), None).unwrap();
    assert!(both.parts.iter().any(|(data, _)| data.positions.iter().any(|at| at[1] == 1.0)));
    // A comb with no hair anywhere is no coat.
    let bald = halves([128, 128, 0, 255], [128, 128, 0, 255]);
    assert!(grow(&body, (2000, 0.1), Some((2, 1, &bald))).is_none());
}

#[test]
fn hair_shortens_toward_bare_skin_and_does_not_reach_it() {
    // Long on the left and combed at the bare right half.
    let comb = halves([255, 128, 255, 255], [128, 128, 0, 0]);
    let length = 0.4;
    let coat = grow(&vec![(sheet(8), pictured())], (4000, length), Some((2, 1, &comb))).unwrap();
    let data = &coat.parts[0].0;
    let long = |c: &[u8; 4]| f32::from(c[3]) / 255.0 * length;
    let hairs: Vec<(f32, f32)> =
        data.positions.iter().zip(&data.colors).map(|(at, c)| (at[0], long(c))).collect();
    assert!(hairs.iter().all(|(x, long)| x + 0.7 * long < 0.03), "hair over bare skin");
    assert!(hairs.iter().filter(|(x, _)| *x < -0.35).all(|(_, long)| *long > 0.39), "short far from it");
}

#[test]
fn hair_lies_as_combed_and_what_it_lies_over_is_drawn_first() {
    // Red is along +u, which is +x here; green up v, which is -z.
    for (pixel, way) in [
        ([255, 128, 255, 255], [1.0, 0.0]),
        ([1, 128, 255, 255], [-1.0, 0.0]),
        ([128, 255, 255, 255], [0.0, -1.0]),
    ] {
        let comb = halves(pixel, pixel);
        let coat = grow(&vec![(sheet(8), pictured())], (2000, 0.1), Some((2, 1, &comb))).unwrap();
        let data = &coat.parts[0].0;
        let mean =
            data.tangents.iter().map(|t| unpacked(t[0])).map(|t| t[0] * way[0] + t[2] * way[1]).sum::<f32>();
        assert!(mean / data.tangents.len() as f32 > 0.8, "{way:?}");
        // The sheet is two units a side and its picture once across: a step along the hair and
        // one across it move the uv by half a step each.
        let moves =
            data.normals.iter().zip(&data.tangents).map(|(n, t)| [n[1].hypot(n[2]), t[1].hypot(t[2])]);
        assert!(moves.flatten().all(|n| (n - 0.5).abs() < 0.001));
        assert!(data.normals.iter().all(|n| unpacked(n[0])[1] > 0.999), "it faces up");
        // The first tenth drawn is where the hair points, the last where it comes from.
        let along: Vec<f32> = rooted(data).iter().map(|at| at[0] * way[0] + at[2] * way[1]).collect();
        let tenth = |part: &[f32]| part.iter().sum::<f32>() / part.len() as f32;
        assert!(tenth(&along[..50]) > 0.7 && tenth(&along[450..]) < -0.7, "{way:?}");
    }
}

#[test]
fn hair_is_bent_by_the_skin_it_lies_over_and_not_by_its_root_s_alone() {
    let comb = halves([255, 128, 255, 255], [255, 128, 255, 255]);
    let coat = grow(&vec![(sheet(16), pictured())], (8000, 0.6), Some((2, 1, &comb))).unwrap();
    let data = &coat.parts[0].0;
    // A tuft of long hair is eight corners; one rooted a little before the bend, combed over
    // it, is moved by joint 0 at its root and by joint 1 at its tip.
    let over = data.positions.as_chunks::<8>().0.iter().zip(data.joints.as_chunks::<8>().0);
    let over: Vec<_> = over.filter(|(at, _)| (-0.3..-0.2).contains(&at[0][0])).collect();
    assert!(over.len() > 20);
    assert!(over.iter().all(|(_, joints)| joints[0][0] == 0 && joints[7][0] == 1));
}

#[test]
fn a_coat_is_the_same_each_time() {
    let body: Parts = vec![(sheet(8), pictured())];
    let [a, b] = [0, 1].map(|_| grow(&body, (3000, 0.1), None).unwrap());
    assert_eq!(a.parts, b.parts);
}

#[test]
fn a_coat_grown_a_piece_a_frame_is_the_one_grown_in_one_go() {
    let of = CoatOf { file: String::new(), comb: String::new(), density: 1.0, length: 0.1 };
    let body: Parts = vec![(sheet(8), pictured())];
    let comb = || Some((2, 1, halves([200, 90, 255, 255], [90, 200, 100, 255]), None));
    let mut growing = Growing::new(of, 3000, std::sync::Arc::new(body.clone()), comb());
    // A frame whose time is up as it begins does the least there is.
    let mut frames = 1;
    let coat = loop {
        if let Some(coat) = growing.on(Some(std::time::Instant::now())) {
            break coat.unwrap();
        }
        frames += 1;
    };
    assert!(frames > 300, "{frames} pieces");
    let pixels = comb().unwrap().2;
    assert_eq!(coat.parts, grow(&body, (3000, 0.1), Some((2, 1, &pixels))).unwrap().parts);
}

#[test]
fn a_small_coat_leaves_the_distance_pass_by_steps_too_small_to_see() {
    let shown = |pixels| super::far_seen(pixels, false);
    assert_eq!((shown(20.0), shown(50.0), shown(70.0), shown(200.0)), (0.0, 0.0, 1.0, 1.0));
    assert!((51..70).all(|at| (shown(at as f32) - shown(at as f32 - 1.0) - 0.05).abs() < 1e-5));
    // A lens blurs the ends of hair the pass leaves out, so there a coat stays far longer.
    let lensed = |pixels| super::far_seen(pixels, true);
    assert_eq!((lensed(10.0), lensed(12.0), lensed(14.0), lensed(50.0)), (0.0, 0.5, 1.0, 1.0));
}

/// A program's first frame has every coat, for it is seen; one under a splash waits for none,
/// and the frames the splash covers grow it, to the same coat.
#[test]
fn a_first_frame_under_a_splash_waits_for_no_coat() {
    use frost_core::{Space, Value, World};
    let grown = |covered: bool| {
        let mut world = World::new();
        let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
        world.declare(frost_core::fur_schema()).unwrap();
        renderer.set_model("cat", vec![(sheet(8), pictured())]);
        let thing = world.spawn();
        for part in ["Mesh", "Fur"] {
            let part = world.component(part).unwrap();
            world.insert(thing, part).unwrap();
        }
        let mesh = world.component("Mesh").unwrap();
        world.set(thing, mesh, "file", Value::Str("cat".to_owned())).unwrap();
        renderer.cover(covered);
        renderer.grow_in_pieces(true);
        let coat = |renderer: &crate::Renderer| renderer.shared_model(&super::name("cat", ""));
        renderer.grow_fur(&world);
        let first = coat(&renderer).is_some();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while coat(&renderer).is_none() {
            assert!(std::time::Instant::now() < until, "the coat never came");
            renderer.grow_fur(&world);
        }
        (first, coat(&renderer).unwrap())
    };
    let ((seen, whole), (covered, later)) = (grown(false), grown(true));
    assert!(seen && !covered, "a coat of {} meshes took no more than a frame's piece", later.len());
    assert_eq!(whole, later);
}
