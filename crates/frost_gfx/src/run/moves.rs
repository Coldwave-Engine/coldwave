//! What moved since the frame `taa` kept (`run/steady.rs`): for a thing a script moves, a posed
//! one and one swinging, where each of its corners was then, which a distance pass finds its
//! motion from (`shaders/motion.wgsl`).
//!
//! The slots that keep each part's instance by its identity (`slots.rs`) hold what the frame
//! before drew: a part written over leaves what it was here, one that stands leaves nothing.
//! Each frame a record is made of every part that moved or is posed (where its placement had
//! it, and the first of its joints then) and put with the joints of the frame before after
//! this frame's in the picture of them all (`skin.rs`); a part's instance says which record is
//! its own in the bits its word of joints has free (`batch::pack_mesh`). The first record says
//! that a part was not there: a thing that just came, or whose place among the parts is
//! another mesh's, has no picture to follow.
//!
//! All of it only while `taa` holds a picture: a graph without `taa` notes and writes nothing.

use crate::skin::{MOST_JOINTS, SKIN_BITS};
use crate::MeshDraw;

/// Four floats, as the picture of the joints has them.
type Texel = [f32; 4];

/// The texels of a record: three rows, then its first joint then plus one (0: none) and
/// whether it was not there.
const RECORD: usize = 4;

/// The record of what was not there.
const NEW: u32 = 1;

/// The most records a posed part can name: the bits its joints leave it.
const POSED: u32 = (1 << (31 - SKIN_BITS)) - 1;

#[derive(Debug, Default)]
pub(crate) struct Moves {
    /// Whether `taa` holds the frame before's picture, so what moved is worth knowing.
    live: bool,
    /// How many of the frame's draws may be followed: all but its specks.
    solid: usize,
    /// The texels of the joints' picture the frame's cover has.
    covered: usize,
    /// The slots written since the kept frame with what each held in it; none: no part.
    was: Vec<(usize, Option<MeshDraw>)>,
    /// By slot, its place in `was` plus one.
    noted: Vec<u32>,
    /// By slot, what its instance's word of joints holds beside its joints, and room for the
    /// next frame's, all 0 between frames.
    pub(crate) words: Vec<u32>,
    next: Vec<u32>,
    /// The slots whose word was not 0 last frame, and those whose is not this one.
    worded: Vec<usize>,
    said: Vec<usize>,
    /// The kept frame's joints and this one's.
    before: Vec<Texel>,
    now: Vec<Texel>,
    records: Vec<Texel>,
    /// By a posed part's first joint this frame, the record made for it, and by record where
    /// its part is placed now: one record serves every part of a thing.
    of: Vec<u32>,
    placed: Vec<[Texel; 3]>,
    /// The view model's parts then and now.
    held: [Vec<MeshDraw>; 2],
}

/// Whether `a` and `b` are placed alike, to the bit.
fn placed_alike(a: &[Texel; 3], b: &[Texel; 3]) -> bool {
    a.iter().flatten().zip(b.iter().flatten()).all(|(a, b)| a.to_bits() == b.to_bits())
}

impl Moves {
    /// Leaves `cover` its rows of the joints' picture.
    pub(crate) fn leave(&mut self, cover: &crate::Cover<'_>) {
        self.covered = crate::cover::rows(cover) as usize * crate::COVER_ROW;
    }

    /// Begins a frame of `solid` draws that are no specks and `joints` texels of joints:
    /// `kept`, `taa` kept the frame last drawn, which is then the one before; `live`, it holds
    /// a picture to follow things in.
    pub(crate) fn begin(&mut self, (kept, live): (bool, bool), solid: usize, joints: &[Texel]) {
        if kept {
            std::mem::swap(&mut self.before, &mut self.now);
            self.held.swap(0, 1);
        }
        self.held[1].clear();
        // A frame whose joints leave no room for the last one's is followed by the cameras.
        self.live = live && joints.len() + self.before.len() + RECORD + self.covered <= 3 * MOST_JOINTS;
        self.solid = solid;
        if kept || !self.live {
            for (slot, _) in self.was.drain(..) {
                self.noted[slot] = 0;
            }
        }
        self.records.clear();
        self.placed.clear();
        self.now.clear();
        self.now.extend_from_slice(joints);
        if self.live {
            self.records.extend([[0.0; 4], [0.0; 4], [0.0; 4], [0.0, 1.0, 0.0, 0.0]]);
            self.placed.push([[0.0; 4]; 3]);
        }
    }

    /// Notes that draw `at` of the frame writes over `slot`, which held `old` (none: another
    /// part's, or nothing).
    pub(crate) fn note(&mut self, at: usize, slot: usize, old: Option<&MeshDraw>) {
        if !self.live || at >= self.solid {
            return;
        }
        if self.noted.len() <= slot {
            self.noted.resize(slot + 1, 0);
        }
        match (self.noted[slot], old) {
            (0, _) => {
                self.was.push((slot, old.copied()));
                self.noted[slot] = self.was.len() as u32;
            }
            // The slot is another part's now: what it held is not this part's.
            (noted, None) => self.was[noted as usize - 1].1 = None,
            _ => {}
        }
    }

    /// Makes the frame's records: of each part whose placement is another than in the frame
    /// before, and of each posed one. `draws` are the slots', `order` each frame's draw's slot;
    /// a slot whose word changes is `dirty`.
    pub(crate) fn record(&mut self, draws: &[MeshDraw], order: &[usize], dirty: &mut [bool]) {
        if !self.live && self.worded.is_empty() {
            return;
        }
        self.words.resize(draws.len(), 0);
        self.next.resize(draws.len(), 0);
        if self.live {
            for at in 0..self.was.len() {
                let (slot, was) = self.was[at];
                let now = &draws[slot];
                if now.skin != 0 {
                    continue;
                }
                let word = match was {
                    Some(was) if placed_alike(&was.rows, &now.rows) => 0,
                    Some(was) if was.skin == 0 && was.mesh == now.mesh => self.make(&was.rows, 0, now),
                    // A level of detail on its way in lies where the last one was.
                    None if now.dither != 0.0 => 0,
                    _ => NEW,
                };
                self.say(slot, word);
            }
            self.of.clear();
            self.of.resize(self.now.len() / 3, 0);
            for &slot in &order[..self.solid.min(order.len())] {
                // What grows stands where it did, so it is followed by the cameras.
                if draws[slot].skin != 0 && draws[slot].skin < crate::GROWN {
                    let word = self.posed(slot, &draws[slot]);
                    self.say(slot, word << SKIN_BITS);
                }
            }
        }
        for &slot in self.worded.iter().chain(&self.said) {
            if self.words[slot] != self.next[slot] {
                self.words[slot] = self.next[slot];
                dirty[slot] = true;
            }
        }
        for &slot in &self.said {
            self.next[slot] = 0;
        }
        std::mem::swap(&mut self.worded, &mut self.said);
        self.said.clear();
    }

    fn say(&mut self, slot: usize, word: u32) {
        if word != 0 {
            self.next[slot] = word;
            self.said.push(slot);
        }
    }

    /// The record of the posed part `now` in `slot`: its thing's, when another of its parts
    /// has one (a thing's fur, which takes other tufts as it nears, moves as its body does).
    fn posed(&mut self, slot: usize, now: &MeshDraw) -> u32 {
        let first = now.skin as usize - 1;
        let known = self.of.get(first).copied().unwrap_or(0);
        if known != 0 && placed_alike(&self.placed[known as usize - 1], &now.rows) {
            return known;
        }
        let was = match self.noted.get(slot) {
            Some(&noted) if noted != 0 => self.was[noted as usize - 1].1,
            _ => Some(*now),
        };
        let Some(was) = was.filter(|was| was.skin != 0 && was.mesh == now.mesh) else { return NEW };
        if self.records.len() / RECORD >= POSED as usize {
            return 0;
        }
        let made = self.make(&was.rows, was.skin, now);
        if let Some(of) = self.of.get_mut(first) {
            *of = made;
        }
        made
    }

    /// A record of a part placed by `rows` in the frame before and bent by its joints from
    /// `skin` less one on (0: none), which is `now`; 0 where the picture has no room for it.
    fn make(&mut self, rows: &[Texel; 3], skin: u32, now: &MeshDraw) -> u32 {
        let joints = self.now.len() + self.before.len();
        if joints + self.records.len() + RECORD + self.covered > 3 * MOST_JOINTS {
            return 0;
        }
        let first = if skin == 0 { 0 } else { self.now.len() as u32 / 3 + skin };
        self.records.extend(rows);
        self.records.push([first as f32, 0.0, 0.0, 0.0]);
        self.placed.push(now.rows);
        (self.records.len() / RECORD) as u32
    }

    /// The records of the view model's `draws` and each one's word, put into `words`: its
    /// parts are known by their order, so with another part among them all of them are new.
    pub(crate) fn hold(&mut self, draws: &[MeshDraw], words: &mut Vec<u32>) {
        words.clear();
        if !self.live {
            self.held[1].extend_from_slice(draws);
            return;
        }
        let was = std::mem::take(&mut self.held[0]);
        let same = was.len() == draws.len()
            && was.iter().zip(draws).all(|(a, b)| a.mesh == b.mesh && (a.skin == 0) == (b.skin == 0));
        for (at, now) in draws.iter().enumerate() {
            let record = if same { self.make(&was[at].rows, was[at].skin, now) } else { NEW };
            words.push(if now.skin == 0 { record } else { record.min(POSED) << SKIN_BITS });
        }
        self.held[0] = was;
        self.held[1].extend_from_slice(draws);
    }

    /// The texel the records begin at, from the frame's first joint on.
    pub(crate) fn first(&self) -> u32 {
        (self.now.len() + self.before.len()) as u32
    }
}

impl super::Meshes {
    /// What the picture of the frame's joints holds under them: the frame before's, and the
    /// records.
    pub(crate) fn under(&self) -> [&[Texel]; 2] {
        let moves = &self.kept.slots.moves;
        match moves.live {
            true => [&moves.before, &moves.records],
            false => [&[]; 2],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::slots::Slots;

    fn draw(mesh: u32, x: f32) -> MeshDraw {
        MeshDraw {
            mesh,
            rows: [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]],
            color: crate::Color::rgb(0xffffff),
            material: 0,
            own: [0.0; 4],
            look: MeshDraw::MODEL_S,
            emission: [0.0; 4],
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
            impostors: false,
        }
    }

    /// Draws a frame of `draws` (each with who it is), `taa` having kept the last or not.
    fn frame(
        slots: &mut Slots,
        (kept, live): (bool, bool),
        draws: &[(u32, MeshDraw)],
        joints: &[Texel],
    ) -> Vec<Said> {
        let ids: Vec<(u32, u32)> = draws.iter().map(|(id, _)| (*id, 0)).collect();
        let draws: Vec<MeshDraw> = draws.iter().map(|(_, draw)| *draw).collect();
        slots.moves.begin((kept, live), draws.len(), joints);
        slots.keep(&draws, &ids);
        slots.moves.record(&slots.draws, &slots.order, &mut slots.dirty);
        let each = draws.iter().zip(&slots.order);
        each.map(|(draw, slot)| said(&slots.moves, draw, slots.moves.words.get(*slot).copied().unwrap_or(0)))
            .collect()
    }

    /// What a part's word says of it: that it stands, that it is new, or where it was across
    /// and its first joint's first number then (0: none).
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Said {
        Stands,
        New,
        Was(f32, f32),
    }

    fn said(moves: &Moves, draw: &MeshDraw, word: u32) -> Said {
        let record = if draw.skin == 0 { word } else { word >> SKIN_BITS };
        if record == 0 {
            return Said::Stands;
        }
        let [rows, _, _, more] = moves.records.as_chunks::<RECORD>().0[record as usize - 1];
        if more[1] > 0.5 {
            return Said::New;
        }
        // The picture as the device has it: this frame's joints, the last one's, the records.
        let texels: Vec<Texel> = moves.now.iter().chain(&moves.before).copied().collect();
        Said::Was(rows[3], if more[0] == 0.0 { 0.0 } else { texels[(more[0] as usize - 1) * 3][0] })
    }

    const FOLLOWED: (bool, bool) = (true, true);

    #[test]
    fn what_moved_says_where_it_was_and_what_stands_says_nothing() {
        let mut slots = Slots::default();
        let still = (9, draw(0, 5.0));
        let first = frame(&mut slots, (false, false), &[still, (1, draw(0, 1.0))], &[]);
        assert_eq!(first, [Said::Stands; 2], "nothing is kept to follow it in");
        let second = frame(&mut slots, FOLLOWED, &[still, (1, draw(0, 2.0))], &[]);
        assert_eq!(second, [Said::Stands, Said::Was(1.0, 0.0)]);
        assert_eq!(slots.dirty, [false, true]);
        // Drawn again: the frame before is the one it was.
        let again = frame(&mut slots, (false, true), &[still, (1, draw(0, 2.0))], &[]);
        assert_eq!((again, slots.dirty.clone()), (second, vec![false, false]));
        // It stops, and its instance is told so.
        let third = frame(&mut slots, FOLLOWED, &[still, (1, draw(0, 2.0))], &[]);
        assert_eq!((third, slots.dirty.clone()), (vec![Said::Stands; 2], vec![false, true]));
        // One that comes, and one in its place in the list of another mesh, were not there.
        let more = [still, (1, draw(3, 2.5)), (2, draw(0, 7.0))];
        let fourth = frame(&mut slots, FOLLOWED, &more, &[]);
        assert_eq!(fourth, [Said::Stands, Said::New, Said::New]);
        // One gone and another in its slot at once: not the one that was.
        frame(&mut slots, FOLLOWED, &more, &[]);
        let fifth = frame(&mut slots, FOLLOWED, &[still, (3, draw(3, 2.0)), more[2]], &[]);
        assert_eq!(fifth, [Said::Stands, Said::New, Said::Stands]);
        // After a cut or a still nothing is followed, and the next frame follows from there.
        let cut = frame(&mut slots, (true, false), &[still, (3, draw(3, 3.0)), more[2]], &[]);
        assert_eq!(cut, [Said::Stands; 3]);
        let after = frame(&mut slots, FOLLOWED, &[still, (3, draw(3, 4.0)), more[2]], &[]);
        assert_eq!(after, [Said::Stands, Said::Was(3.0, 0.0), Said::Stands]);
    }

    #[test]
    fn a_posed_part_is_bent_by_the_joints_it_had_wherever_they_were() {
        let joint = |x: f32| [[x, 0.0, 0.0, 0.0]; 3];
        let posed = |skin: u32, x: f32| MeshDraw { skin, ..draw(1, x) };
        let mut slots = Slots::default();
        frame(
            &mut slots,
            (false, false),
            &[(1, posed(1, 0.0)), (2, posed(2, 4.0))],
            &[joint(10.0), joint(20.0)].concat(),
        );
        // Its joints are elsewhere among the frame's, and the first thing's go on.
        let said = frame(
            &mut slots,
            FOLLOWED,
            &[(1, posed(3, 0.0)), (2, posed(1, 4.5))],
            &[joint(21.0), joint(0.0), joint(11.0)].concat(),
        );
        assert_eq!(said, [Said::Was(0.0, 10.0), Said::Was(4.0, 20.0)]);
        // Another part of the first that just came (its fur's next tufts) goes with it.
        let tufts = MeshDraw { mesh: 7, ..posed(1, 0.0) };
        let said = frame(
            &mut slots,
            FOLLOWED,
            &[(1, posed(1, 0.0)), (2, posed(2, 4.5)), (5, tufts)],
            &[joint(12.0), joint(22.0)].concat(),
        );
        assert_eq!(said, [Said::Was(0.0, 11.0), Said::Was(4.5, 21.0), Said::Was(0.0, 11.0)]);
        // More than a word can name are followed by the cameras.
        let crowd =
            |x: f32| -> Vec<(u32, MeshDraw)> { (0..5000).map(|i| (i, posed(1, x + i as f32))).collect() };
        frame(&mut slots, FOLLOWED, &crowd(0.0), &joint(1.0));
        let said = frame(&mut slots, FOLLOWED, &crowd(0.5), &joint(2.0));
        let followed = said.iter().filter(|said| matches!(said, Said::Was(..))).count();
        assert_eq!((followed, said[4999]), (POSED as usize - 1, Said::Stands));
    }

    #[test]
    fn a_view_models_parts_are_known_by_their_order() {
        let mut moves = Moves::default();
        let mut words = Vec::new();
        moves.begin((false, false), 0, &[]);
        moves.hold(&[draw(0, 1.0), draw(1, 2.0)], &mut words);
        assert_eq!(words, []);
        moves.begin(FOLLOWED, 0, &[]);
        moves.hold(&[draw(0, 1.5), draw(1, 2.0)], &mut words);
        let shown = [draw(0, 1.5), draw(1, 2.0)];
        let told: Vec<Said> =
            shown.iter().zip(&words).map(|(draw, word)| said(&moves, draw, *word)).collect();
        assert_eq!(told, [Said::Was(1.0, 0.0), Said::Was(2.0, 0.0)]);
        // None for a frame, and it is new when it comes again.
        moves.begin(FOLLOWED, 0, &[]);
        moves.begin(FOLLOWED, 0, &[]);
        moves.hold(&[draw(0, 1.5)], &mut words);
        assert_eq!(words, [NEW]);
    }
}
