//! Chains with no model: nodes made here, stepped as a thing hops, runs, is put elsewhere.

use super::*;

const SECONDS: f32 = 1.0 / 60.0;
const FEEL: SwingFeel = SwingFeel { stiff: 3.0, damp: 0.3, heavy: 1.0 };

fn node(x: f32, y: f32, z: f32) -> [f32; 16] {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
}

/// A body from the ground up to 1.2 m (nodes 0 and 1), and chains of `count` joints from
/// `from`, each going `way` in all, `apart` from the one before.
fn body(chains: usize, count: usize, (from, way, apart): (V, V, V)) -> (Vec<Option<usize>>, Vec<[f32; 16]>) {
    let (mut ups, mut nodes) = (vec![None, Some(0)], vec![node(0.0, 0.2, 0.0), node(0.0, 1.2, 0.0)]);
    for chain in 0..chains {
        for joint in 0..count {
            ups.push(Some(if joint == 0 { 1 } else { nodes.len() - 1 }));
            let along = joint as f32 / (count - 1) as f32;
            let at = add(add(from, times(apart, chain as f32)), times(way, along));
            nodes.push(node(at[0], at[1], at[2]));
        }
    }
    (ups, nodes)
}

/// A thing whose chains these are, and the steps it has made.
struct Thing {
    swings: Swings,
    nodes: Vec<[f32; 16]>,
    feel: SwingFeel,
    wind: Wind,
    place: Place,
    swung: Swung,
    steps: u32,
    ground: Option<(f32, V)>,
    worn: Vec<Vec<SwingRod>>,
}

impl Thing {
    fn new(part: SwingPart, (ups, nodes): (Vec<Option<usize>>, Vec<[f32; 16]>), feel: SwingFeel) -> Self {
        Self::scaled(part, (ups, nodes), feel, 1.0)
    }

    fn scaled(
        part: SwingPart,
        (ups, nodes): (Vec<Option<usize>>, Vec<[f32; 16]>),
        feel: SwingFeel,
        size: f64,
    ) -> Self {
        let swings = Swings::plan(&[part], &ups, &nodes, |_| true);
        let place = Place { scale: [size; 3], ..Place::ORIGIN };
        let mut thing = Self {
            swings,
            nodes,
            feel,
            wind: Wind::default(),
            place,
            swung: Swung::default(),
            steps: 0,
            ground: Some((0.0, [0.0, 1.0, 0.0])),
            worn: Vec::new(),
        };
        thing.swung = Swung::begin(&thing.swings, &thing.by(&[feel]));
        thing
    }

    fn by<'a>(&'a self, feel: &'a [SwingFeel]) -> SwingStep<'a> {
        SwingStep {
            place: &self.place,
            nodes: &self.nodes,
            worn: &self.worn,
            feel,
            wind: (self.wind, self.steps as f32 * SECONDS),
            ground: self.ground,
            seconds: SECONDS,
            far: false,
            cut: false,
        }
    }

    fn step(&mut self) {
        self.steps += 1;
        let mut swung = std::mem::take(&mut self.swung);
        swung.step(&self.swings, &self.by(&[self.feel]));
        self.swung = swung;
    }

    fn put(&mut self) {
        let mut swung = std::mem::take(&mut self.swung);
        swung.put(&self.swings, &self.by(&[self.feel]));
        self.swung = swung;
    }

    /// Where the nodes are drawn in the world, `t` of the last step in.
    fn drawn(&self, t: f32) -> Vec<V> {
        let mut nodes = self.nodes.clone();
        self.swings.lay(&self.swung, t, &mut nodes);
        let place = Mat4::of(&self.place).0;
        nodes.iter().map(|node| add(linear(&place, spot(node)), spot(&place))).collect()
    }

    /// Step `at` of a hop of half a second that lifts 0.6 m and lands hard.
    fn hop(&mut self, at: u32) {
        let t = f64::from(at) / 30.0;
        self.place.at[1] = if t < 1.0 { 2.4 * t * (1.0 - t) } else { 0.0 };
        self.step();
    }
}

fn ears() -> SwingPart {
    SwingPart { roots: vec![2], ..SwingPart::default() }
}

const OUT: (V, V, V) = ([0.1, 1.2, 0.0], [0.4, 0.0, 0.0], [0.0; 3]);

#[test]
fn a_chain_begins_at_rest_and_stands_still() {
    let mut thing = Thing::new(ears(), body(1, 5, OUT), FEEL);
    let first = thing.drawn(1.0);
    assert!(first[6][1] < 1.19, "it hangs a little: {:?}", first[6]);
    for _ in 0..240 {
        thing.step();
        let far = thing.drawn(1.0).iter().zip(&first).map(|(a, b)| long(sub(*a, *b))).fold(0.0, f32::max);
        assert!(far < 0.002, "step {}: a bead went {far} m though nothing moved", thing.steps);
    }
    assert!(thing.swung.is_still(), "and after four seconds nothing is worked out any more");
}

#[test]
fn a_hop_swings_it_past_and_it_comes_to_rest_with_every_bone_as_long_as_it_was() {
    let mut thing = Thing::new(ears(), body(1, 5, OUT), FEEL);
    let rest = thing.drawn(1.0);
    let (mut high, mut low) = (0.0f32, 0.0f32);
    for at in 1..=400 {
        thing.hop(at);
        let drawn = thing.drawn(1.0);
        let off = (drawn[6][1] - rest[6][1]) - thing.place.at[1] as f32;
        (high, low) = (high.max(off), low.min(off));
        for joint in 3..=6 {
            let bone = long(sub(drawn[joint], drawn[joint - 1]));
            assert!((bone - 0.1).abs() < 1e-5, "step {at}: a bone of 0.1 is {bone}");
        }
        assert_eq!(drawn[2][0], rest[2][0], "where it is attached it stays");
    }
    assert!(low < -0.04 && high > 0.04, "it lags and lifts: {low} to {high}");
    assert!(thing.swung.is_still(), "at rest, nothing is worked out");
    let end = thing.drawn(1.0);
    assert!(long(sub(end[6], rest[6])) < 0.002, "where it began: {:?} and {:?}", end[6], rest[6]);
}

/// A model cut into more joints hangs in the same curve.
#[test]
fn how_far_it_hangs_is_not_how_many_joints_it_has() {
    let tips = [4, 6, 9].map(|count| {
        let thing = Thing::new(ears(), body(1, count, OUT), FEEL);
        thing.drawn(1.0)[count + 1]
    });
    for tip in tips {
        assert!((tip[1] - tips[0][1]).abs() < 0.012, "{tips:?}");
        assert!(tip[1] < 1.185, "{tips:?}");
    }
}

fn cape(hold: Vec<(usize, f32)>, feel: SwingFeel, size: f64) -> Thing {
    let shape = ([-0.2, 1.1, -0.21], [0.0, -0.8, 0.0], [0.1, 0.0, 0.0]);
    let roots = (0..5).map(|chain| 2 + chain * 6).collect();
    Thing::scaled(SwingPart { roots, cloth: true, hold }, body(5, 6, shape), feel, size)
}

#[test]
fn a_cape_never_goes_into_the_body_nor_the_ground_and_stays_one_sheet() {
    for size in [1.0, 0.4] {
        let feel = SwingFeel { stiff: 0.3, ..FEEL };
        let mut thing = cape(vec![(1, 0.2)], feel, size);
        thing.wind = Wind::of(180.0, 4.0, 0.5);
        let small = size as f32;
        let (mut deepest, mut widest) = (f32::MAX, 0.0f32);
        for at in 1..=360 {
            // It runs backwards into its cape, and turns, as it hops.
            thing.place.at[2] = -f64::from(at.min(200)) * 0.05 * size;
            thing.place.turn = quat::turn(f64::from(at.min(150)) * 2.0, 0.0, 0.0);
            thing.hop(at % 60);
            let origin = thing.place.at.map(|n| n as f32);
            let drawn = thing.drawn(1.0);
            for (joint, at) in drawn.iter().enumerate().skip(2) {
                let high = at[1].clamp(origin[1] + 0.2 * small, origin[1] + 1.2 * small);
                let out = long(sub(*at, [origin[0], high, origin[2]])) / small;
                deepest = deepest.min(out);
                assert!(out > 0.198, "step {}: joint {joint} is {out} from the body's middle", thing.steps);
                assert!(at[1] > -0.002, "step {}: joint {joint} is under the ground", thing.steps);
            }
            for chain in 1..5 {
                for down in 0..6 {
                    let (a, b) = (drawn[2 + chain * 6 + down], drawn[2 + (chain - 1) * 6 + down]);
                    let apart = long(sub(a, b)) / small;
                    widest = widest.max(apart);
                }
            }
        }
        assert!(widest < 0.135, "{widest} apart, and they were 0.1");
        assert!(deepest < 0.22, "it does lie on the body: {deepest}");
    }
}

/// What the net corrects is where the thing is, not how it goes: the chains go along, a few
/// centimetres or across the map.
#[test]
fn put_elsewhere_nothing_whips() {
    let mut thing = Thing::new(ears(), body(1, 5, OUT), FEEL);
    for at in 1..=20 {
        thing.hop(at);
    }
    let shape = |thing: &Thing| {
        let drawn = thing.drawn(1.0);
        sub(drawn[6], drawn[2])
    };
    let before = shape(&thing);
    thing.place.at[0] += 0.07;
    thing.put();
    assert!(long(sub(shape(&thing), before)) < 1e-6);
    // Two of the same, one put seven centimetres off: they swing on alike.
    let mut other = Thing::new(ears(), body(1, 5, OUT), FEEL);
    for at in 1..=20 {
        other.hop(at);
    }
    for at in 21..=80 {
        if at == 40 {
            // Farther than anything goes in a step: seen with no word from the net.
            thing.place.at[2] += 30.0;
        }
        thing.hop(at);
        other.hop(at);
        let off = long(sub(shape(&thing), shape(&other)));
        assert!(off < if at < 40 { 1e-4 } else { 0.02 }, "step {at}: {off} m apart");
    }
}

/// Seen for the first time on a thing in full run, it goes along with it.
#[test]
fn begun_on_the_run_it_does_not_whip() {
    let mut thing = Thing::new(ears(), body(1, 5, OUT), FEEL);
    let rest = sub(thing.drawn(1.0)[6], thing.drawn(1.0)[2]);
    for at in 1..=60 {
        thing.place.at[2] = f64::from(at) * 0.1;
        thing.step();
        let drawn = thing.drawn(1.0);
        let off = long(sub(sub(drawn[6], drawn[2]), rest));
        // Six metres a second of air, and no more than it.
        assert!(off < 0.08, "step {at}: {off} m from where it hangs");
    }
}

#[test]
fn a_picture_between_two_steps_lies_between_them() {
    let mut thing = Thing::new(ears(), body(1, 5, OUT), FEEL);
    for at in 1..=35 {
        thing.hop(at);
    }
    let [was, half, now] = [0.0, 0.5, 1.0].map(|t| thing.drawn(t)[6]);
    let middle = times(add(was, now), 0.5);
    assert!(long(sub(was, now)) > 0.005 && long(sub(half, middle)) < 0.002, "{was:?} {half:?} {now:?}");
}

#[test]
fn a_gown_closes_its_ring_and_a_cape_does_not() {
    let ring = |share: f32| {
        let (mut ups, mut nodes) = (vec![None], vec![node(0.0, 1.0, 0.0)]);
        for chain in 0..8 {
            let angle = std::f64::consts::TAU * f64::from(share) * f64::from(chain) / 8.0;
            let (x, z) = (crate::math::sin(angle) as f32, crate::math::cos(angle) as f32);
            for joint in 0..3 {
                ups.push(Some(if joint == 0 { 0 } else { nodes.len() - 1 }));
                nodes.push(node(x, 1.0 - 0.3 * joint as f32, z));
            }
        }
        let part =
            SwingPart { roots: (0..8).map(|c| 1 + c * 3).collect(), cloth: true, ..SwingPart::default() };
        let swings = Swings::plan(&[part], &ups, &nodes, |_| true);
        let bead = |node: usize| swings.beads.iter().position(|bead| bead.node == node).unwrap();
        swings.pairs.contains(&(bead(1 + 7 * 3 + 1), bead(2)))
    };
    assert!(ring(1.0) && !ring(0.6));
}

#[test]
fn a_chain_under_another_has_its_own_numbers() {
    let (ups, nodes) = body(1, 6, OUT);
    let parts = [ears(), SwingPart { roots: vec![5], ..SwingPart::default() }];
    let swings = Swings::plan(&parts, &ups, &nodes, |_| true);
    let of = |node: usize| swings.beads.iter().find(|bead| bead.node == node).unwrap();
    assert_eq!([3, 5, 6, 7].map(|node| of(node).part), [0, 0, 1, 1]);
    assert_eq!(of(5).along, 1.0, "the first chain ends where the second begins");
    assert!(of(6).along < 0.5);
}

#[test]
fn what_a_hold_says_is_a_joint_and_a_radius() {
    let read = |text| swing_holds(text).collect::<Vec<_>>();
    assert_eq!(read("chest 0.25, Bip01 L Arm 0.1,"), [Ok(("chest", 0.25)), Ok(("Bip01 L Arm", 0.1))]);
    for bad in ["chest", "chest -1", "chest wide"] {
        assert_eq!(read(bad), [Err(bad)]);
    }
}

/// Capes thrown about at random: up to 6 m/s any way, turning, landing hard, in wind.
#[test]
fn thrown_about_a_cape_is_one_sheet_out_of_the_body() {
    let mut widest = 0.0f32;
    for seed in 0..40 {
        let mut rng = crate::Rng::new(seed);
        let mut between =
            |low: f64, high: f64| low + (high - low) * (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
        let mut thing = cape(vec![(1, 0.2)], SwingFeel { stiff: between(0.0, 3.0) as f32, ..FEEL }, 1.0);
        thing.wind = Wind::of(between(0.0, 360.0) as f32, between(0.0, 8.0) as f32, 0.5);
        let (mut goes, mut spins, mut yaw) = ([0.0; 3], 0.0, 0.0);
        for at in 0..300 {
            if at % 20 == 0 {
                goes = [between(-0.1, 0.1), between(0.0, 0.07), between(-0.1, 0.1)];
                spins = between(-8.0, 8.0);
            }
            yaw += spins;
            for axis in [0, 2] {
                thing.place.at[axis] += goes[axis];
            }
            let up = thing.place.at[1] + goes[1] - 0.005 * f64::from(at % 20);
            thing.place.at[1] = up.max(0.0);
            thing.place.turn = quat::turn(yaw, 0.0, 0.0);
            thing.step();
            let origin = thing.place.at.map(|n| n as f32);
            let drawn = thing.drawn(1.0);
            for at in &drawn[2..] {
                let high = at[1].clamp(origin[1] + 0.2, origin[1] + 1.2);
                let out = long(sub(*at, [origin[0], high, origin[2]]));
                assert!(out > 0.195, "seed {seed}, step {}: {out} from the body's middle", thing.steps);
                assert!(at[1] > -0.005, "seed {seed}, step {}: under the ground", thing.steps);
            }
            for bead in 8..32 {
                widest = widest.max(long(sub(drawn[bead], drawn[bead - 6])));
            }
        }
    }
    assert!(widest < 0.15, "{widest} apart, and they were 0.1");
}

/// Two strands farther apart than what is held is thick: it is kept out between them as well.
#[test]
fn a_leg_does_not_come_through_between_two_strands() {
    let part = SwingPart { roots: vec![2, 6], cloth: true, hold: vec![(1, 0.05)] };
    let feel = SwingFeel { stiff: 0.5, damp: 0.4, heavy: 1.0 };
    let mut thing = Thing::new(part, body(2, 4, ([-0.1, 1.0, 0.1], [0.0, -0.6, 0.0], [0.2, 0.0, 0.0])), feel);
    let mut most = 0.0f32;
    for at in 0..90 {
        // The leg kicks back and stays there; the clip has the sheet where it was.
        let kick = 0.2 * (at as f32 / 20.0).min(1.0);
        (thing.nodes[0][14], thing.nodes[1][14]) = (kick, kick);
        thing.step();
        let all = thing.drawn(1.0);
        for down in 1..4 {
            let between = times(add(all[2 + down], all[6 + down]), 0.5);
            most = most.max(kick + 0.05 - between[2]);
        }
    }
    assert!(most < 0.01, "{most} inside the leg");
}

/// What a strand hangs from keeps it out as its own body does: an arm of another model, raised
/// into a strand that has come to rest, moves it as far as one of its own model.
#[test]
fn a_rod_of_what_it_hangs_from_keeps_it_out_as_its_own_does() {
    let feel = SwingFeel { stiff: 0.5, damp: 0.4, heavy: 1.0 };
    let strand = body(1, 4, ([0.0, 1.0, 0.1], [0.0, -0.6, 0.0], [0.0; 3]));
    let arm = [node(-0.5, 0.6, 0.1), node(0.5, 0.6, 0.1)];
    let raised = |own: bool| {
        let hold = if own { vec![(1, 0.05)] } else { Vec::new() };
        let mut thing = Thing::new(SwingPart { roots: vec![2], cloth: false, hold }, strand.clone(), feel);
        // It is worn a little way off the middle of its wearer, who is half as large again.
        thing.place.at = [0.3, 0.0, 0.0];
        let wearer = Place { scale: [1.5; 3], ..thing.place };
        for at in 0..400 {
            // Far behind the strand until that is still; then it swings up into it, and stays.
            let z = if at < 300 { -1.0 } else { -0.2 + 0.2 * (at as f32 - 299.0).min(20.0) / 20.0 };
            let mut arm = arm;
            arm.iter_mut().for_each(|end| end[14] = 0.1 + z);
            match own {
                true => thing.nodes[..2].copy_from_slice(&arm),
                false => {
                    arm.iter_mut().for_each(|end| (12..15).for_each(|n| end[n] /= 1.5));
                    let rod = SwingRod::new((&wearer, &arm), (1, 0), 0.05 / 1.5, thing.place.at);
                    thing.worn = vec![vec![rod]];
                }
            }
            thing.step();
            assert!(at != 299 || thing.swung.still, "it hangs still before the arm comes");
        }
        thing.drawn(1.0).split_off(2)
    };
    let (own, worn) = (raised(true), raised(false));
    assert!(own[3][2] > 0.12, "the arm holds its end off: {own:?}");
    for (own, worn) in own.iter().zip(&worn) {
        assert!(long(sub(*own, *worn)) < 1e-3, "{own:?} {worn:?}");
    }
}

/// In a long fall a skirt flies up, and hardly past square to where it hangs.
#[test]
fn a_skirt_never_turns_inside_out() {
    let feel = SwingFeel { stiff: 0.0, damp: 0.3, heavy: 1.0 };
    let part = SwingPart { roots: vec![2], cloth: false, hold: Vec::new() };
    let mut thing = Thing::new(part, body(1, 4, ([0.0, 1.0, 0.3], [0.0, -0.5, 0.1], [0.0; 3])), feel);
    let mut most = -1.0f32;
    thing.ground = None;
    for at in 0..120 {
        thing.place.at[1] = -0.2 * f64::from(at);
        thing.step();
        let all = thing.drawn(1.0);
        most = most.max(unit(sub(all[3], all[2]), [0.0; 3])[1]);
    }
    assert!(most > -0.5, "it flies up: {most}");
    assert!(most < 0.4, "it turned over: {most}");
}

/// A joint with none under it (a whisker, a hat's pivot) swings as if a bone hung from it.
#[test]
fn a_joint_alone_swings() {
    // One off the joint above it, one right on it, one with none above.
    for (ups, at) in [(vec![None, Some(0)], 1), (vec![None, Some(0)], 0), (vec![None], 0)] {
        let nodes = vec![node(0.0, 1.0, 0.0), node(0.0, 1.0, 0.3 * at as f32)][..ups.len()].to_vec();
        let part = SwingPart { roots: vec![ups.len() - 1], cloth: false, hold: Vec::new() };
        let mut thing = Thing::new(part, (ups.clone(), nodes), FEEL);
        let turned = |thing: &Thing| {
            let mut nodes = thing.nodes.clone();
            thing.swings.lay(&thing.swung, 1.0, &mut nodes);
            let (now, clip) = (nodes[ups.len() - 1], thing.nodes[ups.len() - 1]);
            now.iter().zip(&clip).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
        };
        let rest = turned(&thing);
        let mut most = 0.0f32;
        for step in 0..150 {
            thing.place.at[0] = 0.06 * f64::from(step.min(10));
            thing.step();
            most = most.max(turned(&thing));
        }
        assert!(most > rest + 0.1, "{ups:?} {at}: {most} from {rest}");
        assert!((turned(&thing) - rest).abs() < 0.005, "{ups:?} {at}: it comes to rest");
    }
}

/// A thing scaled by a negative number swings as its mirror image does.
#[test]
fn a_mirror_image_swings_as_one() {
    let mut pair = [1.0, -1.0].map(|sign| {
        let mut thing = Thing::new(ears(), body(1, 5, ([0.1, 1.2, 0.05], [0.3, 0.1, 0.2], [0.0; 3])), FEEL);
        thing.place.scale[0] = sign;
        thing.wind = Wind::of(0.0, 3.0, 0.0);
        thing.swung = Swung::begin(&thing.swings, &thing.by(&[FEEL]));
        thing
    });
    let mut most = 0.0f32;
    for step in 1..=90 {
        let turn = 0.8 * f64::from(step.min(20)) / 20.0;
        for (thing, sign) in pair.iter_mut().zip([1.0, -1.0]) {
            thing.place.at[0] = 0.03 * sign * f64::from(step.min(30));
            thing.place.turn = [0.0, sign * (turn / 2.0).sin(), 0.0, (turn / 2.0).cos()];
            thing.step();
        }
        let [plain, mirror] = [&pair[0], &pair[1]].map(|thing| thing.drawn(1.0));
        for (a, b) in plain.iter().zip(&mirror) {
            most = most.max(long(sub(*a, [-b[0], b[1], b[2]])));
        }
    }
    assert!(most < 1e-5, "a joint {most} m from where the other's is");
}
