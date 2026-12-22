//! Flowers in the grass, and how its blades are lit: two parts beside a `Grass`, each
//! optional, a grass without them drawn as it always was.
//!
//! `Flowers` grows several kinds among the blades, each kind its own colour and height, in
//! drifts: a kind shows only where a smooth noise of its own over the ground is high, so a
//! meadow has patches of poppies and patches of daisies and not one salt of both. A flower
//! is a stem and a head in the grass's patch model, after its blades, in rank order as they
//! are (fewer and larger with distance); its head is two squares the device cuts petals out
//! of, one lying open to the sky and the sun, one standing through it as a cup; which drift
//! it is in is worked out on the device (`frost_gfx`'s `shaders/grass.wgsl`). `Blades` lights the blades softly and lets the sun
//! through them. Drawing alone: no flower is a thing, nothing is written, no checksum moves.

use frost_core::{ComponentId, Schema, Value, World};
use frost_gfx::MeshData;

use super::grass::PATCH;

/// The most kinds of flower a grass has.
pub(crate) const KINDS: usize = 8;

/// The most flowers a patch holds.
const MOST: usize = 4096;

/// How tall the tallest flower may be, in metres: what a corner's height byte counts to.
pub(crate) const TALLEST: f32 = 2.0;

/// The `Flowers` part: each kind's colour (`0xRRGGBB`, parted by spaces or commas, at most
/// [`KINDS`]), its share of the flowers (none: equal), its height in metres (none: 1.3
/// times the grass's) and how many metres across its drifts are (0: that kind everywhere;
/// none: the one before's, 12 for the first); how many flowers a square metre where every
/// kind's drift is thickest; how many metres across a head is.
pub(crate) fn schema() -> Schema {
    Schema::new("Flowers")
        .field("colors", Value::Str("0xd8362a 0xf4f1e4 0xf0c62e 0x6f86e8".to_owned()))
        .field("shares", Value::Str(String::new()))
        .field("talls", Value::Str(String::new()))
        .field("drifts", Value::Str(String::new()))
        .field("density", Value::F32(12.0))
        .field("size", Value::F32(0.09))
}

/// The `Blades` part: how softly a grass's blades are lit (0 as hard as a grass without it,
/// to 1: as their ground, the more the farther, wider as fewer are kept so a far field stays
/// covered) and how much of the sun behind a blade comes through it (0 to 1).
pub(crate) fn blades_schema() -> Schema {
    Schema::new("Blades").field("soft", Value::F32(0.7)).field("through", Value::F32(0.5))
}

/// What a thing's `Flowers` says, read: each kind's colour, share, height and drift.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Said {
    pub(crate) kinds: Vec<([u8; 3], f32, f32, f32)>,
    pub(crate) density: f32,
}

/// The numbers `said` parts by spaces or commas, each read by `read`; one it cannot read is
/// left out.
fn listed<T>(said: &str, read: impl Fn(&str) -> Option<T>) -> Vec<T> {
    said.split([' ', ',']).filter(|word| !word.is_empty()).filter_map(read).collect()
}

/// A colour as text: `0xRRGGBB`, `#RRGGBB` or the six digits alone.
fn colour(word: &str) -> Option<[u8; 3]> {
    let digits = word.trim_start_matches("0x").trim_start_matches('#');
    let n = u32::from_str_radix(digits, 16).ok().filter(|n| *n <= 0xff_ffff)?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

impl Said {
    /// What `colors`, `shares`, `talls` and `drifts` (in that order) say of a grass `tall`
    /// metres high growing `density` flowers a square metre: none with no colour or no flower.
    pub(crate) fn of([colors, shares, talls, drifts]: [&str; 4], density: f32, tall: f32) -> Option<Self> {
        let colours = listed(colors, colour);
        let shares = listed(shares, |word| word.parse::<f32>().ok().filter(|n| *n >= 0.0));
        let talls = listed(talls, |word| word.parse::<f32>().ok().filter(|n| *n > 0.0));
        let drifts = listed(drifts, |word| word.parse::<f32>().ok().filter(|n| *n >= 0.0));
        let kinds: Vec<_> = (colours.iter().take(KINDS).enumerate())
            .map(|(at, colour)| {
                let share = shares.get(at).copied().unwrap_or(1.0);
                let high = talls.get(at).copied().unwrap_or(tall * 1.3).min(TALLEST);
                let drift = drifts.get(at).or(drifts.last()).copied().unwrap_or(12.0);
                (*colour, share, high, drift)
            })
            .collect();
        let any = density > 0.0 && kinds.iter().any(|(_, share, ..)| *share > 0.0);
        any.then_some(Self { kinds, density })
    }

    /// A number that differs when what is said does: what a patch model was made for.
    pub(crate) fn key(&self) -> u32 {
        let mut key = self.density.to_bits();
        for (colour, share, tall, drift) in &self.kinds {
            let word = u32::from_le_bytes([colour[0], colour[1], colour[2], 0]);
            for part in [word, share.to_bits(), tall.to_bits(), drift.to_bits()] {
                key = key.rotate_left(5).wrapping_mul(0x9e37_79b9) ^ part;
            }
        }
        key | 1
    }

    /// The tallest kind, in metres.
    pub(crate) fn tallest(&self) -> f32 {
        self.kinds.iter().map(|(_, _, tall, _)| *tall).fold(0.0, f32::max)
    }

    /// Adds a patch's flowers to `data` after its blades: the first half of them by rank
    /// with `half` (a far patch's), each a stem of three corners and a head of two squares
    /// (one open, one a cup: `uv2.y`'s part a quarter and a half), their corners standing
    /// over `heights` as the blades' do. A corner's normal has its kind's drift for its `y`.
    pub(crate) fn grow(&self, data: &mut MeshData, half: bool, heights: [f32; 2]) {
        let count = ((self.density * PATCH * PATCH).round() as usize).clamp(1, MOST);
        let whole: f32 = self.kinds.iter().map(|(_, share, ..)| *share).sum();
        let drawn = if half { count.div_ceil(2) } else { count };
        for rank in 0..drawn {
            let n = super::grass::mixed(0x666c_6f77_6572_0000 + rank as u64);
            let unit = |n: u64| (n >> 40) as f32 / (1u64 << 24) as f32;
            let root = [unit(n) * PATCH, unit(super::grass::mixed(n)) * PATCH];
            let facing = unit(super::grass::mixed(n ^ 0x5bd1_e995)) * std::f32::consts::TAU;
            // Its kind: where a number from 0 to the shares' sum falls among them.
            let mut left = unit(super::grass::mixed(n ^ 0x2545_f491)) * whole;
            let mut kind = 0;
            for (at, (_, share, ..)) in self.kinds.iter().enumerate() {
                kind = at;
                if left < *share {
                    break;
                }
                left -= share;
            }
            let (colour, _, tall, drift) = self.kinds[kind];
            let bytes = [colour[0], colour[1], colour[2], (tall / TALLEST * 255.0).round() as u8];
            let along = (rank as f32 + 0.5) / count as f32;
            let stem: [[f32; 2]; 3] = [[-1.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
            let head: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
            let first = data.positions.len() as u32;
            let corners = (stem.iter().map(|uv| (uv, 0.0, uv[1] > 0.0)))
                .chain(head.iter().map(|uv| (uv, 0.25, true)))
                .chain(head.iter().map(|uv| (uv, 0.5, true)));
            for (uv, part, high) in corners {
                data.positions.push([root[0], heights[usize::from(high)], root[1]]);
                data.normals.push([facing.cos(), drift, facing.sin()]);
                data.colors.push(bytes);
                data.uvs.push(*uv);
                data.uv2s.push([along, (kind + 1) as f32 + part]);
            }
            data.indices.extend([0, 1, 2, 3, 4, 5, 3, 5, 6, 7, 8, 9, 7, 9, 10].map(|corner| first + corner));
        }
    }
}

/// The world's parts of flowers and blades, as the renderer keeps them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Parts {
    pub(crate) flowers: ComponentId,
    pub(crate) blades: ComponentId,
}

impl Parts {
    /// What the `Flowers` of `entity` says, beside a grass `tall` metres high.
    pub(crate) fn said(&self, world: &World, entity: frost_core::Entity, tall: f32) -> Option<Said> {
        let row = world.row(entity, self.flowers)?;
        let text = |field: &str| &world.column_str(self.flowers, field).expect(crate::meshes::DECLARED)[row];
        let density = world.column_f32(self.flowers, "density").expect(crate::meshes::DECLARED).at(row);
        Said::of([text("colors"), text("shares"), text("talls"), text("drifts")], density, tall)
    }

    /// How many metres across a thing's flowers' heads are, as its grass's draws say it; 0
    /// with none.
    pub(crate) fn head(&self, world: &World, entity: frost_core::Entity) -> f32 {
        let Some(row) = world.row(entity, self.flowers) else { return 0.0 };
        world.column_f32(self.flowers, "size").expect(crate::meshes::DECLARED).at(row).max(0.0)
    }

    /// A thing's `Blades` as its grass's draws say it: `soft` and `through` as bytes, the
    /// second times 256; -1 with none (lit as blades always were).
    pub(crate) fn style(&self, world: &World, entity: frost_core::Entity) -> f32 {
        let Some(row) = world.row(entity, self.blades) else { return -1.0 };
        let byte = |field: &str| {
            let said = world.column_f32(self.blades, field).expect(crate::meshes::DECLARED).at(row);
            (said.clamp(0.0, 1.0) * 255.0).round()
        };
        byte("soft") + 256.0 * byte("through")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_read_with_their_shares_heights_and_drifts_and_none_without_a_colour() {
        let said = Said::of(["0xff0000, #00ff00 0000ff", "2 1", "0.9", "8 0"], 3.0, 0.5).unwrap();
        let kinds =
            [([255, 0, 0], 2.0, 0.9, 8.0), ([0, 255, 0], 1.0, 0.65, 0.0), ([0, 0, 255], 1.0, 0.65, 0.0)];
        assert_eq!(said.kinds, kinds, "a kind with no drift said takes the last said");
        assert_eq!(said.tallest(), 0.9);
        assert!(
            Said::of([""; 4], 3.0, 0.5).is_none() && Said::of(["ff0000", "", "", ""], 0.0, 0.5).is_none()
        );
        assert!(Said::of(["red", "", "", ""], 3.0, 0.5).is_none(), "a word that is no colour is left out");
        assert_eq!(Said::of(["ff0000", "", "", ""], 3.0, 0.5).unwrap().kinds[0].3, 12.0);
        let other = Said::of(["0xff0000, #00ff00 0000ff", "2 1", "0.8", "8 0"], 3.0, 0.5).unwrap();
        assert_ne!(said.key(), other.key());
    }

    #[test]
    fn a_patch_s_flowers_are_eleven_corners_each_by_their_shares_and_half_of_them_afar() {
        let said = Said::of(["0xff0000 0x0000ff", "3 1", "1 2", "9"], 4.0, 0.5).unwrap();
        let mut data = MeshData::default();
        said.grow(&mut data, false, [-1.0, 9.0]);
        assert_eq!((data.positions.len(), data.indices.len()), (64 * 11, 64 * 15));
        let red = data.colors.iter().filter(|bytes| bytes[0] == 255).count() / 11;
        assert!((40..56).contains(&red), "three in four are the first kind: {red}");
        // A kind's height is its corners' fourth byte, its drift their normal's y, and a
        // head's two squares have a quarter and a half more than their kind.
        assert!(data.colors.iter().all(|bytes| *bytes == [255, 0, 0, 128] || *bytes == [0, 0, 255, 255]));
        assert!(data.normals.iter().all(|n| n[1] == 9.0));
        let parts = [1.0, 1.25, 1.5, 2.0, 2.25, 2.5];
        assert!(data.uv2s.iter().all(|uv| parts.contains(&uv[1]) && uv[0] > 0.0 && uv[0] < 1.0));
        let mut far = MeshData::default();
        said.grow(&mut far, true, [-1.0, 9.0]);
        assert_eq!(far.positions[..], data.positions[..32 * 11], "the first half by rank");
    }
}
