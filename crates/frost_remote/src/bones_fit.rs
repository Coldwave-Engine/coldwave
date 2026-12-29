//! The limbs bent to where the feet and hands go: the last stage of a pose, after its clips,
//! blends, layers and `Bone`s, the same for the picture, its shadows and every joint the world
//! reads. First the head turns to what it looks at (`Gaze`, `bones_gaze.rs`); the legs go to
//! where the step put the feet (`frost_core::feet`, the `Foot` things that name the posed
//! thing), then the arms to what they hold (`Hand`, `bones_hands.rs`).
//!
//! First the body is lowered so every leg can reach its foot (by the most any of its feet's
//! `drop` allows), at the joint above every leg. Then each leg in turn, the two joints
//! above its foot, is bent by two-bone reach (`frost_core::reach::two_bone`,
//! the sums a 2D skeleton's `Reach` uses) in the plane its knee already bends in, so the
//! foot lands on its place, and the foot is turned back as the clips held it, then up to the
//! ground's slope. A foot's `weight` mixes it with the clips' pose. Worked in 64 bits with
//! `+ - * /`, square roots and `libm`'s `atan2` and `acos`: the same bits everywhere.

use std::sync::Arc;

use frost_assets::rig::{Local, Rig};
use frost_core::reach::{two_bone, way};
use frost_core::{Entity, Fitted, Value, World, Written};

#[path = "bones_gaze.rs"]
mod gaze;
#[path = "bones_hands.rs"]
mod hands;
pub(super) use gaze::sight;

type V = [f64; 3];
type Q = [f64; 4];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: V, b: V, k: f64) -> V {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn long(a: V) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: V) -> Option<V> {
    let n = long(a);
    (n > 1e-9).then(|| [a[0] / n, a[1] / n, a[2] / n])
}

fn mul(a: Q, b: Q) -> Q {
    frost_core::quat::mul(a, b)
}

fn conj(q: Q) -> Q {
    [-q[0], -q[1], -q[2], q[3]]
}

/// The shortest turn that takes the way of `from` to the way of `to`.
fn from_to(from: V, to: V) -> Q {
    let (Some(u), Some(v)) = (unit(from), unit(to)) else { return [0.0, 0.0, 0.0, 1.0] };
    let d = dot(u, v);
    if d < -0.999_999 {
        let side = if u[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let axis = unit(cross(u, side)).unwrap_or([0.0, 0.0, 1.0]);
        return [axis[0], axis[1], axis[2], 0.0];
    }
    let c = cross(u, v);
    frost_core::quat::unit([c[0], c[1], c[2], 1.0 + d])
}

/// `weight` of the way from no turn to `q`.
fn part(q: Q, weight: f64) -> Q {
    let w = weight.clamp(0.0, 1.0);
    frost_core::quat::unit([q[0] * w, q[1] * w, q[2] * w, 1.0 - w + q[3] * w])
}

fn wide(m: &[f32; 16]) -> [f64; 16] {
    m.map(f64::from)
}

fn at(m: &[f64; 16]) -> V {
    [m[12], m[13], m[14]]
}

fn point(m: &[f64; 16], v: V) -> V {
    add(turned(m, v), at(m), 1.0)
}

fn turned(m: &[f64; 16], v: V) -> V {
    std::array::from_fn(|r| m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2])
}

fn inverse(m: &[f64; 16]) -> [f64; 16] {
    let narrow = m.map(|n| n as f32);
    frost_assets::rig::inverse(&narrow).map_or([0.0; 16], |m| wide(&m))
}

/// A limb of two bones by its nodes: the joint it hangs from, its knee or elbow, its end.
#[derive(Clone, Copy)]
struct Limb {
    top: usize,
    middle: usize,
    end: usize,
}

impl Limb {
    /// The limb that ends in the joint `name`: the two above it bend.
    fn of(rig: &Rig, name: &str) -> Option<Self> {
        let end = super::node(rig, name).ok()?;
        let middle = rig.nodes[end].parent?;
        Some(Self { top: rig.nodes[middle].parent?, middle, end })
    }
}

/// How [`bend`] bends one: the way its middle points, and the way when that is along the
/// limb, how far it is turned about the line from its top to its end, in radians, and the
/// turn of the end from how it was before (None: as the lower bone carries it).
struct Bent {
    side: V,
    straight: V,
    round: f64,
    held: Option<Q>,
}

/// One leg: its limb, where its foot is put (in the world), the ground's up there, its
/// weight and how far it lets the body drop.
struct Leg {
    limb: Limb,
    to: V,
    up: V,
    weight: f64,
    drop: f64,
}

/// The legs a thing's `feet` say, each found once its step has put it.
fn legs(rig: &Rig, world: &World, feet: &[Entity]) -> Vec<Leg> {
    let Some(part) = frost_core::foot(world) else { return Vec::new() };
    let number = |e, field| match world.get(e, part, field) {
        Ok(Value::F32(n)) => f64::from(n),
        _ => 0.0,
    };
    feet.iter()
        .copied()
        .filter(|&e| world.get(e, part, "seen") == Ok(Value::Bool(true)) && number(e, "weight") > 0.0)
        .filter_map(|e| {
            Some(Leg {
                limb: Limb::of(rig, &super::text(world, e, frost_core::FOOT, "joint"))?,
                to: ["x", "y", "z"].map(|f| number(e, f)),
                up: ["nx", "ny", "nz"].map(|f| number(e, f)),
                weight: number(e, "weight").min(1.0),
                drop: number(e, "drop").max(0.0),
            })
        })
        .collect()
}

/// Turns `node` by `q`, a turn in the model, as its parent now places it.
fn turn(rig: &Rig, locals: &mut [Local], placed: &[[f32; 16]], node: usize, q: Q) {
    let above = rig.nodes[node].parent.map_or_else(|| wide(&IDENTITY), |up| wide(&placed[up]));
    let back = inverse(&above);
    let sine = long([q[0], q[1], q[2]]);
    let axis = unit(turned(&back, [q[0], q[1], q[2]])).unwrap_or([0.0; 3]);
    let own = [axis[0] * sine, axis[1] * sine, axis[2] * sine, q[3]];
    if let Local::Parts { r, .. } = &mut locals[node] {
        let was = r.map(f64::from);
        *r = frost_core::quat::unit(mul(own, was)).map(|n| n as f32);
    }
}

const IDENTITY: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// The nearest of `nodes` or a node above them that is above (or is) every one of them:
/// given the joints the legs hang from, the joint the body is lowered at.
fn above_all(rig: &Rig, nodes: &[usize]) -> Option<usize> {
    let chain = |mut node: usize| {
        let mut up = vec![node];
        while let Some(parent) = rig.nodes[node].parent.filter(|_| up.len() < 64) {
            up.push(parent);
            node = parent;
        }
        up
    };
    let first = chain(*nodes.first()?);
    first.into_iter().find(|candidate| nodes.iter().all(|&n| chain(n).contains(candidate)))
}

/// Where a node is in the model.
fn stands(placed: &[[f32; 16]], node: usize) -> V {
    at(&wide(&placed[node]))
}

/// Bends `limb` by two-bone reach so `tip` (its end, or what its end carries) lands on `to`.
/// `placed` goes with `locals`.
fn bend(
    rig: &Rig,
    locals: &mut [Local],
    placed: &mut [[f32; 16]],
    limb: Limb,
    tip: usize,
    to: V,
    how: &Bent,
) {
    let (a, b, c) = (stands(placed, limb.top), stands(placed, limb.middle), stands(placed, tip));
    let (upper, lower) = (long(sub(b, a)), long(sub(c, b)));
    let Some(x) = unit(sub(to, a)) else { return };
    let across = |way: V| unit(add(way, x, -dot(way, x)));
    let mut y = across(how.side).or_else(|| across(how.straight)).unwrap_or([0.0, 1.0, 0.0]);
    if how.round != 0.0 {
        let [cosine, sine] = way(how.round);
        y = add(y.map(|n| n * cosine), cross(x, y), sine);
    }
    let [top_turn, _] = two_bone(upper, lower, [long(sub(to, a)), 0.0], -1.0);
    let [along, off] = way(top_turn);
    let middle = add(add(a, x, upper * along), y, upper * off);
    let first = from_to(sub(b, a), sub(middle, a));
    turn(rig, locals, placed, limb.top, first);
    rig.place_down(locals, limb.top, tip, placed);
    let (b, c) = (stands(placed, limb.middle), stands(placed, tip));
    let second = from_to(sub(c, b), sub(to, b));
    turn(rig, locals, placed, limb.middle, second);
    rig.place_down(locals, limb.middle, limb.end, placed);
    if let Some(held) = how.held {
        turn(rig, locals, placed, limb.end, mul(held, conj(mul(second, first))));
    }
    rig.place_again(locals, limb.top, placed);
}

/// Bends `entity`'s limbs in `locals` as far as `fitted` (see the top of the file); where one
/// node is `asked` for, only if that moves it. What is `of` it says whose feet and hands.
pub(super) fn fit(
    rig: &Rig,
    world: &World,
    (entity, of): (Entity, &super::kept::Of),
    written: &[Written],
    (fitted, asked): (Fitted, Option<usize>),
    locals: &mut Arc<Vec<Local>>,
) {
    if fitted == Fitted::Clips {
        return;
    }
    gaze::look(rig, world, &of.gazes, locals);
    let legs = legs(rig, world, &of.feet);
    let mut hands = Vec::new();
    if fitted == Fitted::Hands {
        hands = hands::hands(rig, world, &of.hands);
        // One hand may hold on to the other, so it is all of them or none.
        if asked.is_some_and(|node| !hands.iter().any(|hand| hand.moves(rig, node))) {
            hands.clear();
        }
    }
    if legs.is_empty() && hands.is_empty() {
        return;
    }
    let locals = Arc::make_mut(locals);
    // What it hangs from is read as far as it is itself.
    let above = |up: Entity, name: &str| {
        world.skeleton_of(up).and_then(|rig| rig.joint_fitted(world, up, name, written, fitted)).ok()
    };
    let Some((place, _)) = world.place_under(entity, None, written, above) else { return };
    let mut placed = rig.place(locals);
    if !legs.is_empty() {
        walk(rig, &place, &legs, locals, &mut placed);
    }
    hands::hold(rig, world, (entity, &place), written, hands, locals, &mut placed);
}

/// The legs of the thing at `place`, its body lowered for them.
fn walk(rig: &Rig, place: &frost_core::Place, legs: &[Leg], locals: &mut [Local], placed: &mut [[f32; 16]]) {
    let thing = wide(&frost_core::Mat4::of(place).0);
    let back = inverse(&thing);
    // The body lowered as far as the leg that cannot reach its foot needs, within what its
    // feet allow: a leg reaches as far as the clips stretch it, or 95% of its length.
    let drop = legs
        .iter()
        .map(|leg| {
            // In the world, as the hip and where the foot goes are: a thing sized 2 has legs
            // twice as long.
            let node = |node: usize| point(&thing, stands(placed, node));
            let (hip, knee, clipped) = (node(leg.limb.top), node(leg.limb.middle), node(leg.limb.end));
            let full = long(sub(hip, knee)) + long(sub(knee, clipped));
            let reach = long(sub(hip, clipped)).max(0.95 * full);
            let to = add(clipped, sub(leg.to, clipped), leg.weight);
            let wide = long([hip[0] - to[0], 0.0, hip[2] - to[2]]).min(reach);
            (hip[1] - to[1]) - (reach * reach - wide * wide).sqrt()
        })
        .fold(0.0f64, f64::max);
    let most = legs.iter().map(|leg| leg.drop).fold(0.0f64, f64::max);
    let hips: Vec<usize> =
        legs.iter().map(|leg| rig.nodes[leg.limb.top].parent.unwrap_or(leg.limb.top)).collect();
    if let (true, Some(body)) = (drop > 0.0, above_all(rig, &hips)) {
        let down = turned(&back, [0.0, -drop.min(most), 0.0]);
        let above = rig.nodes[body].parent.map_or_else(|| wide(&IDENTITY), |up| wide(&placed[up]));
        let own = turned(&inverse(&above), down);
        if let Local::Parts { t, .. } = &mut locals[body] {
            *t = std::array::from_fn(|c| (f64::from(t[c]) + own[c]) as f32);
        }
        rig.place_again(locals, body, placed);
    }
    let up = unit(turned(&back, [0.0, 1.0, 0.0])).unwrap_or([0.0, 1.0, 0.0]);
    for leg in legs {
        let [a, b, c] = [leg.limb.top, leg.limb.middle, leg.limb.end].map(|node| stands(placed, node));
        let to = add(c, sub(point(&back, leg.to), c), leg.weight);
        // The foot as the clips held it, laid to the ground's slope. The knee bends as it does
        // now, a straight one to the model's front.
        let slope = unit(turned(&back, leg.up)).map_or([0.0, 0.0, 0.0, 1.0], |ground| from_to(up, ground));
        let how = Bent {
            side: sub(b, a),
            straight: [0.0, 0.0, 1.0],
            round: 0.0,
            held: Some(part(slope, leg.weight)),
        };
        bend(rig, locals, placed, leg.limb, leg.limb.end, to, &how);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frost_assets::rig::Node;
    use frost_core::Schema;

    use super::super::kept::Of;

    /// Hips a metre up, a thigh and a shin half a metre each, the knee a little forward.
    fn leg() -> Rig {
        let node = |name: &str, parent, t| Node {
            name: name.into(),
            parent,
            rest: Local::Parts { t, r: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] },
        };
        let nodes = vec![
            node("hips", None, [0.0, 1.0, 0.0]),
            node("thigh", Some(0), [0.1, 0.0, 0.0]),
            node("shin", Some(1), [0.0, -0.5, 0.05]),
            node("foot", Some(2), [0.0, -0.5, -0.05]),
        ];
        Rig { nodes, ..Default::default() }
    }

    /// The leg's thing at `x` turned a quarter about y, its foot put at `to`.
    fn world(to: [f32; 3], weight: f32) -> (World, Entity) {
        let mut world = World::new();
        let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
        let foot = world.declare(frost_core::foot_schema()).unwrap();
        world.declare(Schema::new("Mesh").field("file", Value::Str(String::new()))).unwrap();
        let thing = world.spawn();
        world.name(thing, "leg").unwrap();
        world.insert(thing, transform).unwrap();
        world.set(thing, transform, "x", Value::F32(3.0)).unwrap();
        let turn = frost_core::quat::fields(frost_core::quat::turn(90.0, 0.0, 0.0));
        for (field, value) in ["qx", "qy", "qz", "qw"].into_iter().zip(turn) {
            world.set(thing, transform, field, Value::F32(value)).unwrap();
        }
        let e = world.spawn();
        world.insert(e, foot).unwrap();
        for (field, value) in [
            ("of", Value::Str("leg".into())),
            ("joint", Value::Str("foot".into())),
            ("x", Value::F32(to[0])),
            ("y", Value::F32(to[1])),
            ("z", Value::F32(to[2])),
            ("weight", Value::F32(weight)),
            ("seen", Value::Bool(true)),
        ] {
            world.set(e, foot, field, value).unwrap();
        }
        (world, thing)
    }

    /// Where the foot is in the world once fitted, and the hips' height in the model.
    fn fitted(to: [f32; 3], weight: f32) -> (V, f64) {
        let rig = leg();
        let (world, thing) = world(to, weight);
        let mut locals = Arc::new(rig.nodes.iter().map(|n| n.rest).collect());
        fit(&rig, &world, (thing, &Of::the(&world, thing)), &[], (Fitted::Hands, None), &mut locals);
        let placed = rig.place(&locals);
        let place = world.place(thing).unwrap();
        let m = wide(&frost_core::Mat4::of(&place).0);
        (point(&m, at(&wide(&placed[3]))), f64::from(placed[0][13]))
    }

    #[test]
    fn a_leg_bends_so_its_foot_lands_where_it_was_put_and_the_body_drops_for_a_low_one() {
        // A step up and forward of where the clip stands it: in reach, the hips stay.
        let (foot, hips) = fitted([3.25, 0.2, 0.1], 1.0);
        assert!(long(sub(foot, [3.25, 0.2, 0.1])) < 1e-4, "{foot:?}");
        assert_eq!(hips, 1.0);
        // A hole 20 cm down: the body drops so the leg reaches.
        let (foot, hips) = fitted([3.0, -0.2, -0.1], 1.0);
        assert!(long(sub(foot, [3.0, -0.2, -0.1])) < 1e-3, "{foot:?}");
        assert!(hips < 0.99, "{hips}");
    }

    #[test]
    fn a_thing_sized_twice_reaches_twice_as_far_and_its_body_stays() {
        let rig = leg();
        let (mut world, thing) = world([0.0; 3], 1.0);
        let transform = world.component("Transform").unwrap();
        for field in ["sx", "sy", "sz"] {
            world.set(thing, transform, field, Value::F32(2.0)).unwrap();
        }
        // The foot put where the clips stand it: nothing to reach, nothing to drop.
        let m = wide(&frost_core::Mat4::of(&world.place(thing).unwrap()).0);
        let rest: Vec<Local> = rig.nodes.iter().map(|n| n.rest).collect();
        let stands = point(&m, at(&wide(&rig.place(&rest)[3])));
        let (foot, joint) = (
            world.component(frost_core::FOOT).unwrap(),
            world.entities(world.component(frost_core::FOOT).unwrap()).next().unwrap(),
        );
        for (field, value) in ["x", "y", "z"].into_iter().zip(stands) {
            world.set(joint, foot, field, Value::F32(value as f32)).unwrap();
        }
        let mut locals = Arc::new(rest.clone());
        fit(&rig, &world, (thing, &Of::the(&world, thing)), &[], (Fitted::Hands, None), &mut locals);
        assert_eq!(f64::from(rig.place(&locals)[0][13]), 1.0, "the hips stay");
    }

    #[test]
    fn half_a_weight_lands_the_foot_halfway_and_none_leaves_the_clips_pose() {
        let (rest, _) = fitted([3.0, 0.0, -0.1], 0.0);
        assert!(long(sub(rest, [3.0, 0.0, -0.1])) < 1e-6, "{rest:?}");
        let (foot, _) = fitted([3.2, 0.2, -0.1], 0.5);
        let half = add(rest, sub([3.2, 0.2, -0.1], rest), 0.5);
        assert!(long(sub(foot, half)) < 1e-4, "{foot:?} {half:?}");
        let rig = leg();
        let (world, thing) = world([3.2, 0.2, 0.0], 0.0);
        let mut locals = Arc::new(rig.nodes.iter().map(|n| n.rest).collect());
        fit(&rig, &world, (thing, &Of::the(&world, thing)), &[], (Fitted::Hands, None), &mut locals);
        let rest: Vec<Local> = rig.nodes.iter().map(|n| n.rest).collect();
        assert_eq!(*locals, rest, "a weight of 0 is no fit at all");
    }
}
