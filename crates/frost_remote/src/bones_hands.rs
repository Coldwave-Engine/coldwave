//! The arms bent to what the hands hold (`Hand`; `frost_core::hands`), after the legs.
//!
//! A hand's point is worked out here, each time the pose is: on the thing it holds as that
//! thing is placed at that moment. One that hangs from this same body (from the other hand,
//! say) is read off the pose in work, so hands whose hold hangs from the body go after the
//! rest. One that hangs from another body is read there with its feet on the ground and
//! before that one's own hands: two bodies may hold each other, and the reading ends.
//!
//! The wrist stays as the pose holds it to the forearm, so the forearm and the hand move as
//! one and the reach is to the mark in the palm; or it takes the turn the `Hand` says, and
//! the reach is to where the wrist is then. A target out of reach straightens the arm, and
//! `stretch` lengthens both bones by the same share.

use frost_assets::rig::{Local, Rig};
use frost_core::{Entity, Fitted, Mat4, Place, Value, World, Written};

use super::{bend, inverse, long, part, point, stands, sub, wide, Bent, Limb, Q, V};

/// One hand: its limb, the node in it that is held to the point, what holds it there and how
/// (the fields of its `Hand`).
pub(super) struct Hand {
    limb: Limb,
    mark: usize,
    to: Option<Entity>,
    on: String,
    point: Place,
    turned: bool,
    weight: f64,
    elbow: f64,
    stretch: f64,
}

/// Those of a thing's `hands` that hold something.
pub(super) fn hands(rig: &Rig, world: &World, hands: &[Entity]) -> Vec<Hand> {
    let Some(hand) = frost_core::hand(world) else { return Vec::new() };
    let hold = |&e: &Entity| {
        let number = |field| match world.get(e, hand, field) {
            Ok(Value::F32(n)) => f64::from(n),
            _ => 0.0,
        };
        let word = |field| super::super::text(world, e, frost_core::HAND, field);
        // One that is wrong is left out: `check_hands` tells what of it.
        let weight = if number("ease") > 0.0 { number("held") } else { number("weight") }.clamp(0.0, 1.0);
        let (to, on) = (word("to"), word("on"));
        let thing = world.named(&to);
        if weight.is_nan() || weight <= 0.0 || (thing.is_none() && !(to.is_empty() && on.is_empty())) {
            return None;
        }
        let ([top, middle, end], mark) = super::super::limb(rig, &word("joint"), &word("mark")).ok()?;
        let turn = ["qx", "qy", "qz", "qw"].map(number);
        Some(Hand {
            limb: Limb { top, middle, end },
            mark,
            to: thing,
            on,
            point: Place {
                at: ["x", "y", "z"].map(number),
                turn: frost_core::quat::unit(turn),
                scale: [1.0; 3],
            },
            turned: turn != [0.0; 4],
            weight,
            elbow: number("elbow").to_radians(),
            stretch: number("stretch"),
        })
    };
    hands.iter().filter_map(hold).collect()
}

impl Hand {
    /// Whether bending this arm may move `node`: one of the arm, or carried by it.
    pub(super) fn moves(&self, rig: &Rig, node: usize) -> bool {
        // A model's nodes are a tree; as many steps up as it has nodes end in any file.
        let above = std::iter::successors(Some(node), |&node| rig.nodes[node].parent);
        above.take(rig.nodes.len()).any(|node| node == self.limb.top)
    }

    /// Where the hand's mark goes and how it is turned there, in the model of `body` as
    /// `placed` has it, and whether what it holds hangs from that body.
    fn goal(
        &self,
        rig: &Rig,
        world: &World,
        (body, stood): (Entity, &Place),
        written: &[Written],
        placed: &[[f32; 16]],
    ) -> Option<(Place, bool)> {
        let own = |name: &str| super::super::node(rig, name).ok().map(|node| Mat4(placed[node]).place());
        let read = |up: Entity, name: &str| match up == body {
            true => own(name),
            false => {
                let rig = world.skeleton_of(up).ok()?;
                rig.joint_fitted(world, up, name, written, Fitted::Feet).ok()
            }
        };
        let (mut place, inside) = match self.to {
            None => (Place::ORIGIN, false),
            Some(to) if to == body => (Place::ORIGIN, true),
            Some(to) => world.place_under(to, Some(body), written, read)?,
        };
        if let (Some(to), false) = (self.to, self.on.is_empty()) {
            place = place.compose(&read(to, &self.on)?);
        }
        let place = place.compose(&self.point);
        if inside {
            return Some((place, true));
        }
        let turn = frost_core::quat::mul(super::conj(stood.turn), place.turn);
        Some((Place { at: point(&inverse(&wide(&Mat4::of(stood).0)), place.at), turn, ..place }, false))
    }
}

/// Bends the arms of `body`, which stands at its place, so its `hands` are on what they hold.
pub(super) fn hold(
    rig: &Rig,
    world: &World,
    body: (Entity, &Place),
    written: &[Written],
    hands: Vec<Hand>,
    locals: &mut [Local],
    placed: &mut [[f32; 16]],
) {
    // Those whose hold hangs from the body wait for the hands it may hang from.
    let mut later = Vec::new();
    for hand in hands {
        match hand.goal(rig, world, body, written, placed) {
            Some((goal, false)) => reach(rig, &hand, &goal, locals, placed),
            Some((_, true)) => later.push(hand),
            None => {}
        }
    }
    for hand in later {
        if let Some((goal, _)) = hand.goal(rig, world, body, written, placed) {
            reach(rig, &hand, &goal, locals, placed);
        }
    }
}

/// Bends one arm so its mark is at `goal`, as far as its weight.
fn reach(rig: &Rig, hand: &Hand, goal: &Place, locals: &mut [Local], placed: &mut [[f32; 16]]) {
    let Limb { top, middle, end } = hand.limb;
    let mark = stands(placed, hand.mark);
    let mut to = super::add(mark, sub(goal.at, mark), hand.weight);
    let mut tip = hand.mark;
    let mut held: Option<Q> = None;
    if hand.turned {
        // The wrist goes where the turned hand has its mark on the point.
        let turn = Mat4(placed[hand.mark]).place().turn;
        let way = frost_core::quat::mul(goal.turn, super::conj(turn));
        let way = part(if way[3] < 0.0 { way.map(|n| -n) } else { way }, hand.weight);
        to = sub(to, frost_core::quat::rotate(way, sub(mark, stands(placed, end))));
        (tip, held) = (end, Some(way));
    }
    if !to.iter().all(|n| n.is_finite()) {
        return;
    }
    let far = lengthened([top, middle, end, tip].map(|node| stands(placed, node)), to, hand.stretch);
    if far > 1.0 {
        for node in [middle, end] {
            if let Local::Parts { t, .. } = &mut locals[node] {
                *t = t.map(|n| (f64::from(n) * far) as f32);
            }
        }
        rig.place_again(locals, middle, placed);
    }
    // The elbow stays on the side the pose has it: that way goes with the line from the
    // shoulder to the hand. A straight arm bends down, one that reaches up or down to the
    // model's back.
    let [a, b, c] = [top, middle, tip].map(|node| stands(placed, node));
    let (line, way, bent) = (sub(c, a), sub(to, a), sub(b, a));
    let off = super::add(bent, line, -super::dot(bent, line) / super::dot(line, line).max(1e-12));
    let side = match long(off) > 1e-3 * long(bent) {
        true => frost_core::quat::rotate(super::from_to(line, way), off),
        false => [0.0; 3],
    };
    let straight = if way[1].abs() < 0.9 * long(way) { [0.0, -1.0, 0.0] } else { [0.0, 0.0, -1.0] };
    let round = hand.elbow * hand.weight;
    bend(rig, locals, placed, hand.limb, tip, to, &Bent { side, straight, round, held });
}

/// How many times as long both bones are for the limb through `a`, `b` and `c`, which carries
/// its tip, to reach `to` when straight: 1 within reach, and `most` beyond that.
fn lengthened([a, b, c, tip]: [V; 4], to: V, most: f64) -> f64 {
    let (upper, lower, carried) = (long(sub(b, a)), sub(c, b), sub(tip, c));
    let far = long(sub(to, a));
    let mut times = 1.0;
    // Newton's steps on a sum that is all but a straight line in `times`.
    for _ in 0..4 {
        let below = super::add(carried, lower, times);
        let (short, slope) =
            (far - upper * times - long(below), upper + super::dot(below, lower) / long(below));
        if !(short > 0.0 || times > 1.0) || slope <= 0.0 || !slope.is_finite() {
            break;
        }
        times += short / slope;
    }
    times.min(most).max(1.0)
}

#[cfg(test)]
#[path = "bones_hands_tests.rs"]
mod tests;
