use super::*;
use crate::meshes::Materials;

#[test]
fn a_place_s_matrix_is_its_turn_times_its_size_where_it_stands() {
    // A quarter turn about up, twice as tall.
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let place = frost_assets::scatter::Placed {
        at: [1.0, 2.0, 3.0],
        turn: [0.0, half, 0.0, half],
        scale: [1.0, 2.0, 1.0],
    };
    let rows = rows_of(&place);
    // Its own x goes to -z, its y up twice as long.
    let x = [rows[0][0], rows[1][0], rows[2][0]];
    let y = [rows[0][1], rows[1][1], rows[2][1]];
    assert!(distance(x, [0.0, 0.0, -1.0]) < 1e-6 && distance(y, [0.0, 2.0, 0.0]) < 1e-6);
    assert_eq!([rows[0][3], rows[1][3], rows[2][3]], [1.0, 2.0, 3.0]);
}

#[test]
fn a_draw_s_number_says_whether_it_casts_and_no_other_number_is_taken_for_one() {
    assert!(casts(number(41, true)) && !casts(number(41, false)));
    assert_ne!(number(41, true), number(42, true));
    assert!(casts(1) && casts(0x4000_0001) && casts(0x8000_0001), "a part, a tile, a speck");
}

#[test]
fn a_swaying_place_leans_along_the_wind_by_its_height_and_its_root_stays() {
    // A place twice as large, turned a quarter about up, at (5, 1, -3).
    let rows = [[0.0, 0.0, 2.0, 5.0], [0.0, 2.0, 0.0, 1.0], [-2.0, 0.0, 0.0, -3.0]];
    let wind = frost_core::Wind::of(90.0, 5.0, 0.0);
    assert_eq!(swayed(rows, 0.0, (&wind, 1.0)), rows, "a kind that does not sway");
    assert_eq!(swayed(rows, 1.0, (&frost_core::Wind::default(), 1.0)), rows, "no wind");
    let leaned = swayed(rows, 1.0, (&wind, 1.0));
    let place = |r: &[[f32; 4]; 3], p: [f32; 3]| -> [f32; 3] {
        std::array::from_fn(|row| r[row][0] * p[0] + r[row][1] * p[1] + r[row][2] * p[2] + r[row][3])
    };
    assert_eq!(place(&leaned, [0.0; 3]), place(&rows, [0.0; 3]), "its root stays");
    // Half a metre of its own up is a metre high: pushed toward -x, some centimetres.
    let (top, was) = (place(&leaned, [0.0, 0.5, 0.0]), place(&rows, [0.0, 0.5, 0.0]));
    let pushed = was[0] - top[0];
    assert!((0.02..0.1).contains(&pushed) && top[1] == was[1] && top[2] == was[2], "{top:?} {was:?}");
    assert!(place(&leaned, [0.0, 1.0, 0.0])[0] < top[0], "twice as high, twice as far");
}

/// A world whose one thing draws the scatter "s": one kind, the model "tree", at `places`.
fn strewn(places: &[[f32; 3]], cast: bool, far: [f32; 2]) -> (World, ComponentId, Vec<(String, Strewn)>) {
    let mut world = World::new();
    let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
    let scatter = world.declare(schema()).unwrap();
    let thing = world.spawn();
    world.insert(thing, transform).unwrap();
    world.insert(thing, scatter).unwrap();
    world.set(thing, scatter, "file", Value::Str("s".to_owned())).unwrap();
    let placed = places
        .iter()
        .map(|at| frost_assets::scatter::Placed { at: *at, turn: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] })
        .collect();
    let kind = frost_assets::scatter::Kind {
        model: "tree".to_owned(),
        far,
        cast,
        tint: 0xff_ffff,
        sway: 0.0,
        material: "blown".to_owned(),
        p: [0.0; 4],
        impostor: None,
        writes_depth: false,
        dropped: [0; 4],
        placed,
        grown: None,
    };
    let table = frost_assets::Scatter { cell: 16.0, kinds: vec![kind], cover: Default::default() };
    (world, scatter, vec![("s".to_owned(), Strewn::of(&table, "", None))])
}

/// A tree two metres tall: one mesh at level 0, two at level 1, one at level 2.
fn tree() -> [crate::lods::Model; 1] {
    [crate::lods::Model::of([(0, 1), (1, 2), (3, 1)], [-0.5, 0.0, -0.5], [0.5, 2.0, 0.5])]
}

/// The picture's view from `at`, looking along -z.
fn looking(at: [f64; 3]) -> View3 {
    let place = frost_core::Place { at, ..frost_core::Place::ORIGIN };
    let clip = Mat4::seen(&place, Mat4::lens(50.0, 1.0, 0.1, 0.0)).0;
    View3 { clip, eye: at.map(|n| n as f32), ..View3::default() }
}

/// Each draw of the scatter in `view`: its mesh, where it stands along z, its door and
/// its number.
fn drawn(
    found: &(World, ComponentId, Vec<(String, Strewn)>),
    view: &View3,
    models: &[crate::lods::Model],
) -> Vec<(u32, f32, f32, u32)> {
    mapped(found, view, models, false).0
}

/// A frame's draws (mesh, where along z, door, number) and the passes kept of them.
type Told = (Vec<(u32, f32, f32, u32)>, Vec<((u32, u32), u32)>);

/// The same, and each draw's passes that are not every one (`[lods] shadows` when `on`).
fn mapped(
    found: &(World, ComponentId, Vec<(String, Strewn)>),
    view: &View3,
    models: &[crate::lods::Model],
    on: bool,
) -> Told {
    blown(found, view, models, on, 0.0)
}

/// The same, the kind's material moving a point as far as `moves`.
fn blown(
    found: &(World, ComponentId, Vec<(String, Strewn)>),
    view: &View3,
    models: &[crate::lods::Model],
    on: bool,
    moves: f32,
) -> Told {
    followed(found, view, (models, on, moves), &mut pace::Pace::default())
}

/// The same, in a picture that follows the last of `pace` when it says so, else in a still.
fn followed(
    (world, scatter, strewn): &(World, ComponentId, Vec<(String, Strewn)>),
    view: &View3,
    (models, on, moves): (&[crate::lods::Model], bool, f32),
    pace: &mut pace::Pace,
) -> Told {
    let materials = Materials { names: &["blown".to_owned()], moves: &[moves], worn: &[] };
    let (mut draws, mut numbers, mut mapped) = (Vec::new(), Vec::new(), Mapped { on, passes: Vec::new() });
    let turn = pace.turn(view.clip, 0.0);
    scatter_draws(
        &world.eyes(frost_core::PlayerId(0)),
        (*scatter, strewn, &|_| false),
        &|_| Some((0, 1)),
        &|entity| world.own_place(entity),
        (view, 0.0, models, ([0.25, 0.08], 0.1), materials),
        (&turn, &mut pace.places),
        (&mut draws, &mut numbers, &mut mapped),
    );
    let draws =
        draws.iter().zip(numbers).map(|((_, _, draw), n)| (draw.mesh, draw.rows[2][3], draw.dither, n));
    (draws.collect(), mapped.passes)
}

/// With `[lods] shadows` each of the sun's maps draws a place at the level its height
/// as a part of the map's asks for: a tree beside the eye is its own meshes in the
/// picture and in a near cascade, and level 2's in a far one, which the picture's draw
/// is then left out of; a tree far off is level 2 in the picture and its own meshes in
/// the near cascade that holds it. Without it every draw is in every pass.
#[test]
fn a_shadow_map_draws_a_place_at_the_level_its_size_in_the_map_asks_for() {
    // A map `reach` metres from its middle to its edge: a tree two metres tall is half
    // of one 2 metres out (level 0) and a hundredth of one 100 out (level 2).
    let map = |reach: f32| {
        let mut clip = [0.0; 16];
        (clip[0], clip[5], clip[10], clip[14], clip[15]) = (1.0 / reach, 1.0 / reach, 1e-4, 0.5, 1.0);
        Some(frost_gfx::ShadowFace {
            shadow: frost_gfx::Shadow { clip, lift: 0.0, bias: 0.0 },
            at: [0; 2],
            side: 1024,
        })
    };
    let mut view = looking([0.0, 1.0, 0.0]);
    view.cascades = [map(2.0), map(100.0), None, None];
    view.shadow = view.cascades[0].map(|face| face.shadow);
    let (near, far) = (SUN[0], SUN[1]);
    let id = |level: usize| (0, number(level * 2, true));
    let at = |z: f32, on: bool| mapped(&strewn(&[[0.0, 0.0, z]], true, [0.0; 2]), &view, &tree(), on);
    // Beside the eye: the model itself, not in the far cascade; level 2 in that alone.
    let (draws, passes) = at(-1.5, true);
    assert_eq!(draws.iter().map(|draw| draw.0).collect::<Vec<_>>(), [0, 3]);
    assert_eq!(passes, [(id(0), !far), (id(2), far)]);
    // Far off: level 2, not in the near cascade; the model itself in that alone.
    let (draws, passes) = at(-60.0, true);
    assert_eq!(draws.iter().map(|draw| (draw.0, draw.2)).collect::<Vec<_>>(), [(3, 0.0), (0, 0.0)]);
    assert_eq!(passes, [(id(0), near), (id(2), !near)]);
    // Not asked for: the picture's level in every pass, as it was.
    let (draws, passes) = at(-1.5, false);
    assert_eq!((draws.len(), passes.len()), (1, 0));
    // A kind that casts none is in no map either way.
    let quiet = mapped(&strewn(&[[0.0, 0.0, -1.5]], false, [0.0; 2]), &view, &tree(), true);
    assert_eq!((quiet.0.len(), quiet.1.len()), (1, 0));
}

/// A cell is gone through when it is in the picture, or, for a kind that casts, in a
/// shadow's view: one behind the eye is not, until a shadow map holds it.
#[test]
fn a_cell_out_of_the_picture_is_gone_through_only_where_it_casts_into_a_shadow() {
    let places = [[0.0, 0.0, -6.0], [0.0, 0.0, 40.0]];
    let view = looking([0.0, 1.0, 0.0]);
    let zs = |cast: bool, view: &View3| -> Vec<f32> {
        drawn(&strewn(&places, cast, [0.0; 2]), view, &tree()).iter().map(|draw| draw.1).collect()
    };
    assert_eq!(zs(true, &view), [-6.0], "the one ahead; the one behind the eye is not drawn");
    // A shadow map that holds the place behind: it is drawn when its kind casts.
    let clip = looking([0.0, 1.0, 60.0]).clip;
    let shadowed = View3 { shadow: Some(frost_gfx::Shadow { clip, lift: 0.0, bias: 0.0 }), ..view.clone() };
    assert_eq!(zs(true, &shadowed), [-6.0, 40.0]);
    assert_eq!(zs(false, &shadowed), [-6.0], "a kind that casts none is the picture's alone");
    // Past its far end a cell is not gone through, in a shadow's view or not.
    let far = drawn(&strewn(&places, true, [20.0, 30.0]), &shadowed, &tree());
    assert_eq!(far.iter().map(|draw| draw.1).collect::<Vec<_>>(), [-6.0]);
}

/// A cell out of the picture is gone through while its kind's material may move a point
/// of it into the picture; one whose material does not say how far is measured as its
/// models stand.
#[test]
fn a_cell_reaches_as_far_out_as_its_material_moves_a_point() {
    let view = looking([0.0, 1.0, 0.0]);
    // Behind the eye: a tree there reaches 2.2 metres.
    let drawn = |z: f32, moves: f32| {
        blown(&strewn(&[[0.0, 0.0, z]], false, [0.0; 2]), &view, &tree(), false, moves).0.len()
    };
    assert_eq!([drawn(5.0, 0.0), drawn(5.0, 5.0), drawn(20.0, 5.0)], [0, 1, 0]);
    assert_eq!(drawn(5.0, f32::INFINITY), 0);
}

/// A place is drawn at the level its size in the picture asks for, by the sizes things
/// are (a quarter of the picture's height, then 0.08 of it): its model's own meshes near,
/// level 1's farther, level 2's far off, and in a still each whole, at a size itself too.
#[test]
fn a_place_is_drawn_at_the_level_its_size_in_the_picture_asks_for() {
    // Two metres tall through a 50 degree lens: a quarter of the picture at 8.6 metres,
    // 0.08 of it at 26.8.
    let view = looking([0.0, 1.0, 0.0]);
    let at = |z: f32| drawn(&strewn(&[[0.0, 0.0, z]], true, [0.0; 2]), &view, &tree());
    let meshes = |z: f32| at(z).iter().map(|draw| draw.0).collect::<Vec<_>>();
    assert_eq!(meshes(-4.0), [0], "near: the model itself");
    assert_eq!(meshes(-15.0), [1, 2], "farther: level 1, each of its parts");
    assert_eq!(meshes(-60.0), [3], "far off: level 2");
    assert_eq!((meshes(-8.5), meshes(-8.7)), (vec![0], vec![1, 2]));
    assert!([-8.5, -8.6, -8.7].iter().all(|z| at(*z).iter().all(|draw| draw.2 == 0.0)));
    // A model with no levels is drawn as it was: one number a part a place.
    let plain = drawn(&strewn(&[[0.0, 0.0, -60.0]], true, [0.0; 2]), &view, &[]);
    assert_eq!(plain.iter().map(|draw| (draw.0, draw.3)).collect::<Vec<_>>(), [(0, number(0, true))]);
}

/// An eye that backs off from a tree and comes again: it goes to the next level once it is past
/// the size by the band, and back past it the other way, each time in sixteen pictures through
/// doors that share the pixels; each draw has a number no other has.
#[test]
fn a_place_goes_from_level_to_level_in_sixteen_pictures() {
    let (found, tree) = (strewn(&[[0.0; 3]], true, [0.0; 2]), tree());
    let mut pace = pace::Pace::default();
    let mut at = |z: f64| -> Vec<(u32, f32)> {
        pace.draws();
        let (draws, _) = followed(&found, &looking([0.0, 1.0, z]), (&tree, false, 0.0), &mut pace);
        let mut numbers: Vec<u32> = draws.iter().map(|draw| draw.3).collect();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), draws.len(), "each its own number: {draws:?}");
        draws.iter().map(|draw| (draw.0, draw.2)).collect()
    };
    let doors = |share: f32| vec![(0, share), (1, -share), (2, -share)];
    // A quarter of the picture at 8.58 metres, a tenth less at 9.53, a tenth more at 7.8.
    assert!((80..95).all(|z| at(f64::from(z) / 10.0) == [(0, 0.0)]));
    let went: Vec<_> = (0..17).map(|_| at(9.6)).collect();
    assert!((0..15).all(|n| went[n] == doors(1.0 - (n + 1) as f32 / 16.0)), "{went:?}");
    assert_eq!(went[15..], [[(1, 0.0), (2, 0.0)], [(1, 0.0), (2, 0.0)]]);
    assert_eq!((at(8.6), at(7.9)), (vec![(1, 0.0), (2, 0.0)], vec![(1, 0.0), (2, 0.0)]));
    let came: Vec<_> = (0..16).map(|_| at(7.7)).collect();
    assert_eq!((&came[0], &came[15]), (&doors(1.0 / 16.0), &vec![(0, 0.0)]));
}

/// Over its kind's far band places go one by one, each whole or not there in a still: about half
/// of them half way. In pictures that follow one another one goes as a thing does at its far
/// cut, through the door, and is back only a little nearer than where it went.
#[test]
fn a_kind_thins_out_over_its_band_place_by_place() {
    let places: Vec<_> =
        (0..400).map(|n| [(n % 20) as f32 * 0.4 - 4.0, 0.0, -50.0 - (n / 20) as f32 * 0.4]).collect();
    let view = looking([0.0, 1.0, 0.0]);
    let still = |far: [f32; 2]| drawn(&strewn(&places, true, far), &view, &tree());
    assert_eq!((still([58.0, 80.0]).len(), still([30.0, 49.0]).len()), (400, 0));
    let half = still([43.8, 63.8]);
    assert!((150..250).contains(&half.len()) && half.iter().all(|draw| draw.2 == 0.0), "{}", half.len());
    let (found, tree) = (strewn(&[[0.0, 0.0, -30.0]], true, [30.0, 40.0]), tree());
    let mut pace = pace::Pace::default();
    let mut at = |tenths: usize| {
        pace.draws();
        let view = looking([0.0, 0.0, tenths as f64 / 10.0]);
        followed(&found, &view, (&tree, false, 0.0), &mut pace).0.first().map(|draw| draw.2)
    };
    let out: Vec<_> = (0..150).map(&mut at).collect();
    let went = out.iter().position(|door| *door != Some(0.0)).unwrap();
    let share = |n: usize| Some(1.0 - (n + 1) as f32 / 16.0);
    assert!((0..15).all(|n| out[went + n] == share(n)) && out[went + 15..].iter().all(Option::is_none));
    let came = (0..150).rev().find(|tenths| at(*tenths).is_some()).unwrap();
    let nearer = (300.0 + came as f32) / (300.0 + went as f32);
    assert!((0.97..0.985).contains(&nearer), "{went} {came}");
}

/// A part its model's paint blends says so in its own look, so a distance pass leaves it out
/// and what is behind it is drawn; a whole one beside it is as its model says.
#[test]
fn a_see_through_part_says_so_itself() {
    let found = strewn(&[[0.0, 0.0, -20.0]], false, [0.0; 2]);
    let (mut draws, mut numbers) = (Vec::new(), Vec::new());
    let view = looking([0.0, 1.0, 0.0]);
    let mut pace = pace::Pace::default();
    scatter_draws(
        &found.0.eyes(frost_core::PlayerId(0)),
        (found.1, &found.2, &|mesh| mesh == 1),
        &|_| Some((0, 2)),
        &|entity| found.0.own_place(entity),
        (&view, 0.0, &[], ([0.25, 0.08], 0.1), Materials::default()),
        (&pace.turn(view.clip, 0.0), &mut pace.places),
        (&mut draws, &mut numbers, &mut Mapped { on: false, passes: Vec::new() }),
    );
    let looks: Vec<_> = draws.iter().map(|(_, _, draw)| (draw.mesh, draw.look[2])).collect();
    assert_eq!(looks, [(0, MeshDraw::MODEL_S[2]), (1, MeshDraw::BLEND)]);
}

/// A kind with far places: a place smaller in the picture than its size is not drawn
/// by its cell (its block's draw draws its square, in the picture alone, and its card,
/// in the sun's maps alone), one larger is its model as before, and one in the band of
/// that size its model through the door beside its block while the eye moves. A block is one
/// draw however many places it holds, and its numbers follow every place's.
#[test]
fn a_far_place_is_its_block_s_draw_and_no_draw_of_its_own() {
    // Two metres tall through a 50 degree lens: 0.05 of the picture at 42.9 metres.
    let view = looking([0.0, 1.0, 0.0]);
    // The eye moves (1) or stands (0): how far its band is open.
    let seen = |places: &[[f32; 3]], (cast, far): (bool, [f32; 2]), view: &View3, open: f32| {
        let mut found = strewn(places, cast, far);
        let kind = &mut found.2[0].1.kinds[0];
        let (low, high) = ([-0.5, 0.0, -0.5], [0.5, 2.0, 0.5]);
        let shape = crate::far::Shape {
            kind: impostor::Kind { low, high, reach: 1.2, frames: 8, alpha: 255 },
            card: [0.5; 5],
            look: crate::Look::default(),
        };
        kind.flat = Some(far::Far::of((&shape, 0.05), (&kind.rows, 16.0, cast), "#far".to_owned()).0);
        let (mut draws, mut numbers, mut mapped) =
            (Vec::new(), Vec::new(), Mapped { on: false, passes: Vec::new() });
        scatter_draws(
            &found.0.eyes(frost_core::PlayerId(0)),
            (found.1, &found.2, &|_| false),
            // The kind's own model is meshes 0 to 3, its far places' 10 on.
            &|model| Some(if model.contains("#far") { (10, 2) } else { (0, 1) }),
            &|entity| found.0.own_place(entity),
            (view, 0.0, &tree(), ([0.25, 0.08], 0.1), Materials::default()),
            (&pace::Turn { ran: None, open, clips: [view.clip; 2] }, &mut HashMap::new()),
            (&mut draws, &mut numbers, &mut mapped),
        );
        let told: Vec<(u32, bool, f32, u32)> = draws
            .iter()
            .zip(numbers)
            .map(|((_, _, draw), number)| (draw.mesh, draw.impostors, draw.dither, number))
            .collect();
        (told, mapped.passes, draws)
    };
    let at = |places: &[[f32; 3]], cast, far, view: &View3| seen(places, (cast, far), view, 1.0);
    // Far off, three places of one block: the block's squares, and nothing of the cell.
    let far = [[0.0, 0.0, -90.0], [3.0, 0.0, -95.0], [-4.0, 0.0, -99.0]];
    let (draws, passes, _) = at(&far, false, [0.0; 2], &view);
    // Three places, each three levels of at most two parts: the block's number is next.
    assert_eq!(draws, [(10, true, 0.0, number(3 * 3 * 2, false))]);
    assert!(passes.is_empty() && !casts(draws[0].3), "the squares cast nothing");
    // Near: the block's draw (the device draws none of it) and the model as it was.
    let (draws, ..) = at(&[[0.0, 0.0, -4.0]], false, [0.0; 2], &view);
    assert_eq!(
        draws.iter().map(|draw| (draw.0, draw.1, draw.2)).collect::<Vec<_>>(),
        [(10, true, 0.0), (0, false, 0.0)]
    );
    // In the band of the size: the model through the door, its share of the pixels.
    let (draws, ..) = at(&[[0.0, 0.0, -42.9]], false, [0.0; 2], &view);
    assert_eq!((draws.len(), draws[1].0, draws[1].1), (2, 3, false));
    let grain = impostor::GRAIN;
    assert!(draws[1].2 > grain && draws[1].2 < grain + 1.0, "strewn: {draws:?}");
    // Once the eye stands each place is whole: its model, or its square alone.
    let still = |z: f32| {
        let (draws, _, made) = seen(&[[0.0, 0.0, z]], (false, [0.0; 2]), &view, 0.0);
        assert!(draws.iter().all(|draw| draw.2 == 0.0) && made[0].2.emission[2] == 0.0, "{draws:?}");
        draws.len()
    };
    assert_eq!([-42.0, -43.6].map(still), [2, 1]);
    // Near its kind's end a model is whole and shrunk, never through a door.
    let (told, _, draws) = at(&[[0.0, 0.0, -15.0]], false, [10.0, 20.0], &view);
    assert!(told[1..].iter().all(|draw| draw.2 == 0.0) && told.len() == 3, "{told:?}");
    assert!((draws[1].2.rows[1][1] - 0.5).abs() < 0.01, "half way through the band");
    // A kind that casts: its cards too, once a map of the sun's holds the block, in the
    // sun's maps and no other pass.
    assert_eq!(at(&far, true, [0.0; 2], &view).0.len(), 1, "no shadow is cast: no card is drawn");
    let shadow = Some(frost_gfx::Shadow { clip: view.clip, lift: 0.0, bias: 0.0 });
    let (draws, passes, _) = at(&far, true, [0.0; 2], &View3 { shadow, ..view.clone() });
    let cards = number(3 * 3 * 2 + 1, true);
    assert_eq!(draws, [(10, true, 0.0, number(3 * 3 * 2, false)), (11, true, 0.0, cards)]);
    assert_eq!(passes, [((0, cards), SUN.iter().fold(0, |all, map| all | map))]);
}
