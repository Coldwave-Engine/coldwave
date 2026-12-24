//! Where a thing's hairs are, asked and not drawn: `fur_vertex` of `frost_gfx`'s
//! `shaders/fur.wgsl` over again, over the same coat, instances, joints and view a frame is
//! drawn with, for a tool to read with no graphics device. What is worked out there of light
//! and colour is left out. The two are held together by `tests/hairs.rs`, which draws a coat
//! and looks for each hair where this puts it.

use frost_core::{Entity, World};
use frost_gfx::{Camera, MeshData, MeshDraw, View3};

/// The least of a pixel a hair covers and is still drawn: `FUR_LEAST`.
const LEAST: f32 = 0.2;

type V3 = [f32; 3];

/// One tuft of a coat as a frame draws it: a ribbon that faces the eye, of up to eight hairs.
#[derive(Clone, Debug, PartialEq)]
pub struct Hair {
    /// The thing whose coat it is of.
    pub entity: Entity,
    /// The middle of the ribbon from its root to its tip, in the world.
    pub line: Vec<V3>,
    /// How broad the ribbon is there, in the world.
    pub wide: Vec<f32>,
    /// How much of what is behind it it covers, 0 to 1.
    pub covers: f32,
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn long_of(a: V3) -> f32 {
    dot(a, a).sqrt()
}

fn times(a: V3, by: f32) -> V3 {
    a.map(|n| n * by)
}

fn plus(a: V3, b: V3) -> V3 {
    std::array::from_fn(|k| a[k] + b[k])
}

fn unit(a: V3) -> V3 {
    times(a, 1.0 / long_of(a).max(f32::MIN_POSITIVE))
}

fn mix(a: f32, b: f32, share: f32) -> f32 {
    a + (b - a) * share
}

fn smoothstep(from: f32, to: f32, at: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `fur_random`.
fn random(id: u32) -> [f32; 4] {
    let mut h = id.wrapping_mul(0x9E37_79B1).wrapping_add(0x1656_67B1);
    std::array::from_fn(|_| {
        h ^= h >> 16;
        h = h.wrapping_mul(0x7FEB_352D);
        h ^= h >> 15;
        h = h.wrapping_mul(0x846C_A68B);
        h ^= h >> 16;
        (h >> 8) as f32 / 16_777_216.0
    })
}

/// `fur_way`: a way `coat.rs` packed.
fn way_of(code: f32) -> V3 {
    let word = code as u32;
    let [x, y] = [word & 4095, word >> 12].map(|n| n as f32 / 4095.0 * 2.0 - 1.0);
    let z = 1.0 - x.abs() - y.abs();
    let fold = (-z).max(0.0);
    let [x, y] = [x, y].map(|n| if n >= 0.0 { n - fold } else { n + fold });
    unit([x, y, z])
}

/// The rows of the joints that move corner `at` of `data`, each by its share (`bent`).
fn joints_of(data: &MeshData, at: usize, skin: u32, joints: &[[f32; 4]]) -> Option<[[f32; 4]; 3]> {
    let (which, much) = (data.joints.get(at)?, data.weights.get(at)?);
    let first = skin.checked_sub(1)? as usize;
    let mut rows = [[0.0; 4]; 3];
    for (joint, share) in which.iter().zip(much).filter(|(_, share)| **share != 0.0) {
        for (r, row) in rows.iter_mut().enumerate() {
            let texel = joints.get((first + *joint as usize) * 3 + r)?;
            (0..4).for_each(|k| row[k] += share * texel[k]);
        }
    }
    Some(rows)
}

fn linear(rows: &[[f32; 4]; 3], v: V3) -> V3 {
    rows.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

fn placed(rows: &[[f32; 4]; 3], v: V3) -> V3 {
    let turned = linear(rows, v);
    std::array::from_fn(|k| turned[k] + rows[k][3])
}

fn normal_by(rows: &[[f32; 4]; 3], n: V3) -> V3 {
    unit(frost_gfx::lit::turned_normal(rows.map(|row| [row[0], row[1], row[2]]), n))
}

/// Row `row` of the tuft whose first corner is `first`, as `fur_vertex` places it: where the
/// ribbon's middle is, how broad it is, and how much it covers: nothing where it is not drawn.
fn stands(
    data: &MeshData,
    corner: usize,
    draw: &MeshDraw,
    (joints, view): (&[[f32; 4]], &View3),
) -> (V3, f32, f32) {
    let [_, thick_copy, shown, reach] = draw.outline;
    let copy = (thick_copy / 16.0).floor();
    let id = (data.tangents[corner][3] * 1_048_576.0 + 0.5) as u32;
    let r = random(id.wrapping_add((copy as u32).wrapping_mul(65536)));
    let up = data.uv2s[corner][0].abs() - 1.0;
    let (stood, combed) = (way_of(data.normals[corner][0]), way_of(data.tangents[corner][0]));
    let beside = cross(stood, combed);
    let rows = &draw.rows;
    let scale = long_of([rows[0][0], rows[1][0], rows[2][0]]);
    let grown = f32::from(data.colors[corner][3]) / 255.0;
    let [length, lie, curl, clump] = draw.own;
    let c = &view.clip;
    let ahead_at = |p: V3| c[3] * p[0] + c[7] * p[1] + c[11] * p[2] + c[15];
    // What a pixel of the frame at its own size spans one unit ahead of the eye.
    let one = view.frame_pixel[2];
    let ahead = ahead_at([rows[0][3], rows[1][3], rows[2][3]]);
    let near = smoothstep(60.0, 105.0, length * scale / (one * ahead).max(0.0001));
    let wet = draw.look[0] * mix(1.0, mix(0.35, 1.0, smoothstep(0.1, 0.26, grown)), near);
    let joined = smoothstep(0.0, 0.6, wet);
    let short = 1.0 - smoothstep(0.12, 0.5, grown);
    let grow = ((shown - id as f32) / (0.2 * shown)).clamp(0.0, 1.0);
    let below = if stood[1] < -0.35 && r[3] > 0.33 { 0.0 } else { 1.0 };
    let guard = smoothstep(0.86, 0.9, r[1]) * (1.0 - short) * below * near;
    let mut long = length
        * grown
        * mix(0.42 + 0.75 * r[0], 0.65 + 0.65 * r[0], guard)
        * (1.0 - 0.2 * wet)
        * (1.0 + 0.5 * short);
    let flat_too = (0.85 * joined).max(0.8 * short) * (1.0 - 0.6 * guard);
    let own_way = mix((r[1] - 0.5) * 0.25, (r[3] - 0.5) * 0.5, guard) * (1.0 - flat_too);
    let lean = (mix(lie, 1.0, flat_too) * (1.0 - 0.3 * guard) + own_way).clamp(0.0, 1.0);
    let first = 1.2 * lean;
    let last = (first + 0.3 + 0.5 * (1.0 - lean)).min(1.6);
    let turn = (r[2] - 0.5) * 0.8 * (1.0 - 0.7 * joined);
    let go = plus(times(combed, turn.cos()), times(beside, turn.sin()));
    let (chord, angle) = (mix(first, last, 0.5 * up), mix(first, last, up));
    let toward = |angle: f32| plus(times(stood, angle.cos()), times(go, angle.sin()));
    let mut at = plus(data.positions[corner], times(toward(chord), long * up));
    let mut run = times(toward(angle), long);
    let mut moved = [0.0; 2];
    let long_here = grown.max(0.06);
    let apart = reach * (long_here * long_here.sqrt()).sqrt();
    if copy > 0.5 {
        moved = [r[0] * 71.3, r[1] * 53.7].map(|n| ((n - n.floor()) * 2.0 - 1.0) * (0.15 * apart));
        at = plus(at, plus(times(combed, moved[0]), times(beside, moved[1])));
    }
    let code = data.uv2s[corner][1] as u32;
    let middle = [code & 4095, code >> 12].map(|n| (n as f32 / 4095.0 * 2.0 - 1.0) * reach);
    let middle = [middle[0] - moved[0], middle[1] - moved[1]];
    let far = middle[0].hypot(middle[1]).max(0.000_000_1);
    let pull = (1.0 - 0.85 * guard) * mix(clump, 1.0, 0.95 * joined) * (0.7 * long / far).min(1.0);
    let pull = times(plus(times(combed, middle[0] * mix(1.0, 0.25, joined)), times(beside, middle[1])), pull);
    at = plus(at, times(pull, up * up));
    run = plus(run, times(pull, 2.0 * up));
    let winds = std::f32::consts::TAU * (0.5 + 1.5 * curl);
    let wound = std::f32::consts::TAU * r[2] + up * winds;
    let radius = curl * (1.0 - joined) * (1.0 - short) * 0.16 * long;
    at = plus(at, times(plus(times(beside, wound.cos()), times(stood, wound.sin())), radius * up));
    let round = plus(times(stood, wound.cos()), times(beside, -wound.sin()));
    run = plus(run, times(round, radius * up * winds));
    let mut faces = stood;
    if let Some(by) = joints_of(data, corner, draw.skin, joints) {
        (at, faces, run) = (placed(&by, at), normal_by(&by, stood), unit(linear(&by, run)));
    }
    (at, run) = (placed(rows, at), linear(rows, run));
    let out = normal_by(rows, faces);
    long *= scale;
    let wind = frost_core::Wind { x: view.wind[0], z: view.wind[1], gusts: view.wind[2] };
    let blown = wind.at([at[0], at[2]], view.clock);
    let push = 0.05 / (1.0 + 0.12 * blown[0].hypot(blown[1]))
        * (1.0 + 0.4 * (5.0 * view.clock + std::f32::consts::TAU * r[3]).sin())
        * (long * up * up * (1.0 - 0.8 * wet));
    at = plus(at, [blown[0] * push, 0.0, blown[1] * push]);
    at[1] -= 0.16 * guard * long * up * up;
    run = unit(plus(run, [0.0, -0.32 * guard * up * long_of(run), 0.0]));

    let pixel = one * ahead_at(at);
    let seen = unit(std::array::from_fn(|k| view.eye[k] - at[k]));
    let least = (3.5 * pixel).min(mix(0.5, 0.25, short) * long);
    let broad = mix(1.0, 0.26, guard) * (draw.look[1] * grown.sqrt()).min((0.18 * long).max(least));
    let end = long_of(cross(run, seen)).clamp(mix(0.6, 0.8, joined), 1.0);
    let real = (broad * mix(0.4, 1.0, grow) * mix(1.0, 0.5, joined) / end).max(0.000_000_1);
    let wide = real.max(0.75 * pixel);
    let above = smoothstep(0.25, 0.7, dot(out, seen));
    let tall = smoothstep(2.0, 7.0, long * mix(1.0, mix(0.35, 0.7, near * (1.0 - short)), above) / pixel);
    let covers = draw.look[3] * (real / wide) * tall * smoothstep(0.0, 0.5, grow);
    match dot(out, seen) < -0.45 || covers < LEAST {
        true => (at, 0.0, 0.0),
        false => (at, 2.0 * wide, covers),
    }
}

impl crate::Renderer {
    /// How many tufts of hair a picture of the frame `camera` draws of each thing of `world`
    /// now, drawing nothing, the most first: what a coat costs goes with them.
    pub fn tufts(&mut self, world: &World, camera: Camera) -> Vec<(Entity, u32)> {
        self.view_whole(world, camera);
        let Some(solid) = &self.solid else { return Vec::new() };
        let copies = super::COPIES[usize::from(solid.grass.phone())];
        // Where each coat's meshes begin, and the most tufts of it that are drawn.
        let mut first = 0;
        let coats: Vec<(u32, f32)> = (self.meshes.iter())
            .map(|(name, parts)| {
                let made = |made: &&super::Made| super::name(&made.file, &made.comb) == *name;
                let grown = solid.coats.made.iter().find(made).and_then(|made| made.grown);
                first += parts.len() as u32;
                (first - parts.len() as u32, grown.map_or(0.0, |grown| grown.count as f32 * copies))
            })
            .collect();
        // Every piece of a coat's first copy says how many tufts of it show.
        let mut found: Vec<(Entity, u32)> = Vec::new();
        for ((_, slot), draw) in self.placed.iter().zip(&self.draws) {
            if draw.material != frost_gfx::graph::FUR {
                continue;
            }
            let Some(entity) = world.entity_at(*slot) else { continue };
            let most = coats[coats.partition_point(|(first, _)| *first <= draw.mesh) - 1].1;
            let shown = draw.outline[2].min(most) as u32;
            match found.iter_mut().find(|(known, _)| *known == entity) {
                Some((_, most)) => *most = shown.max(*most),
                None => found.push((entity, shown)),
            }
        }
        found.sort_by_key(|(entity, shown)| (std::cmp::Reverse(*shown), entity.index()));
        found
    }

    /// The view of a frame with every coat it shows whole, as for a picture read back.
    fn view_whole(&mut self, world: &World, camera: Camera) -> Option<View3> {
        let pieces = self.solid.as_mut().is_some_and(|solid| std::mem::take(&mut solid.coats.pieces));
        self.grow_fur(world);
        self.grow_in_pieces(pieces);
        self.frame_view(world, camera)
    }

    /// In a 3D game, the hairs a picture of the frame `camera` at its own size draws of
    /// `world` now, drawing nothing, that touch the box `area` of it (left, top, right and
    /// bottom, 0 to 1 across and down): of the things `of` alone when it names them. Those a
    /// thing before them hides are among them. In the order they are drawn, each thing's.
    pub fn hairs(
        &mut self,
        world: &World,
        camera: Camera,
        area: [f32; 4],
        of: Option<&[Entity]>,
    ) -> Vec<Hair> {
        let Some(view) = self.view_whole(world, camera) else { return Vec::new() };
        let models = self.meshes.iter().flat_map(|(_, parts)| parts.iter().map(|(data, _)| data));
        let models: Vec<&MeshData> = models.collect();
        // A picture's place, 0 to 1 across and down it, and how far across a metre there is.
        let c = &view.clip;
        let on = |p: V3| {
            let [x, y, w] = [0, 1, 3].map(|r| c[r] * p[0] + c[4 + r] * p[1] + c[8 + r] * p[2] + c[12 + r]);
            (w > 0.0).then(|| [(x / w + 1.0) / 2.0, (1.0 - y / w) / 2.0])
        };
        let mut found = Vec::new();
        for ((_, slot), draw) in self.placed.iter().zip(&self.draws) {
            let fur = draw.material == frost_gfx::graph::FUR;
            let Some(entity) = world.entity_at(*slot).filter(|_| fur) else { continue };
            let Some(data) = models.get(draw.mesh as usize) else { continue };
            if of.is_some_and(|of| !of.contains(&entity)) {
                continue;
            }
            // A tuft's corners come from its root to its tip, a pair a row (`Own::corners`).
            let mut at = 0;
            while at < data.positions.len() {
                let id = data.tangents[at][3];
                let own = (at..data.positions.len()).step_by(2);
                let end = own.take_while(|k| data.tangents[*k][3] == id).last().unwrap_or(at) + 2;
                let rows = (at..end).step_by(2).map(|k| stands(data, k, draw, (&self.posing.joints, &view)));
                let rows: Vec<_> = rows.collect();
                at = end;
                let hair = Hair {
                    entity,
                    line: rows.iter().map(|row| row.0).collect(),
                    wide: rows.iter().map(|row| row.1).collect(),
                    covers: rows.iter().map(|row| row.2).fold(0.0, f32::max),
                };
                let Some(line) = hair.line.iter().map(|p| on(*p)).collect::<Option<Vec<_>>>() else {
                    continue;
                };
                if hair.covers > 0.0 && line.windows(2).any(|part| crosses(part[0], part[1], area)) {
                    found.push(hair);
                }
            }
        }
        found
    }
}

/// Whether the line from `a` to `b` touches the box (left, top, right, bottom).
fn crosses(a: [f32; 2], b: [f32; 2], area: [f32; 4]) -> bool {
    let (mut from, mut to) = (0.0f32, 1.0f32);
    for k in 0..2 {
        let (low, high, along) = (area[k] - a[k], area[k + 2] - a[k], b[k] - a[k]);
        if along == 0.0 {
            if low > 0.0 || high < 0.0 {
                return false;
            }
            continue;
        }
        let (one, two) = (low / along, high / along);
        (from, to) = (from.max(one.min(two)), to.min(one.max(two)));
    }
    from <= to
}
