//! What a model's joints are: its hips, its spine, its head, each arm and each leg, by the
//! roles a clip made for another skeleton is carried over by ([`super::Rig::fit`]).
//!
//! The roles are guessed from the joints' names and where they hang, for the conventions
//! bought and exported characters come in (Mixamo, the Unreal mannequin, Blender's Rigify,
//! VRM, KayKit, Quaternius), and a rig file beside the model says the ones the guess gets
//! wrong (`NAME.rig.toml` beside `NAME.glb`; `rig/file.rs` reads it). A four-legged body has
//! the same roles: its front legs are its arms (shoulder, upper arm, lower arm, hand), its
//! hind legs its legs, and it has a tail.

use super::Rig;

/// The limbs, in the order of [`Roles::limbs`].
pub const LIMBS: [&str; 4] = ["left arm", "right arm", "left leg", "right leg"];
/// The fingers of a hand, in the order of [`Roles::fingers`].
pub const FINGERS: [&str; 5] = ["thumb", "index", "middle", "ring", "little"];

/// What kind of body a rig is: which of its limbs stand on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// Two legs on the ground, two arms free.
    Humanoid,
    /// Four legs on the ground: the arms are the front ones.
    Quadruped,
}

impl Family {
    /// Its name in a rig file.
    pub fn name(self) -> &'static str {
        match self {
            Family::Humanoid => "humanoid",
            Family::Quadruped => "quadruped",
        }
    }
}

/// One arm or leg, its joints by node: the shoulder (an arm's; a leg has none), the upper
/// and the lower bone, the end (hand or foot) and the tip (the toes; a hand has none).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Limb {
    /// The shoulder.
    pub base: Option<usize>,
    /// The upper arm or leg.
    pub upper: Option<usize>,
    /// The lower arm or leg.
    pub lower: Option<usize>,
    /// The hand or the foot.
    pub end: Option<usize>,
    /// The toes.
    pub tip: Option<usize>,
}

/// A rig's joints by role, each by its node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roles {
    /// Which limbs stand on the ground.
    pub family: Family,
    /// The joint above the hips that carries the whole body, where there is one.
    pub root: Option<usize>,
    /// The hips.
    pub hips: Option<usize>,
    /// The spine, from the hips up to the chest.
    pub spine: Vec<usize>,
    /// The neck, from the chest up.
    pub neck: Vec<usize>,
    /// The head.
    pub head: Option<usize>,
    /// The tail, from its base.
    pub tail: Vec<usize>,
    /// The limbs ([`LIMBS`]).
    pub limbs: [Limb; 4],
    /// Each hand's fingers ([`FINGERS`]), each from its base: the left's, the right's.
    pub fingers: [[Vec<usize>; 5]; 2],
    /// The joints that share a limb bone's roll along it (twist bones), each with the limb
    /// ([`LIMBS`]) and whether it hangs from the lower bone.
    pub twists: Vec<(usize, usize, bool)>,
}

/// A name in pieces: lower case, cut where a letter meets a digit, a capital follows a
/// small letter, or anything else stands between.
fn pieces(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut last: Option<char> = None;
    for c in name.chars() {
        let cut = match last {
            None => true,
            Some(before) => {
                !c.is_ascii_alphanumeric()
                    || !before.is_ascii_alphanumeric()
                    || (c.is_ascii_digit() != before.is_ascii_digit())
                    || (c.is_ascii_uppercase() && before.is_ascii_lowercase())
            }
        };
        if c.is_ascii_alphanumeric() {
            match (cut, out.last_mut()) {
                (false, Some(piece)) => piece.push(c.to_ascii_lowercase()),
                _ => out.push(c.to_ascii_lowercase().to_string()),
            }
        }
        last = Some(c);
    }
    out
}

/// What a joint's name says of it.
#[derive(Clone, Debug, Default)]
struct Named {
    /// 0 left, 1 right.
    side: Option<usize>,
    /// Whether it says it is of the front legs (true) or the hind ones (false).
    front: Option<bool>,
    /// Its words run together, without its side, numbers and a rig's prefix.
    word: String,
    /// Its first number.
    number: Option<u32>,
    /// A helper the skin does not follow as a bone of the body: a control, a target, a slot.
    helper: bool,
    /// A bone that shares a roll.
    twist: bool,
}

const PREFIXES: [&str; 12] =
    ["def", "mixamorig", "bip", "bip01", "bip001", "j", "bn", "jnt", "joint", "bone", "c", "b"];
const HELPERS: [&str; 16] = [
    "ik", "fk", "pole", "target", "control", "ctrl", "slot", "socket", "helper", "end", "org", "mch", "leaf",
    "nub", "offset", "attach",
];

fn named(name: &str) -> Named {
    let mut said = Named::default();
    for piece in pieces(name) {
        let piece = piece.as_str();
        match piece {
            "left" | "l" => said.side = Some(0),
            "right" | "r" => said.side = Some(1),
            "fl" | "fr" | "bl" | "br" | "hl" | "hr" | "rl" | "rr" => {
                said.front = Some(piece.starts_with('f'));
                said.side = Some(usize::from(piece.ends_with('r')));
            }
            "front" => said.front = Some(true),
            "hind" | "rear" | "back" => said.front = Some(false),
            "twist" | "roll" => said.twist = true,
            _ if piece.as_bytes()[0].is_ascii_digit() => {
                said.number = said.number.or_else(|| piece.parse().ok());
            }
            _ if HELPERS.contains(&piece) || piece.ends_with("slot") => said.helper = true,
            _ if PREFIXES.contains(&piece) && said.word.is_empty() => {}
            _ => said.word += piece,
        }
    }
    said
}

/// The part of a limb a word names: 0 the shoulder, 1 the upper bone, 2 the lower, 3 the
/// end, 4 the tip; and whether the word is an arm's (true), a leg's (false) or either's.
fn part(word: &str) -> Option<(usize, Option<bool>)> {
    Some(match word {
        "shoulder" | "clavicle" | "collar" | "scapula" => (0, Some(true)),
        "upperarm" | "arm" | "uparm" | "humerus" => (1, Some(true)),
        "forearm" | "lowerarm" | "elbow" | "radius" => (2, Some(true)),
        "hand" | "wrist" | "palm" => (3, Some(true)),
        "upleg" | "upperleg" | "thigh" | "femur" => (1, Some(false)),
        "leg" | "lowerleg" | "calf" | "shin" | "knee" | "tibia" => (2, Some(false)),
        "foot" | "ankle" | "hock" => (3, Some(false)),
        "paw" => (3, None),
        "toe" | "toes" | "toebase" | "ball" => (4, Some(false)),
        _ => return None,
    })
}

impl Rig {
    fn is_under(&self, mut node: usize, above: usize) -> bool {
        for _ in 0..64 {
            match self.nodes[node].parent {
                Some(up) if up == above => return true,
                Some(up) => node = up,
                None => return false,
            }
        }
        false
    }

    /// The nodes from `node` up to the top, itself first.
    fn line(&self, node: usize) -> Vec<usize> {
        let mut line = vec![node];
        while let Some(up) = self.nodes[*line.last().expect("one")].parent {
            if line.len() > 64 {
                break;
            }
            line.push(up);
        }
        line
    }

    /// The nearest node both are under or are.
    fn meet(&self, a: usize, b: usize) -> Option<usize> {
        let other = self.line(b);
        self.line(a).into_iter().find(|at| other.contains(at))
    }

    /// The joints on the way from `from` to `to`, neither taken: up to where they meet and
    /// down again.
    fn between(&self, from: usize, to: usize, bones: &[usize]) -> Vec<usize> {
        let Some(meet) = self.meet(from, to) else { return Vec::new() };
        let (up, down) = (self.line(from), self.line(to));
        let rise = up.iter().take_while(|at| **at != meet).skip(1);
        let fall: Vec<usize> = down.iter().take_while(|at| **at != meet).skip(1).copied().collect();
        let top = (meet != from && meet != to).then_some(meet);
        rise.copied().chain(top).chain(fall.into_iter().rev()).filter(|at| bones.contains(at)).collect()
    }

    /// The roles of this rig's joints, guessed from their names and where they hang.
    pub fn roles(&self) -> Roles {
        self.roles_with(&|_| {})
    }

    /// [`Rig::roles`], with what a rig file says (`told` writes it over the guess): once
    /// before what follows from the limbs and the hips is worked out, so that it follows
    /// from what was said, and once after, so that what was said stands.
    pub(crate) fn roles_with(&self, told: &dyn Fn(&mut Roles)) -> Roles {
        let bones = match self.skins.is_empty() {
            true => (0..self.nodes.len()).collect(),
            false => self.bones(),
        };
        let said: Vec<(usize, Named)> =
            bones.iter().map(|at| (*at, named(&self.nodes[*at].name))).filter(|(_, n)| !n.helper).collect();
        let depth = |at: usize| self.line(at).len();
        let mut limbs: [Limb; 4] = Default::default();
        // Numbered runs first (`FrontLeg.01.L`, `HindLeg.02.R`): a limb's bones in order.
        for (limb, slot) in limbs.iter_mut().enumerate() {
            let (side, arm) = (limb % 2, limb < 2);
            let mut run: Vec<(u32, usize)> = said
                .iter()
                .filter(|(_, n)| {
                    n.side == Some(side)
                        && !n.twist
                        && n.front == Some(arm)
                        && matches!(n.word.as_str(), "leg")
                })
                .filter_map(|(at, n)| Some((n.number?, *at)))
                .collect();
            run.sort_unstable();
            if run.len() >= 3 {
                (slot.upper, slot.lower, slot.end) = (Some(run[0].1), Some(run[1].1), Some(run[2].1));
                slot.tip = run.get(3).map(|(_, at)| *at);
            }
        }
        // Then each part by its word: the one nearest the top of those that say it.
        for (limb, slot) in limbs.iter_mut().enumerate() {
            let (side, arm) = (limb % 2, limb < 2);
            let find = |wanted: usize| {
                said.iter()
                    .filter(|(_, n)| n.side == Some(side) && !n.twist)
                    .filter(|(_, n)| match (part(&n.word), n.front) {
                        // A four-legged body's front legs say a leg's words.
                        (Some((at, _)), Some(front)) => at == wanted && front == arm,
                        (Some((at, of)), None) => at == wanted && of.is_none_or(|of| of == arm),
                        _ => false,
                    })
                    .map(|(at, _)| *at)
                    .min_by_key(|at| (depth(*at), *at))
            };
            let fields = [&mut slot.base, &mut slot.upper, &mut slot.lower, &mut slot.end, &mut slot.tip];
            for (wanted, field) in fields.into_iter().enumerate() {
                if field.is_none() && (wanted > 0 || arm) {
                    *field = find(wanted);
                }
            }
        }
        let mut roles = Roles {
            family: Family::Humanoid,
            root: None,
            hips: None,
            spine: Vec::new(),
            neck: Vec::new(),
            head: None,
            tail: Vec::new(),
            limbs,
            fingers: Default::default(),
            twists: Vec::new(),
        };
        let by_word = |words: &[&str]| {
            said.iter()
                .filter(|(_, n)| n.side.is_none() && words.contains(&n.word.as_str()))
                .map(|(at, _)| *at)
                .min_by_key(|at| (depth(*at), *at))
        };
        roles.hips = by_word(&["hips", "hip", "pelvis"]);
        roles.head = by_word(&["head"]);
        told(&mut roles);
        self.settle(&mut roles, &bones);
        let mut tail: Vec<usize> =
            said.iter().filter(|(_, n)| n.word.starts_with("tail")).map(|(at, _)| *at).collect();
        tail.sort_by_key(|at| (depth(*at), *at));
        roles.tail = tail;
        for (hand, fingers) in roles.fingers.iter_mut().enumerate() {
            let Some(end) = roles.limbs[hand].end else { continue };
            for (finger, joints) in fingers.iter_mut().enumerate() {
                let words: &[&str] = match finger {
                    0 => &["thumb"],
                    1 => &["index"],
                    2 => &["middle", "mid"],
                    3 => &["ring"],
                    _ => &["pinky", "little"],
                };
                let mut found: Vec<usize> = said
                    .iter()
                    .filter(|(at, n)| words.iter().any(|w| n.word.contains(w)) && self.is_under(*at, end))
                    .map(|(at, _)| *at)
                    .collect();
                found.sort_by_key(|at| (depth(*at), *at));
                *joints = found;
            }
        }
        told(&mut roles);
        roles
    }

    /// Fills what follows from the limbs and the hips a rig has: a limb's missing bones from
    /// those found, the hips where the legs meet, the spine and the neck between hips, arms
    /// and head, the root, the twist bones, and the family. Called again once a rig file has
    /// said its own, which are kept.
    fn settle(&self, roles: &mut Roles, bones: &[usize]) {
        let joint_above = |at: usize| self.bone_above(at, bones);
        let only_child = |at: usize| {
            let mut under = bones.iter().copied().filter(|b| self.nodes[*b].parent == Some(at));
            under.next().filter(|_| under.next().is_none())
        };
        for limb in &mut roles.limbs {
            // A bone the names left out, from the one under it or over it.
            if limb.lower.is_none() {
                limb.lower = limb.end.and_then(joint_above).filter(|at| Some(*at) != limb.upper);
            }
            if limb.upper.is_none() {
                limb.upper = limb.lower.and_then(joint_above);
            }
            if limb.end.is_none() {
                limb.end = limb.lower.and_then(only_child);
            }
            if limb.tip.is_none() {
                limb.tip = limb.end.and_then(only_child);
            }
            // Each under the one before, or it is not that limb's.
            let under = |low: Option<usize>, high: Option<usize>| match (low, high) {
                (Some(low), Some(high)) => self.is_under(low, high),
                _ => true,
            };
            if !under(limb.lower, limb.upper) {
                limb.lower = None;
            }
            if !under(limb.end, limb.lower.or(limb.upper)) {
                limb.end = None;
            }
            if !under(limb.tip, limb.end) {
                limb.tip = None;
            }
            if !under(limb.upper, limb.base) {
                limb.base = None;
            }
        }
        let top = |limb: &Limb| limb.base.or(limb.upper);
        if roles.hips.is_none() {
            if let (Some(left), Some(right)) = (roles.limbs[2].upper, roles.limbs[3].upper) {
                roles.hips = self.meet(left, right).filter(|at| bones.contains(at));
            }
        }
        let chest = match (top(&roles.limbs[0]), top(&roles.limbs[1])) {
            (Some(left), Some(right)) => self.meet(left, right).filter(|at| bones.contains(at)),
            _ => None,
        };
        if let Some(hips) = roles.hips {
            let chest = chest.filter(|chest| *chest != hips);
            if roles.spine.is_empty() {
                let to = chest.or(roles.head);
                roles.spine = to.map_or_else(Vec::new, |to| self.between(hips, to, bones));
                roles.spine.extend(chest);
            }
            if roles.neck.is_empty() {
                if let (Some(head), Some(from)) = (roles.head, chest) {
                    roles.neck = self.between(from, head, bones);
                }
            }
            if roles.root.is_none() {
                roles.root = joint_above(hips).filter(|at| !roles.spine.contains(at));
            }
        }
        roles.spine.retain(|at| Some(*at) != roles.head && !roles.neck.contains(at));
        roles.twists.clear();
        for at in bones {
            let (Some(above), true) = (self.nodes[*at].parent, named(&self.nodes[*at].name).twist) else {
                continue;
            };
            for (limb, bone) in roles.limbs.iter().enumerate() {
                if bone.upper == Some(above) || bone.lower == Some(above) {
                    roles.twists.push((*at, limb, bone.lower == Some(above)));
                }
            }
        }
        // Four on the ground: the names said front and hind, or the hands rest as low as the feet.
        let front = bones.iter().any(|at| named(&self.nodes[*at].name).front.is_some());
        let rest = self.pose(None, 0.0);
        let height = |at: Option<usize>| at.map(|at| rest[at][13]);
        let low = |limb: usize| height(roles.limbs[limb].tip.or(roles.limbs[limb].end));
        let hands_down = match (low(0), low(1), low(2), low(3), height(roles.hips)) {
            (Some(a), Some(b), Some(c), Some(d), Some(hips)) => {
                let floor = c.min(d);
                (a + b) / 2.0 - floor < 0.35 * (hips - floor)
            }
            _ => false,
        };
        if front || hands_down {
            roles.family = Family::Quadruped;
        }
    }
}

impl Roles {
    /// Every role that has one joint, by its name in a rig file, with the joint.
    pub fn singles(&self) -> Vec<(String, Option<usize>)> {
        let mut out = vec![
            ("root".to_owned(), self.root),
            ("hips".to_owned(), self.hips),
            ("head".to_owned(), self.head),
        ];
        for (limb, bone) in self.limbs.iter().enumerate() {
            let side = ["left", "right"][limb % 2];
            let parts: [(&str, Option<usize>); 5] = match limb < 2 {
                true => [
                    ("shoulder", bone.base),
                    ("upper_arm", bone.upper),
                    ("lower_arm", bone.lower),
                    ("hand", bone.end),
                    ("", None),
                ],
                false => [
                    ("", None),
                    ("upper_leg", bone.upper),
                    ("lower_leg", bone.lower),
                    ("foot", bone.end),
                    ("toes", bone.tip),
                ],
            };
            out.extend(
                parts
                    .into_iter()
                    .filter(|(part, _)| !part.is_empty())
                    .map(|(part, at)| (format!("{side}_{part}"), at)),
            );
        }
        out
    }

    /// Every role that is a run of joints, by its name in a rig file, with the joints.
    pub fn runs(&self) -> Vec<(String, &Vec<usize>)> {
        let mut out = vec![
            ("spine".to_owned(), &self.spine),
            ("neck".to_owned(), &self.neck),
            ("tail".to_owned(), &self.tail),
        ];
        for (hand, fingers) in self.fingers.iter().enumerate() {
            for (finger, joints) in fingers.iter().enumerate() {
                out.push((format!("{}_{}", ["left", "right"][hand], FINGERS[finger]), joints));
            }
        }
        out
    }

    /// Says the role `role` (its key in a rig file) is `joints`: none clears it. A role of
    /// one joint takes the first.
    pub(crate) fn set(&mut self, role: &str, joints: &[usize]) {
        let one = joints.first().copied();
        match role {
            "root" => self.root = one,
            "hips" => self.hips = one,
            "head" => self.head = one,
            "spine" => self.spine = joints.to_vec(),
            "neck" => self.neck = joints.to_vec(),
            "tail" => self.tail = joints.to_vec(),
            _ => {
                let Some((side, part)) = role.split_once('_') else { return };
                let side = usize::from(side == "right");
                if let Some(finger) = FINGERS.iter().position(|finger| *finger == part) {
                    self.fingers[side][finger] = joints.to_vec();
                    return;
                }
                let (arm, leg) = self.limbs.split_at_mut(2);
                let (arm, leg) = (&mut arm[side], &mut leg[side]);
                match part {
                    "shoulder" => arm.base = one,
                    "upper_arm" => arm.upper = one,
                    "lower_arm" => arm.lower = one,
                    "hand" => arm.end = one,
                    "upper_leg" => leg.upper = one,
                    "lower_leg" => leg.lower = one,
                    "foot" => leg.end = one,
                    "toes" => leg.tip = one,
                    _ => {}
                }
            }
        }
    }

    /// The roles as a rig file would say them, one a line: what was guessed, for a person
    /// to read and to write the ones that are wrong.
    pub fn said(&self, rig: &Rig) -> String {
        let name = |at: usize| format!("{:?}", rig.nodes[at].name);
        let mut out = format!("family = \"{}\"\n", self.family.name());
        for (role, at) in self.singles() {
            if let Some(at) = at {
                out += &format!("{role} = {}\n", name(at));
            }
        }
        for (role, joints) in self.runs() {
            if !joints.is_empty() {
                let names: Vec<String> = joints.iter().map(|at| name(*at)).collect();
                out += &format!("{role} = [{}]\n", names.join(", "));
            }
        }
        out
    }

    /// The roles `other` has a joint for and this has none: what a clip of `other`'s model
    /// moves and this model cannot follow. Fingers are said once a hand.
    pub fn lacks(&self, other: &Roles) -> Vec<String> {
        let mut out: Vec<String> = self
            .singles()
            .into_iter()
            .zip(other.singles())
            .filter(|((role, own), (_, theirs))| own.is_none() && theirs.is_some() && role != "root")
            .map(|((role, _), _)| role)
            .collect();
        for (role, (own, theirs)) in [
            ("spine", (&self.spine, &other.spine)),
            ("neck", (&self.neck, &other.neck)),
            ("tail", (&self.tail, &other.tail)),
        ] {
            if own.is_empty() && !theirs.is_empty() {
                out.push(role.to_owned());
            }
        }
        for hand in 0..2 {
            let any = |roles: &Roles| roles.fingers[hand].iter().any(|joints| !joints.is_empty());
            if !any(self) && any(other) {
                out.push(format!("{}_fingers", ["left", "right"][hand]));
            }
        }
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::{Local, Node, Skin};
    use super::*;

    /// A rig of joints by name and parent, each a step from its parent: `(name, parent, at)`.
    pub(crate) fn rig(joints: &[(&str, Option<usize>, [f32; 3])]) -> Rig {
        let nodes = joints
            .iter()
            .map(|(name, parent, t)| Node {
                name: (*name).to_owned(),
                parent: *parent,
                rest: Local::Parts { t: *t, r: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] },
            })
            .collect::<Vec<_>>();
        let skin =
            Skin { joints: (0..nodes.len()).collect(), inverse: vec![super::super::IDENTITY; nodes.len()] };
        Rig { nodes, skins: vec![skin], ..Default::default() }
    }

    fn names(rig: &Rig, roles: &Roles) -> String {
        roles.said(rig)
    }

    #[test]
    fn names_are_cut_into_their_words_whatever_the_convention() {
        assert_eq!(pieces("mixamorig:LeftUpLeg"), ["mixamorig", "left", "up", "leg"]);
        assert_eq!(pieces("DEF-upper_arm.L.001"), ["def", "upper", "arm", "l", "001"]);
        assert_eq!(pieces("lowerarm_twist_01_l"), ["lowerarm", "twist", "01", "l"]);
        assert_eq!(pieces("LeftHandIndex1"), ["left", "hand", "index", "1"]);
        let said = named("J_Bip_L_UpperArm");
        assert_eq!((said.side, said.word.as_str()), (Some(0), "upperarm"));
        let said = named("thigh_fr");
        assert_eq!((said.side, said.front, said.word.as_str()), (Some(1), Some(true), "thigh"));
        assert!(named("IK-foot.l").helper && named("handslot.r").helper && named("Head_end").helper);
        assert!(named("upperarm_twist_01_r").twist);
    }

    #[test]
    fn a_mixamo_style_skeleton_is_guessed_whole() {
        let rig = rig(&[
            ("root", None, [0.0; 3]),
            ("Hips", Some(0), [0.0, 1.0, 0.0]),
            ("Spine", Some(1), [0.0, 0.1, 0.0]),
            ("Spine1", Some(2), [0.0, 0.1, 0.0]),
            ("Spine2", Some(3), [0.0, 0.1, 0.0]),
            ("Neck", Some(4), [0.0, 0.15, 0.0]),
            ("Head", Some(5), [0.0, 0.1, 0.0]),
            ("LeftShoulder", Some(4), [0.06, 0.1, 0.0]),
            ("LeftArm", Some(7), [0.12, 0.0, 0.0]),
            ("LeftForeArm", Some(8), [0.26, 0.0, 0.0]),
            ("LeftHand", Some(9), [0.25, 0.0, 0.0]),
            ("LeftHandIndex1", Some(10), [0.08, 0.0, 0.0]),
            ("LeftHandIndex2", Some(11), [0.03, 0.0, 0.0]),
            ("RightShoulder", Some(4), [-0.06, 0.1, 0.0]),
            ("RightArm", Some(13), [-0.12, 0.0, 0.0]),
            ("RightForeArm", Some(14), [-0.26, 0.0, 0.0]),
            ("RightHand", Some(15), [-0.25, 0.0, 0.0]),
            ("LeftUpLeg", Some(1), [0.1, 0.0, 0.0]),
            ("LeftLeg", Some(17), [0.0, -0.45, 0.0]),
            ("LeftFoot", Some(18), [0.0, -0.45, 0.0]),
            ("LeftToeBase", Some(19), [0.0, -0.08, 0.15]),
            ("RightUpLeg", Some(1), [-0.1, 0.0, 0.0]),
            ("RightLeg", Some(21), [0.0, -0.45, 0.0]),
            ("RightFoot", Some(22), [0.0, -0.45, 0.0]),
            ("RightToeBase", Some(23), [0.0, -0.08, 0.15]),
            ("Cloak1", Some(4), [0.0, 0.0, -0.1]),
        ]);
        let roles = rig.roles();
        assert_eq!(
            names(&rig, &roles),
            "family = \"humanoid\"\nroot = \"root\"\nhips = \"Hips\"\nhead = \"Head\"\n\
             left_shoulder = \"LeftShoulder\"\nleft_upper_arm = \"LeftArm\"\nleft_lower_arm = \"LeftForeArm\"\n\
             left_hand = \"LeftHand\"\nright_shoulder = \"RightShoulder\"\nright_upper_arm = \"RightArm\"\n\
             right_lower_arm = \"RightForeArm\"\nright_hand = \"RightHand\"\nleft_upper_leg = \"LeftUpLeg\"\n\
             left_lower_leg = \"LeftLeg\"\nleft_foot = \"LeftFoot\"\nleft_toes = \"LeftToeBase\"\n\
             right_upper_leg = \"RightUpLeg\"\nright_lower_leg = \"RightLeg\"\nright_foot = \"RightFoot\"\n\
             right_toes = \"RightToeBase\"\nspine = [\"Spine\", \"Spine1\", \"Spine2\"]\nneck = [\"Neck\"]\n\
             left_index = [\"LeftHandIndex1\", \"LeftHandIndex2\"]\n"
        );
    }

    #[test]
    fn unreal_rigify_and_kaykit_names_are_guessed_with_their_twists_and_without_their_controls() {
        // The Unreal mannequin's arm, with its twist bones, and a KayKit arm with a wrist
        // before the hand and controls beside it.
        let unreal = rig(&[
            ("pelvis", None, [0.0, 1.0, 0.0]),
            ("spine_01", Some(0), [0.0, 0.2, 0.0]),
            ("clavicle_l", Some(1), [0.05, 0.2, 0.0]),
            ("upperarm_l", Some(2), [0.15, 0.0, 0.0]),
            ("upperarm_twist_01_l", Some(3), [0.0, 0.0, 0.0]),
            ("lowerarm_l", Some(3), [0.3, 0.0, 0.0]),
            ("lowerarm_twist_01_l", Some(5), [0.14, 0.0, 0.0]),
            ("hand_l", Some(5), [0.27, 0.0, 0.0]),
            ("clavicle_r", Some(1), [-0.05, 0.2, 0.0]),
            ("upperarm_r", Some(8), [-0.15, 0.0, 0.0]),
            ("lowerarm_r", Some(9), [-0.3, 0.0, 0.0]),
            ("hand_r", Some(10), [-0.27, 0.0, 0.0]),
            ("thigh_l", Some(0), [0.1, 0.0, 0.0]),
            ("calf_l", Some(12), [0.0, -0.45, 0.0]),
            ("foot_l", Some(13), [0.0, -0.45, 0.0]),
            ("ball_l", Some(14), [0.0, -0.08, 0.15]),
            ("ik_foot_l", Some(0), [0.1, -0.9, 0.0]),
        ]);
        let roles = unreal.roles();
        assert_eq!(
            roles.limbs[0],
            Limb { base: Some(2), upper: Some(3), lower: Some(5), end: Some(7), tip: None }
        );
        assert_eq!(
            roles.limbs[2],
            Limb { base: None, upper: Some(12), lower: Some(13), end: Some(14), tip: Some(15) }
        );
        assert_eq!(roles.twists, [(4, 0, false), (6, 0, true)]);
        assert_eq!((roles.hips, &roles.spine[..]), (Some(0), &[1][..]));
        let rigify = rig(&[
            ("DEF-spine", None, [0.0, 1.0, 0.0]),
            ("DEF-spine.001", Some(0), [0.0, 0.1, 0.0]),
            ("DEF-thigh.L", Some(0), [0.1, 0.0, 0.0]),
            ("DEF-thigh.L.001", Some(2), [0.0, -0.2, 0.0]),
            ("DEF-shin.L", Some(3), [0.0, -0.2, 0.0]),
            ("DEF-foot.L", Some(4), [0.0, -0.4, 0.0]),
            ("DEF-toe.L", Some(5), [0.0, -0.1, 0.1]),
            ("DEF-thigh.R", Some(0), [-0.1, 0.0, 0.0]),
            ("DEF-shin.R", Some(7), [0.0, -0.4, 0.0]),
            ("DEF-foot.R", Some(8), [0.0, -0.4, 0.0]),
            ("MCH-foot_roll.R", Some(8), [0.0, -0.4, 0.0]),
        ]);
        let roles = rigify.roles();
        assert_eq!(roles.hips, Some(0), "no joint says hips: where the legs meet");
        assert_eq!(
            roles.limbs[2],
            Limb { base: None, upper: Some(2), lower: Some(4), end: Some(5), tip: Some(6) }
        );
        assert_eq!(roles.limbs[3].end, Some(9));
        let kaykit = rig(&[
            ("hips", None, [0.0, 0.4, 0.0]),
            ("chest", Some(0), [0.0, 0.3, 0.0]),
            ("upperarm.l", Some(1), [0.2, 0.1, 0.0]),
            ("lowerarm.l", Some(2), [0.24, 0.0, 0.0]),
            ("wrist.l", Some(3), [0.26, 0.0, 0.0]),
            ("hand.l", Some(4), [0.07, 0.0, 0.0]),
            ("handslot.l", Some(5), [0.1, 0.0, 0.0]),
            ("handIK.l", Some(0), [0.7, 0.4, 0.0]),
        ]);
        let arm = &kaykit.roles().limbs[0];
        assert_eq!(
            (arm.upper, arm.lower, arm.end),
            (Some(2), Some(3), Some(4)),
            "the wrist is where the hand begins"
        );
    }

    #[test]
    fn a_four_legged_body_has_the_same_roles_its_front_legs_its_arms() {
        let dog = rig(&[
            ("hips", None, [0.0, 0.5, -0.3]),
            ("chest", Some(0), [0.0, 0.0, 0.6]),
            ("head", Some(1), [0.0, 0.2, 0.2]),
            ("thigh_fl", Some(1), [0.1, 0.0, 0.0]),
            ("shin_fl", Some(3), [0.0, -0.25, 0.0]),
            ("foot_fl", Some(4), [0.0, -0.25, 0.0]),
            ("thigh_fr", Some(1), [-0.1, 0.0, 0.0]),
            ("shin_fr", Some(6), [0.0, -0.25, 0.0]),
            ("foot_fr", Some(7), [0.0, -0.25, 0.0]),
            ("thigh_bl", Some(0), [0.1, 0.0, 0.0]),
            ("shin_bl", Some(9), [0.0, -0.25, 0.0]),
            ("foot_bl", Some(10), [0.0, -0.25, 0.0]),
            ("thigh_br", Some(0), [-0.1, 0.0, 0.0]),
            ("shin_br", Some(12), [0.0, -0.25, 0.0]),
            ("foot_br", Some(13), [0.0, -0.25, 0.0]),
            ("tail_01", Some(0), [0.0, 0.0, -0.1]),
        ]);
        let roles = dog.roles();
        assert_eq!(roles.family, Family::Quadruped);
        assert_eq!(
            roles.limbs[0],
            Limb { base: None, upper: Some(3), lower: Some(4), end: Some(5), tip: None }
        );
        assert_eq!(roles.limbs[3].end, Some(14));
        assert_eq!(
            (roles.hips, &roles.spine[..], roles.head, &roles.tail[..]),
            (Some(0), &[1][..], Some(2), &[15][..])
        );
        // Numbered legs, as a bought wolf has them, and no word for front but the legs' own.
        let wolf = rig(&[
            ("Spine.001", None, [0.0, 0.6, -0.4]),
            ("Spine.005", Some(0), [0.0, 0.0, 0.7]),
            ("Clavicle.L", Some(1), [0.1, 0.0, 0.0]),
            ("FrontLeg.01.L_025", Some(2), [0.0, -0.2, 0.0]),
            ("FrontLeg.02.L_026", Some(3), [0.0, -0.2, 0.0]),
            ("FrontLeg.03.L_027", Some(4), [0.0, -0.15, 0.0]),
            ("HindLeg.01.L", Some(0), [0.1, 0.0, 0.0]),
            ("HindLeg.02.L", Some(6), [0.0, -0.25, 0.0]),
            ("HindLeg.03.L", Some(7), [0.0, -0.25, 0.0]),
            ("HindLeg.01.R", Some(0), [-0.1, 0.0, 0.0]),
            ("HindLeg.02.R", Some(9), [0.0, -0.25, 0.0]),
            ("HindLeg.03.R", Some(10), [0.0, -0.25, 0.0]),
        ]);
        let roles = wolf.roles();
        assert_eq!(roles.family, Family::Quadruped);
        assert_eq!(
            roles.limbs[0],
            Limb { base: Some(2), upper: Some(3), lower: Some(4), end: Some(5), tip: None }
        );
        assert_eq!(roles.limbs[2].upper, Some(6));
        assert_eq!(roles.hips, Some(0), "where the hind legs meet");
    }
}
