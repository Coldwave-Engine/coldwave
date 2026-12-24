//! Unsorted level-zero instances in packed Mesh row order. Only dirty rows are built;
//! unchanged records stay in the arena. Membership changes compact it once.
use frost_core::{ComponentId, Entity, Eyes, Mat4, Place, PlayerId};
use frost_gfx::split;

type Draw = (u32, u32, frost_gfx::MeshDraw);

#[derive(Debug, Default)]
pub(super) struct Kept {
    pub(super) changes: crate::changes::Changes,
    pub(super) appearance: crate::changes::Changes,
    pub(super) order: super::order::Order,
    rows: u64,
    /// Who the records were made for: another player is shown other things.
    player: Option<PlayerId>,
    pub(super) entities: Vec<Entity>,
    materials: Vec<String>,
    pub(super) draws: Vec<Draw>,
    pub(super) offsets: Vec<usize>,
    next: Vec<usize>,
    /// Of each pending row, whether its records were already patched where they are.
    patched: Vec<bool>,
    arena: Vec<Draw>,
    /// The records of a frame's rebuilt rows, its specks and its ground, reused.
    pub(super) made: Vec<Draw>,
    /// The frame's specks, worked out into the room the last frame's had.
    #[cfg(feature = "specks")]
    pub(super) specks: frost_core::Specks,
    /// The numbers of the frame's scatter's draws, the last of its records (`scatter.rs`).
    pub(super) many: Vec<u32>,
    /// With no levels, every record as it is.
    pub(super) parts: Vec<crate::lods::Part>,
    skins: Vec<(u32, u32)>,
    pub(super) pending: Vec<usize>,
    marked: Vec<bool>,
    /// Of each pending row, the rows of its matrix to the world; none with no place.
    pub(super) places: Vec<Option<[[f32; 4]; 3]>>,
    pub(super) rebuilt: bool,
    pub(super) stable: bool,
    pub(super) output_changed: bool,
    pub(super) extras: bool,
    pub(super) levels: bool,
}

impl Kept {
    pub(super) fn begin(
        &mut self,
        eyes: &Eyes,
        mesh: ComponentId,
        materials: &[String],
        posed: &crate::posed::Posing,
    ) {
        const LOOKS: [&str; 8] =
            ["Transform", "Mesh", "Opacity", "Tint", "Emission", "Outline", "Tints", frost_core::FOR];
        let world = eyes.world();
        self.changes.read(world, &LOOKS);
        self.appearance.read(world, &LOOKS[1..]);
        let rows = world.rows_version(mesh);
        self.changes.all |= self.rows != rows || self.materials != materials;
        self.changes.all |= self.player != Some(eyes.player());
        self.player = Some(eyes.player());
        self.rows = rows;
        if self.materials != materials {
            self.materials = materials.to_vec();
        }
        self.pending.clear();
        if self.changes.all {
            self.entities.clear();
            self.entities.extend(world.entities(mesh));
            self.pending.extend(0..world.len(mesh));
        } else {
            self.pending.extend(
                self.changes
                    .dirty
                    .iter()
                    .filter_map(|&slot| world.entity_at(slot).and_then(|entity| world.row(entity, mesh))),
            );
            let skins_changed = self.skins.len() != posed.posed.len()
                || self
                    .skins
                    .iter()
                    .zip(&posed.posed)
                    .any(|((slot, skin), (new_slot, new_skin, _))| slot != new_slot || skin != new_skin);
            if skins_changed {
                // Joint indices may change without an ECS write, including a removed pose.
                for &(slot, _) in &self.skins {
                    if let Some(row) = world.entity_at(slot).and_then(|e| world.row(e, mesh)) {
                        self.pending.push(row);
                    }
                }
                for &(slot, _, _) in &posed.posed {
                    if let Some(row) = world.entity_at(slot).and_then(|e| world.row(e, mesh)) {
                        self.pending.push(row);
                    }
                }
            }
            // In row order, each once: marked and read back, as most of a list is asked for.
            self.marked.clear();
            self.marked.resize(self.entities.len(), false);
            self.pending.iter().for_each(|&row| self.marked[row] = true);
            self.pending.clear();
            let marked = self.marked.iter().enumerate();
            self.pending.extend(marked.filter(|(_, marked)| **marked).map(|(row, _)| row));
        }
        self.skins.clear();
        self.skins.extend(posed.posed.iter().map(|(slot, skin, _)| (*slot, *skin)));
        self.next.clear();
        self.patched.clear();
        self.rebuilt = self.changes.all || !self.pending.is_empty();
    }

    /// Works out where each pending row's thing is, in parts: what reads the world most.
    pub(super) fn place(&mut self, place_of: &(dyn Fn(Entity) -> Option<Place> + Sync)) {
        /// Fewer rows than this a part are not worth a thread.
        const LEAST: usize = 2_048;
        let count = self.pending.len();
        self.places.resize(count, None);
        let size = split::size(count, split::parts(count, LEAST));
        let entities = &self.entities;
        split::each(self.pending.chunks(size).zip(self.places.chunks_mut(size)), |(rows, places)| {
            for (&row, place) in rows.iter().zip(places) {
                *place = place_of(entities[row]).map(|place| {
                    let m = Mat4::of(&place);
                    [0, 1, 2].map(|r| [m.0[r], m.0[4 + r], m.0[8 + r], m.0[12 + r]])
                });
            }
        });
    }

    pub(super) fn start(&mut self, out: &[Draw]) {
        self.next.push(out.len());
        self.patched.push(false);
    }

    /// A placement edit leaves authored surface values intact, so the row's records are
    /// patched where they are. Empty rows still rebuild: they may have gained a
    /// Transform. Skin addresses are patched too.
    pub(super) fn placed(&mut self, row: usize, rows: [[f32; 4]; 3], skin: u32) -> bool {
        if self.changes.all
            || self.appearance.has(self.entities[row])
            || self.offsets[row] == self.offsets[row + 1]
        {
            return false;
        }
        for (_, _, draw) in &mut self.draws[self.offsets[row]..self.offsets[row + 1]] {
            (draw.rows, draw.skin) = (rows, skin);
        }
        if let Some(patched) = self.patched.last_mut() {
            *patched = true;
        }
        true
    }

    /// Takes the records made for the pending rows from `out`, which is left empty: every
    /// row's are in `draws` after.
    pub(super) fn finish(&mut self, out: &mut Vec<Draw>) {
        self.next.push(out.len());
        self.stable = false;
        if self.changes.all {
            std::mem::swap(&mut self.next, &mut self.offsets);
            self.draws.clear();
            self.draws.extend_from_slice(out);
        } else if self.pending.iter().enumerate().all(|(at, &row)| {
            self.patched[at] || self.next[at + 1] - self.next[at] == self.offsets[row + 1] - self.offsets[row]
        }) {
            self.stable = true;
            for (at, &row) in self.pending.iter().enumerate().filter(|(at, _)| !self.patched[*at]) {
                self.draws[self.offsets[row]..self.offsets[row + 1]]
                    .copy_from_slice(&out[self.next[at]..self.next[at + 1]]);
            }
        } else {
            self.arena.clear();
            let mut changed = 0;
            let mut start = 0;
            for row in 0..self.offsets.len().saturating_sub(1) {
                let end = self.offsets[row + 1];
                self.offsets[row] = self.arena.len();
                let pending = self.pending.get(changed) == Some(&row);
                if pending && !self.patched[changed] {
                    self.arena.extend_from_slice(&out[self.next[changed]..self.next[changed + 1]]);
                } else {
                    self.arena.extend_from_slice(&self.draws[start..end]);
                }
                changed += usize::from(pending);
                start = end;
            }
            if let Some(last) = self.offsets.last_mut() {
                *last = self.arena.len();
            }
            std::mem::swap(&mut self.arena, &mut self.draws);
        }
        out.clear();
        frost_profile::count("mesh_rows_rebuilt", self.pending.len() as u64);
    }
}
