//! A village in miniature: hills of grass, a wood, and a house with a red roof whose eaves
//! hang over its walls; what its light must be, and the same on the card.

use super::*;
use crate::bake::bvh::Bvh;
use crate::bake::stands::Crown;
use crate::bake::{Land, Placed, Shape, Surface};

const GRASS: [f32; 3] = [0.05, 0.12, 0.02];

/// A ground `size` metres a side, `side` samples, as high as `height` says at each place.
fn ground(side: u32, size: f32, height: impl Fn(f32, f32) -> f32) -> frost_assets::Ground {
    let at = |i: u32| (i as f32 / (side - 1) as f32 - 0.5) * size;
    let heights = (0..side * side).map(|i| height(at(i % side), at(i / side))).collect();
    frost_assets::Ground { side, size: [size; 2], heights, layers: Vec::new(), painted: None }
}

fn hills(x: f32, z: f32) -> f32 {
    let turn = |v: f32| f64::from(v);
    (6.0 * (turn(x) / 40.0).sin() * (turn(z) / 55.0).cos()) as f32
}

/// A box from `low` to `high`, its faces out, one colour.
fn slab(low: [f32; 3], high: [f32; 3], colour: [f32; 3], scene: &mut Scene) {
    scene.surfaces.push(Surface { albedo: colour, ..Surface::default() });
    for axis in 0..3 {
        for up in [false, true] {
            let corner = |u: bool, v: bool| {
                let mut p = [0.0; 3];
                p[axis] = if up { high[axis] } else { low[axis] };
                p[(axis + 1) % 3] = if u { high[(axis + 1) % 3] } else { low[(axis + 1) % 3] };
                p[(axis + 2) % 3] = if v { high[(axis + 2) % 3] } else { low[(axis + 2) % 3] };
                p
            };
            let (a, b, c, d) =
                (corner(false, false), corner(true, false), corner(true, true), corner(false, true));
            let two = if up { [[a, b, c], [a, c, d]] } else { [[a, c, b], [a, d, c]] };
            scene.triangles.extend(two);
            scene.surface_of.extend([scene.surfaces.len() as u32 - 1; 2]);
            scene.uvs.extend([[[0.0; 2]; 3]; 2]);
        }
    }
}

/// White walls 8 by 6 metres and 4 high, and a red roof that hangs a metre and a half over them;
/// `both`: its faces drawn from both sides, as many a model's are.
fn house(both: bool) -> Shape {
    let mut scene = Scene::default();
    slab([-4.0, -1.0, -3.0], [4.0, 4.2, 3.0], [0.7; 3], &mut scene);
    slab([-5.5, 4.0, -4.5], [5.5, 4.4, 4.5], [0.6, 0.06, 0.03], &mut scene);
    scene.surfaces.iter_mut().for_each(|surface| surface.double_sided = both);
    Shape::of(&scene, &[])
}

fn tree() -> Shape {
    let crown = Crown { area: 96.0, colour: [0.04, 0.08, 0.02], reach: 3.0, heights: [2.5, 10.0] };
    Shape { crown: Some(crown), ..Shape::default() }
}

fn stood(shape: usize, at: [f32; 3], size: f32) -> Placed {
    let [x, y, z] = at;
    let rows = [[size, 0.0, 0.0, x], [0.0, size, 0.0, y], [0.0, 0.0, size, z]];
    Placed { shape, rows, tint: [1.0; 3], glow: [0.0; 3] }
}

/// The house at the middle, one drawn from both sides north of it, a wood of a thousand trees
/// from 60 metres east of them on, and the ground's own height under each by `height`.
fn village(height: impl Fn(f32, f32) -> f32 + Copy) -> Scene {
    let land = Land::of([0.0; 3], &ground(257, 512.0, height), &|_, _| GRASS);
    let mut placed = vec![stood(0, [0.0, height(0.0, 0.0), 0.0], 1.0)];
    placed.push(stood(2, [18.4, height(18.4, -16.6), -16.6], 1.0));
    for i in 0..1000 {
        let (x, z) = (60.0 + (i % 25) as f32 * 5.0, (i / 25) as f32 * 5.0 - 100.0);
        placed.push(stood(1, [x, height(x, z), z], 1.0));
    }
    let outdoors = Outdoors::new(Some(land), &[house(false), tree(), house(true)], &placed);
    Scene { outdoors: Some(Arc::new(outdoors)), ..Scene::default() }
}

/// A late sun from the west, a third of the way up, and a dim blue light that is everywhere.
fn late() -> Lighting {
    let long = (3.0f32 * 3.0 + 1.0 + 0.5 * 0.5).sqrt();
    Lighting {
        ambient: [0.1, 0.14, 0.25],
        sun: ([3.0 / long, -1.0 / long, 0.5 / long], [3.0, 2.6, 2.0]),
        lights: Vec::new(),
        sky: None,
    }
}

fn round(scene: Scene) -> Round {
    Round::new(scene, 1.0, Pace { probes: 64, rays: 64 }, 3)
}

fn still(eye: [f32; 3]) -> Seen {
    Seen { eye, lighting: late(), steps: None }
}

/// A way over the ground meets it where it meets the triangles it is drawn with.
#[test]
fn a_way_meets_the_ground_where_its_triangles_are() {
    let ground = ground(65, 128.0, hills);
    let land = Land::of([3.0, 1.0, -2.0], &ground, &|_, _| GRASS);
    let at = |i: u32, j: u32| {
        let along = |v: u32| v as f32 * 2.0 - 64.0;
        [along(i) + 3.0, ground.sample(i, j) + 1.0, along(j) - 2.0]
    };
    let mut triangles = Vec::new();
    for j in 0..64 {
        for i in 0..64 {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
            triangles.extend([[a, d, b], [a, c, d]]);
        }
    }
    let tree = Bvh::new(triangles);
    let mut met = 0;
    for (r, dir) in spiral(2000).into_iter().enumerate() {
        let dir = dir.map(|v| v as f32);
        let from = [(r % 40) as f32 - 20.0, 9.0 + (r % 3) as f32 * 4.0, (r % 23) as f32 * 3.0 - 30.0];
        let want = tree.cast(from, dir, f32::MAX, false);
        let got = land.march(from, dir, f32::MAX, 1.0);
        // A way that only grazes an edge may be told apart by a rounding.
        match (want, got.met) {
            (Some(want), Some(_)) => {
                met += 1;
                assert!(
                    (want.t - got.t).abs() < 0.02 + want.t * 2e-3,
                    "{from:?} {dir:?}: {} {}",
                    want.t,
                    got.t
                );
            }
            (None, None) => {}
            other => panic!("{from:?} {dir:?}: {other:?}"),
        }
    }
    assert!(met > 700, "{met}");
}

/// The leaves a way goes through are those that stand there: straight down through a wide
/// wood half the leaves over a square metre of it, and a way that stops half way stops there.
#[test]
fn a_way_goes_as_deep_in_leaves_as_there_are() {
    let land = Land::of([0.0; 3], &ground(65, 128.0, |_, _| 0.0), &|_, _| GRASS);
    let placed: Vec<Placed> = (0..400)
        .map(|i| stood(0, [(i % 20) as f32 * 4.0 - 38.0, 0.0, (i / 20) as f32 * 4.0 - 38.0], 1.0))
        .collect();
    let outdoors = Outdoors::new(Some(land), &[tree()], &placed);
    let land = outdoors.land.as_ref().unwrap();
    // 96 square metres a tree, a tree every 16.
    let want = 0.5 * 96.0 / 16.0;
    let (mut sum, down) = (0.0, [0.0, -1.0, 0.0]);
    for i in 0..100 {
        let from = [(i % 10) as f32 * 4.1 - 20.0, 30.0, (i / 10) as f32 * 4.1 - 20.0];
        let met = land.march(from, down, f32::MAX, 100.0);
        assert_eq!(met.met, Some(crate::bake::land::Kind::Ground));
        sum += met.depth / 100.0;
        let half = land.march(from, down, f32::MAX, met.depth / 2.0);
        assert!((half.t - 23.75).abs() < 0.6, "stopped at {}", half.t);
    }
    assert!((sum - want).abs() < 0.05 * want, "{sum} deep, {want} of leaves");
}

/// What stands is met where its triangles would be were they in the world, at any place and
/// turned inside out.
#[test]
fn what_stands_is_met_where_its_triangles_are() {
    let shape = house(false);
    let rows = [
        [[0.0, 0.0, 2.0, 10.0], [0.0, 1.0, 0.0, 0.0], [-2.0, 0.0, 0.0, 5.0]],
        [[-1.0, 0.0, 0.0, -12.0], [0.0, 1.5, 0.0, 2.0], [0.0, 0.0, 1.0, 0.0]],
    ];
    let placed = rows.map(|rows| Placed { shape: 0, rows, tint: [1.0; 3], glow: [0.0; 3] });
    let outdoors = Outdoors::new(None, std::slice::from_ref(&shape), &placed);
    let by = |rows: &[[f32; 4]; 3], p: [f32; 3]| rows.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
    let world: Vec<[[f32; 3]; 3]> =
        rows.iter().flat_map(|rows| shape.triangles.iter().map(move |t| t.map(|p| by(rows, p)))).collect();
    let tree = Bvh::new(world);
    let mut met = 0;
    for dir in spiral(1000) {
        let dir = dir.map(|v| v as f32);
        for from in [[0.0, 2.0, 15.0], [-4.0, 9.0, -8.0], [10.0, 1.0, 5.0]] {
            let (want, got) =
                (tree.cast(from, dir, f32::MAX, false), outdoors.stand(from, dir, f32::MAX, false));
            assert_eq!(want.is_some(), got.is_some(), "{from:?} {dir:?}");
            if let (Some(want), Some(got)) = (want, got) {
                met += 1;
                assert!((want.t - got.t).abs() < 1e-3 * want.t.max(1.0));
                assert_eq!(want.front, got.front);
                assert_eq!(crate::bake::bvh::dot(got.normal, dir) < 0.0, got.front);
            }
        }
    }
    assert!(met > 500, "{met}");
}

/// What a person must see: the shaded wall of the house green from the meadow, the eave's
/// underside too and its wall under it warm from nothing but the light that is given back,
/// the wood's floor darker than its edge.
#[test]
fn the_meadow_lights_the_shaded_wall_and_the_wood_darkens_its_floor() {
    let flat = |_: f32, _: f32| 0.0;
    let mut light = round(village(flat));
    light.step(&still([12.0, 1.7, 8.0]), Moved::default(), 4);
    let (wall, _) = light.baked().light([0.0, 1.5, 3.0], [0.0, 0.0, 1.0]);
    assert!(wall[1] > 1.3 * wall[0] && wall[1] > 5.0 * wall[2] && wall[1] > 0.03, "{wall:?}");
    let (eave, sky) = light.baked().light([0.0, 4.0, 3.75], [0.0, -1.0, 0.0]);
    assert!(eave[1] > eave[2] && sky < 0.3, "{eave:?} {sky}");
    let mut light = round(village(flat));
    light.step(&still([110.0, 1.7, 0.0]), Moved::default(), 4);
    let up = [0.0, 1.0, 0.0];
    let ((_, floor), (_, edge)) =
        (light.baked().light([115.0, 0.0, 0.0], up), light.baked().light([52.0, 0.0, 0.0], up));
    assert!(floor < 0.3 && edge > 0.6, "the floor sees {floor} of the sky, the edge {edge}");
}

/// A house whose faces are drawn from both sides is as shut as one whose are not: the dark in
/// it does not come through its walls.
#[test]
fn a_house_drawn_from_both_sides_is_shut() {
    // The walls stand between two probes, one of them inside.
    let lit = |both: bool| {
        let land = Land::of([0.0; 3], &ground(65, 128.0, |_, _| 0.0), &|_, _| GRASS);
        let outdoors = Outdoors::new(Some(land), &[house(both)], &[stood(0, [0.4, 0.0, 0.4], 1.0)]);
        let mut light = round(Scene { outdoors: Some(Arc::new(outdoors)), ..Scene::default() });
        light.step(&still([0.0, 1.7, 9.0]), Moved::default(), 4);
        [-2.0, 0.0, 2.0].map(|x| light.baked().light([x, 2.0, 3.4], [0.0, 0.0, 1.0]))
    };
    for ((one, sees), (both, seen)) in lit(false).into_iter().zip(lit(true)) {
        assert!((one[1] - both[1]).abs() < 0.03 * one[1], "{both:?} drawn from both sides, {one:?} from one");
        assert!((sees - seen).abs() < 0.03 && seen > 0.25, "{seen} of the sky, and {sees}");
    }
}

/// The light at a place is its place's, not the eye's: seen from two metres on, or from two on
/// after a walk there, no surface near by changes by more than a little.
#[test]
fn a_walk_moves_no_light() {
    let places: Vec<([f32; 3], [f32; 3])> = (0..60)
        .map(|i| {
            let (x, z) = ((i % 10) as f32 * 9.0 - 40.0, (i / 10) as f32 * 11.0 - 20.0);
            ([x, hills(x, z), z], [0.0, 1.0, 0.0])
        })
        .chain((0..8).map(|i| ([4.0, i as f32 * 0.5, 1.0], [1.0, 0.0, 0.0])))
        .collect();
    let bright = |light: &Round| -> Vec<f32> {
        let shown = |(at, n): &([f32; 3], [f32; 3])| {
            let (scene, sky) = light.baked().light(*at, *n);
            scene[1] + 0.14 * sky
        };
        places.iter().map(shown).collect()
    };
    let mut light = round(village(hills));
    let eye = |step: usize| [12.0 + step as f32 * 0.1, hills(12.0, 8.0) + 1.7, 8.0];
    light.step(&still(eye(0)), Moved::default(), 4);
    let first = bright(&light);
    let mut before = first.clone();
    let mut most = 0.0f32;
    for step in 1..=60 {
        light.step(&Seen { steps: Some(1), ..still(eye(step)) }, Moved::default(), 4);
        let now = bright(&light);
        for (a, b) in now.iter().zip(&before) {
            most = most.max((a - b).abs() / b.max(0.05));
        }
        before = now;
    }
    assert!(most < 0.03, "a step of 10 cm moves the light of a place by {most} of it");
}

/// The card works out the grids the processor does: whole, and after the eye has gone on.
#[test]
fn the_card_keeps_the_light_the_processor_does() {
    let Some(mut gfx) = frost_gfx::Gfx::headless().ok().filter(|gfx| gfx.relights()) else {
        eprintln!("no device with compute: skipped");
        return;
    };
    let (mut here, mut card) = (round(village(hills)), round(village(hills)));
    let mut seen = still([12.0, 1.7, 8.0]);
    for step in 0..4 {
        here.step(&seen, Moved::default(), 4);
        let job = card.card_steps(&seen, &[]);
        assert!(gfx.relight(&job));
        let got = card.read(&gfx.relit_grid().expect("the card's grid"));
        let want = here.baked();
        let (mut most, mut sum, mut n) = (0.0f32, 0.0f64, 0);
        for (g, w) in got.grids.iter().zip(&want.grids) {
            assert_eq!(g.origin, w.origin);
            for (a, b) in g.probes.iter().zip(w.probes.iter()) {
                let numbers =
                    |p: &Probe| p.sh.iter().flatten().chain(&p.sky[..6]).copied().collect::<Vec<_>>();
                for (a, b) in numbers(a).iter().zip(numbers(b)) {
                    most = most.max((a - b).abs());
                    sum += f64::from((a - b).abs());
                    n += 1;
                }
            }
        }
        let mean = sum / n as f64;
        eprintln!("step {step}: {most} apart at most, {mean} on average");
        // A ray through an edge may go either way by a rounding: a 64th of a probe's light.
        assert!(most < 0.1 && mean < 1e-4, "step {step}: {most} apart at most, {mean} on average");
        seen = Seen { steps: Some(2), ..still([14.5 + step as f32 * 3.0, 2.0, 9.0]) };
    }
}
