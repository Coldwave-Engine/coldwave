//! Grass: a `Grass` part beside a painted `Ground` grows blades on it near the eye, as many
//! as its layers' weights say, drawn as patches of [`PATCH`] metres a side, each one
//! instanced draw of one patch of blades (`frost_gfx`'s `shaders/grass.wgsl` puts each
//! blade on the ground's field, keeps it by the weights there and the distance, and colours
//! it as the layer it grows on). Drawing alone: no blade is a thing of the world, nothing of
//! it is written, and checksums do not move.
//!
//! Each blade has a rank, and a patch's blades come in rank order: as the eye goes away
//! fewer are kept (the first ranks, each wider), so a far patch draws a model of the first
//! half alone with the same picture. Past `far` none are; `budget` makes `far` shorter where
//! the blades it would draw at most are more. A phone draws grass of one triangle a blade,
//! less far and fewer ([`Renderer::set_phone`]). Grass casts no shadow. A `Flowers` beside
//! it grows flowers among the blades and a `Blades` lights them softly (`flowers.rs`).

use frost_core::{ComponentId, Mat4, Schema, Value, World};
use frost_gfx::{Color, MeshData, MeshDraw};

/// Metres a side of a patch.
pub(crate) const PATCH: f32 = 4.0;

/// The most blades a patch holds.
const MOST: usize = 16_384;

/// What the name of a ground's grass model ends in, after the ground's own.
pub(crate) const MODEL: &str = "#grass";

/// The `Grass` part: which of its ground's layers it grows on (their places in the ground
/// file, from 0, parted by spaces or commas; none: the first), how many blades a square
/// metre where they weigh all, how tall, how far from the eye, the most blades drawn at
/// once, and a colour the ground's is multiplied by.
pub(crate) fn schema() -> Schema {
    Schema::new("Grass")
        .field("layers", Value::Str(String::new()))
        .field("density", Value::F32(60.0))
        .field("tall", Value::F32(0.45))
        .field("far", Value::F32(40.0))
        .field("budget", Value::I32(300_000))
        .color("color", 0xffffff)
}

/// What the renderer keeps of grass: the part, its flowers' and blades' parts, whether it
/// draws a phone's, and each ground's grass model as it was made (the density, height,
/// tier and flowers it was made for).
#[derive(Debug)]
pub(crate) struct Grown {
    pub(crate) part: ComponentId,
    pub(crate) more: super::flowers::Parts,
    phone: bool,
    made: Vec<(String, [u32; 4])>,
}

impl Grown {
    pub(crate) fn new(part: ComponentId, more: super::flowers::Parts) -> Self {
        Self { part, more, phone: false, made: Vec::new() }
    }

    /// Whether what grows is drawn as a phone's.
    #[cfg(feature = "fur")]
    pub(crate) fn phone(&self) -> bool {
        self.phone
    }
}

/// How far grass is drawn and the most blades: a phone's are less.
fn tier(phone: bool, far: f32, budget: i32) -> (f32, f32) {
    let budget = budget.max(0) as f32;
    if phone {
        (far * 0.6, budget * 0.25)
    } else {
        (far, budget)
    }
}

/// How far `density` blades a square metre are drawn to keep under `budget`, the most
/// asked `far`: the blades within `far` are `density * pi * far^2 * 7 / 16` at most (all
/// within a quarter of it, then fewer as one over the distance), at the density a patch
/// has ([`blades`]: one blade at least, `MOST` at most).
pub(crate) fn reach(density: f32, far: f32, budget: f32) -> f32 {
    if density <= 0.0 {
        return 0.0;
    }
    let patch = (density * PATCH * PATCH).round().clamp(1.0, MOST as f32);
    let per = patch / (PATCH * PATCH) * std::f32::consts::PI * 7.0 / 16.0;
    far.max(0.0).min((budget / per).sqrt())
}

/// The layers `said` names (`"0 2"`, `"0,2"`), one bit each; the first with none.
pub(crate) fn mask(said: &str) -> u32 {
    let mut bits = 0;
    for word in said.split([' ', ',']).filter(|word| !word.is_empty()) {
        if let Ok(at) = word.parse::<u32>() {
            if at < 16 {
                bits |= 1 << at;
            }
        }
    }
    if bits == 0 {
        1
    } else {
        bits
    }
}

/// A number from a seed and a count, the same on every machine (splitmix64).
pub(crate) fn mixed(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce5_e9b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The blades of a patch, `density` a square metre, in rank order: each its root (x and z
/// in the patch), the way it faces (radians) and four random bytes. Each is in a cell of a
/// jittered grid, and the ranks are shuffled, so the first of any count are spread out.
pub(crate) fn blades(density: f32) -> Vec<([f32; 2], f32, [u8; 4])> {
    let count = ((density.max(0.0) * PATCH * PATCH).round() as usize).clamp(1, MOST);
    let across = (count as f32).sqrt().ceil() as usize;
    let cell = PATCH / across as f32;
    let unit = |n: u64| (n >> 40) as f32 / (1u64 << 24) as f32;
    // Which cells of the grid hold a blade, and in which order: shuffled by a seeded stream.
    let mut order: Vec<usize> = (0..across * across).collect();
    for at in (1..order.len()).rev() {
        let other = (mixed(at as u64) % (at as u64 + 1)) as usize;
        order.swap(at, other);
    }
    order
        .into_iter()
        .take(count)
        .map(|at| {
            let n = mixed(0x6772_6173_7300 + at as u64);
            let (i, j) = ((at % across) as f32, (at / across) as f32);
            let root = [(i + unit(n)) * cell, (j + unit(mixed(n))) * cell];
            let facing = unit(mixed(n ^ 0x5bd1_e995)) * std::f32::consts::TAU;
            let bytes = mixed(n ^ 0x2545_f491).to_le_bytes();
            (root, facing, [bytes[0], bytes[1], bytes[2], bytes[3]])
        })
        .collect()
}

/// A patch's mesh of the first `count` of `blades` (of `all`), five corners a blade (a
/// phone's three), whose corners stand over `heights` (lowest, highest) so its box holds
/// the ground's heights wherever it grows.
fn patch(blades: &[([f32; 2], f32, [u8; 4])], all: usize, phone: bool, heights: [f32; 2]) -> MeshData {
    // Across (-1 to 1) and up (0 to 1) each corner of a blade, and its triangles.
    let (corners, triangles): (&[[f32; 2]], &[u32]) = if phone {
        (&[[-1.0, 0.0], [1.0, 0.0], [0.0, 1.0]], &[0, 1, 2])
    } else {
        (&[[-1.0, 0.0], [1.0, 0.0], [-1.0, 0.5], [1.0, 0.5], [0.0, 1.0]], &[0, 1, 2, 1, 3, 2, 2, 3, 4])
    };
    let mut data = MeshData::default();
    for (rank, (root, facing, bytes)) in blades.iter().enumerate() {
        let first = data.positions.len() as u32;
        for [across, up] in corners {
            let y = if *up > 0.0 { heights[1] } else { heights[0] };
            data.positions.push([root[0], y, root[1]]);
            data.normals.push([facing.cos(), 0.0, facing.sin()]);
            data.colors.push(*bytes);
            data.uvs.push([*across, *up]);
            data.uv2s.push([(rank as f32 + 0.5) / all as f32, 0.0]);
        }
        data.indices.extend(triangles.iter().map(|corner| first + corner));
    }
    data
}

impl crate::Renderer {
    /// Draws grass of a phone: one triangle a blade, less far, fewer (a player on a phone
    /// says so; everywhere else the desktop's).
    pub fn set_phone(&mut self, phone: bool) {
        if let Some(solid) = &mut self.solid {
            solid.grass.phone = phone;
        }
    }

    /// Whether the world has grass on a painted ground the renderer keeps: the device then
    /// makes its pipelines as the game loads (`frost_gfx::Warm::grass`).
    pub fn has_grass(&self, world: &World) -> bool {
        self.solid.as_ref().is_some_and(|solid| world.len(solid.grass.part) > 0) && self.has_painted_ground()
    }

    /// Makes each painted ground's grass model its `Grass` asks for and that is not made
    /// yet (or was made for another density, height or tier): two parts, the patch's blades
    /// all and its first half.
    pub(crate) fn grow_grass(&mut self, world: &World) {
        let Some(solid) = &self.solid else { return };
        let part = solid.grass.part;
        if world.len(part) == 0 {
            return;
        }
        let (phone, more) = (solid.grass.phone, solid.grass.more);
        let files = world.column_str(solid.ground, "file").expect(crate::meshes::DECLARED);
        let densities = world.column_f32(part, "density").expect(crate::meshes::DECLARED);
        let talls = world.column_f32(part, "tall").expect(crate::meshes::DECLARED);
        // One model a ground file: its first `Grass`'s density and height, which every
        // other thing of that ground shares (each still drawn to its own reach).
        // Its flowers are that thing's too.
        type First<'a> = (&'a String, [u32; 4], (f32, f32, Option<super::flowers::Said>));
        let mut firsts: Vec<First> = Vec::new();
        for (entity, (density, tall)) in world.entities(part).zip(densities.iter().zip(talls)) {
            let Some(row) = world.row(entity, solid.ground) else { continue };
            let file = &files[row];
            if !firsts.iter().any(|(known, _, _)| *known == file) {
                let flowers = more.said(world, entity, tall);
                let flowered = flowers.as_ref().map_or(0, super::flowers::Said::key);
                let key = [density.to_bits(), tall.to_bits(), u32::from(phone), flowered];
                firsts.push((file, key, (density, tall, flowers)));
            }
        }
        let mut wanted = Vec::new();
        for (file, key, said) in firsts {
            let painted = self.grounds.iter().any(|(known, tiled)| known == file && tiled.painted.is_some());
            let made = solid.grass.made.iter().any(|(known, was)| known == file && *was == key);
            if painted && !made {
                wanted.push((file.clone(), key, said));
            }
        }
        for (file, key, (density, tall, flowers)) in wanted {
            let Some(tiled) = self.grounds.iter().find(|(known, _)| *known == file).map(|(_, tiled)| tiled)
            else {
                continue;
            };
            let Some(look) =
                self.meshes.iter().find(|(known, _)| *known == file).map(|(_, parts)| parts[0].1.clone())
            else {
                continue;
            };
            let [low, high] = tiled.heights;
            let tallest = flowers.as_ref().map_or(0.0, super::flowers::Said::tallest).max(tall);
            let heights = [low - 0.1, high + tallest.max(0.0) * 1.5 + 0.5];
            let grown = blades(density);
            let half = grown.len().div_ceil(2);
            let look = crate::meshes::Look { double_sided: true, ..look };
            let mut parts = vec![
                (patch(&grown, grown.len(), phone, heights), look.clone()),
                (patch(&grown[..half], grown.len(), phone, heights), look),
            ];
            if let Some(flowers) = &flowers {
                flowers.grow(&mut parts[0].0, false, heights);
                flowers.grow(&mut parts[1].0, true, heights);
            }
            self.set_model(&format!("{file}{MODEL}"), parts);
            if let Some(solid) = &mut self.solid {
                solid.grass.made.retain(|(known, _)| *known != file);
                solid.grass.made.push((file, key));
            }
        }
    }
}

/// The world's `Grass` parts' draws: of each, the patches of its thing's painted ground
/// within its reach of `eye`, each numbered among its thing's draws in `numbers` (after a
/// scatter's, [`crate::scatter::number`]). The grounds the renderer keeps by name
/// (`tiled`), their grass models as `mesh_of` finds them.
pub(crate) fn grass_draws(
    world: &World,
    solid: &crate::meshes::Components,
    (mesh_of, tiled): crate::meshes::Found<'_>,
    place_of: &dyn Fn(frost_core::Entity) -> Option<frost_core::Place>,
    eye: [f32; 3],
    (draws, numbers): (&mut Vec<(u32, u32, MeshDraw)>, &mut Vec<u32>),
) {
    let part = solid.grass.part;
    if world.len(part) == 0 {
        return;
    }
    let column_f32 = |field: &str| world.column_f32(part, field).expect(crate::meshes::DECLARED);
    let (densities, talls, fars) = (column_f32("density"), column_f32("tall"), column_f32("far"));
    let budgets = world.column_i32(part, "budget").expect(crate::meshes::DECLARED);
    let colours = world.column_i32(part, "color").expect(crate::meshes::DECLARED);
    let layers = world.column_str(part, "layers").expect(crate::meshes::DECLARED);
    let files = world.column_str(solid.ground, "file").expect(crate::meshes::DECLARED);
    let (mut near_patches, mut far_patches) = (0u64, 0u64);
    for (row, entity) in world.entities(part).enumerate() {
        let Some(file) = world.row(entity, solid.ground).map(|at| &files[at]) else { continue };
        let (Some(place), Some(tiled), Some((mesh, 2))) =
            (place_of(entity), tiled(file), mesh_of(&format!("{file}{MODEL}")))
        else {
            continue;
        };
        let Some((painted, _)) = &tiled.painted else { continue };
        let (far, budget) = tier(solid.grass.phone, fars.at(row), budgets.at(row));
        let far = reach(densities.at(row), far, budget);
        if far <= 0.0 {
            continue;
        }
        let m = Mat4::of(&place).0;
        let rows: [[f32; 4]; 3] = std::array::from_fn(|r| [m[r], m[4 + r], m[8 + r], m[12 + r]]);
        // The eye in the ground's own frame, and how far a metre of it is in the world.
        let Some(local) = into(&rows, eye) else { continue };
        let stretch = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt().max(f32::MIN_POSITIVE);
        let reach = far / stretch;
        let [half_x, half_z] = [tiled.grid[2], tiled.grid[3]];
        let across = [((2.0 * half_x) / PATCH).ceil() as i64, ((2.0 * half_z) / PATCH).ceil() as i64];
        let [low, high] = tiled.heights;
        let above = (local[1] - (high + talls.at(row).max(0.0))).max(low - local[1]).max(0.0);
        let cells = |at: f32, half: f32, across: i64| {
            let from = ((at - reach + half) / PATCH).floor() as i64;
            let to = ((at + reach + half) / PATCH).floor() as i64;
            from.max(0)..=to.min(across - 1)
        };
        let colour = Color::rgb(colours.at(row) as u32 & 0xff_ffff);
        // The ground's count of layers: its fourth number under 32 (`set_painted_ground`).
        let code = (mask(&layers[row]) + 65_536 * (painted[3] as u32 % 32)) as f32;
        let own = [low, high, painted[2], code];
        // Its flowers' drifts and heads, how its blades are lit, and its ground's tints
        // where the layer its colour is read from (the first it grows on) is tinted.
        let head = solid.grass.more.head(world, entity);
        let style = solid.grass.more.style(world, entity);
        let first = mask(&layers[row]).trailing_zeros();
        let [low_tint, high_tint] = match tiled.tints {
            [low, high, which] if (which as u32 >> first) & 1 == 1 => [low, high],
            _ => [0.0; 2],
        };
        for j in cells(local[2], half_z, across[1]) {
            for i in cells(local[0], half_x, across[0]) {
                let corner = [i as f32 * PATCH - half_x, j as f32 * PATCH - half_z];
                let dx = (corner[0] - local[0]).max(local[0] - corner[0] - PATCH).max(0.0);
                let dz = (corner[1] - local[2]).max(local[2] - corner[1] - PATCH).max(0.0);
                let near = (dx * dx + dz * dz + above * above).sqrt();
                if near >= reach {
                    continue;
                }
                // Past half its reach only the first half of the blades is ever kept.
                let level = u32::from(near >= reach * 0.5);
                let moved = std::array::from_fn(|r| {
                    let [a, _, c, d] = rows[r];
                    [a, rows[r][1], c, d + a * corner[0] + c * corner[1]]
                });
                let draw = MeshDraw {
                    mesh: mesh + level,
                    rows: moved,
                    color: colour,
                    material: frost_gfx::graph::GRASS,
                    own,
                    look: [style, -1.0, 0.0, 1.0],
                    emission: [talls.at(row).max(0.0), far, 0.0, 0.0],
                    tile: None,
                    skin: 0,
                    dither: 0.0,
                    // No outline (its first); the rest is the grass's own (`grass.wgsl`).
                    outline: [0.0, head, low_tint, high_tint],
                    uv: corner,
                    solid: false,
                    impostors: false,
                };
                draws.push((frost_gfx::graph::GRASS << 24 | (mesh + level), entity.index(), draw));
                numbers.push(number((j * across[0] + i) as usize));
                near_patches += u64::from(level == 0);
                far_patches += u64::from(level == 1);
            }
        }
    }
    frost_profile::count("grass_patches", near_patches);
    frost_profile::count("grass_far_patches", far_patches);
}

/// The number of a grass patch's draw among its thing's: beside a scatter's places
/// ([`crate::scatter::number`]), told apart by its second bit, and casting no shadow.
pub(crate) fn number(at: usize) -> u32 {
    frost_gfx::MANY | (at as u32) << 2 | 0b11
}

/// Where the world's point `at` is in the frame `rows` places in the world; None where it
/// squashes a way flat.
fn into(rows: &[[f32; 4]; 3], at: [f32; 3]) -> Option<[f32; 3]> {
    let a: [[f32; 3]; 3] = std::array::from_fn(|r| [rows[r][0], rows[r][1], rows[r][2]]);
    let d: [f32; 3] = std::array::from_fn(|r| at[r] - rows[r][3]);
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    if det.abs() < f32::MIN_POSITIVE {
        return None;
    }
    // Cramer's rule: each axis the determinant with its column put by `d`.
    let with = |k: usize| {
        let c: [[f32; 3]; 3] =
            std::array::from_fn(|r| std::array::from_fn(|col| if col == k { d[r] } else { a[r][col] }));
        c[0][0] * (c[1][1] * c[2][2] - c[1][2] * c[2][1]) - c[0][1] * (c[1][0] * c[2][2] - c[1][2] * c[2][0])
            + c[0][2] * (c[1][0] * c[2][1] - c[1][1] * c[2][0])
    };
    Some([with(0) / det, with(1) / det, with(2) / det])
}

#[cfg(test)]
mod tests;
