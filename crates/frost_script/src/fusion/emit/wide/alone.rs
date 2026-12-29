//! A value a turn names for the one step after it is that step's own: `float x = xs[i];
//! float y = x * 2; ys[i] = y;` is `ys[i] = xs[i] * 2`, of which a loop may do more vectors a
//! turn (`turns.rs`). A step reads what it reads before it writes, and nothing is between
//! the two, so every number is read when it was, and each is worked out once as it was.
use super::shape::{Node, Step};

impl Node {
    /// How often it reads the local `held`.
    fn gets(&self, held: u32) -> usize {
        match self {
            Node::Get(lo, hi) => usize::from(*lo == held || *hi == held),
            Node::Wider(_, of) => usize::from(*of == held),
            Node::Load(_) | Node::Counter | Node::Element(_) | Node::Gather(..) => 0,
            Node::One(_, of) | Node::Shift(_, of, _) | Node::Narrower(_, of, _) | Node::Each(_, of, _) => {
                of.gets(held)
            }
            Node::Two(_, left, right) => left.gets(held) + right.gets(held),
            Node::Pick(yes, no, truth) => yes.gets(held) + no.gets(held) + truth.gets(held),
        }
    }

    /// The place that reads the one vector `held`, unless it reads it to make a pair of it.
    fn at(&mut self, held: u32) -> Option<&mut Node> {
        if matches!(self, Node::Get(lo, hi) if *lo == held && *hi == held) {
            return Some(self);
        }
        match self {
            Node::One(_, of) | Node::Shift(_, of, _) | Node::Narrower(_, of, _) | Node::Each(_, of, _) => {
                of.at(held)
            }
            Node::Two(_, left, right) => left.at(held).or_else(|| right.at(held)),
            Node::Pick(yes, no, truth) => yes.at(held).or_else(|| no.at(held)).or_else(|| truth.at(held)),
            _ => None,
        }
    }
}

/// The steps of a turn that writes arrays, each value read once put where it is read. A turn
/// with a step of any other kind is left as it is: such a step may name a local in its own way.
/// `sums` are the locals kept from turn to turn.
pub(super) fn alone(steps: &mut Vec<Step>, sums: &[(String, u32)]) {
    fn of(step: &Step) -> Option<&Node> {
        match step {
            Step::Hold(_, _, node) | Step::Store(_, node) | Step::Put(_, node) => Some(node),
            _ => None,
        }
    }
    let plain = |step: &Step| of(step).is_some() || matches!(step, Step::Changed(_));
    if !steps.iter().all(plain) || !steps.iter().any(|step| matches!(step, Step::Put(..))) {
        return;
    }
    for at in (0..steps.len().saturating_sub(1)).rev() {
        let Step::Hold(held, None, _) = steps[at] else { continue };
        let read: usize = steps.iter().filter_map(of).map(|node| node.gets(held)).sum();
        if read != 1 || sums.iter().any(|(_, sum)| *sum == held) {
            continue;
        }
        let (before, after) = steps.split_at_mut(at + 1);
        let (Step::Hold(_, _, value), Step::Hold(_, _, node) | Step::Store(_, node) | Step::Put(_, node)) =
            (&mut before[at], &mut after[0])
        else {
            continue;
        };
        let Some(place) = node.at(held) else { continue };
        *place = std::mem::replace(value, Node::Counter);
        steps.remove(at);
    }
}
