//! The pre-cache algorithm, kept only as an independent test oracle for exact doors,
//! tint matching, parent cuts and level selection on arbitrary camera histories.
use super::{Drawn, Model, FADE};
use frost_core::World;
use frost_gfx::{MeshDraw, View3};
use std::collections::HashMap;
type Levels<'a> = (&'a [Model], ([f32; 2], f32, f32), &'a mut Vec<(u32, [(usize, f32); 2])>);
/// Draws every thing of `draws` (as `build` made them, each at its model's level 0) at the
/// levels its size in `view` asks for and fades or cuts it by its distance, as the top of
/// this file says; keeps in `drawn` what each thing was drawn as. `table` is
/// [`Renderer::level_table`]'s.
pub(super) fn reference(
    world: &World,
    (mesh, fars): (frost_core::ComponentId, Option<frost_core::Rows<'_, f32>>),
    (table, (sizes, far, band), drawn): Levels<'_>,
    view: &View3,
    draws: &mut Vec<(u32, u32, MeshDraw)>,
) {
    drawn.clear();
    let model_of = |mesh: u32| {
        table.iter().find(|model| (model.ranges[0].0..model.ranges[0].0 + model.ranges[0].1).contains(&mesh))
    };
    // Each thing's model and place, from its first draw.
    let mut things: HashMap<u32, (&Model, [[f32; 4]; 3])> = HashMap::new();
    // Each part's colour (a `Tints` entry tints one), by its place among the model's parts
    // and by its material's name: a part of another level takes the colour of the part
    // painted with its material, else of the part at its place.
    let mut colours: HashMap<u32, Vec<frost_gfx::Color>> = HashMap::new();
    let mut by_material: HashMap<(u32, &str), frost_gfx::Color> = HashMap::new();
    for (key, slot, draw) in draws.iter() {
        if *key == u32::MAX || draw.tile.is_some() {
            continue;
        }
        if let Some(model) = model_of(draw.mesh) {
            things.entry(*slot).or_insert((model, draw.rows));
            let parts = colours.entry(*slot).or_default();
            let at = (draw.mesh - model.ranges[0].0) as usize;
            if parts.len() <= at {
                parts.resize(at + 1, draw.color);
            }
            parts[at] = draw.color;
            if let Some(Some(name)) = model.materials.get(at) {
                by_material.insert((*slot, name.as_str()), draw.color);
            }
        }
    }
    // What a thing's own size and distance ask for: its level (or two, with a share of the
    // finer), and how much of it the far cut leaves (1 whole, 0 cut).
    let own = |slot: u32| -> Option<(f32, usize, f32)> {
        let (model, rows) = things.get(&slot)?;
        let at = |p: [f32; 3]| rows.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
        let middle: [f32; 3] = std::array::from_fn(|a| (model.low[a] + model.high[a]) / 2.0);
        let (foot, top) =
            (at([middle[0], model.low[1], middle[2]]), at([middle[0], model.high[1], middle[2]]));
        let seen = |p: [f32; 3]| {
            let c = |r: usize| {
                view.clip[r] * p[0] + view.clip[4 + r] * p[1] + view.clip[8 + r] * p[2] + view.clip[12 + r]
            };
            (c(3) > 0.0).then(|| c(1) / c(3))
        };
        let size = match (seen(foot), seen(top)) {
            (Some(a), Some(b)) => (b - a).abs() / 2.0,
            _ => 1.0,
        };
        let centre = at(middle);
        let away = (0..3).map(|a| (centre[a] - view.eye[a]).powi(2)).sum::<f32>().sqrt();
        // Its own far cut, else the project's.
        let row = fars.and(world.entity_at(slot)).and_then(|entity| world.row(entity, mesh));
        let cut = row.and_then(|row| fars?.get(row)).filter(|cut| *cut > 0.0).unwrap_or(far);
        let left = match cut > 0.0 {
            true => ((cut - away) / (cut * FADE)).clamp(0.0, 1.0),
            false => 1.0,
        };
        // Below how many sizes it is, and the share of the finer of two in a band.
        let level = sizes.iter().filter(|size_at| size < **size_at).count();
        let share = sizes.iter().enumerate().find_map(|(at, size_at)| {
            let (low, high) = (size_at * (1.0 - band), size_at * (1.0 + band));
            (band > 0.0 && (low..high).contains(&size)).then(|| (at, (size - low) / (high - low)))
        });
        Some((left, level, share.map_or(-1.0, |(at, share)| at as f32 + share)))
    };
    let mut decided: HashMap<u32, Option<Drawn>> = HashMap::new();
    let mut decide = |slot: u32| -> Option<Drawn> {
        if let Some(known) = decided.get(&slot) {
            return *known;
        }
        let (model, _) = things.get(&slot)?;
        let (mut left, level, band) = own(slot)?;
        // Cut and faded with the farthest of what it is under.
        if let Some(entity) = world.entity_at(slot) {
            for above in world.parents(entity).0 {
                if let Some((above_left, _, _)) = own(above.index()) {
                    left = left.min(above_left);
                }
            }
        }
        let made = match (left, band) {
            (left, _) if left <= 0.0 => None,
            // Fading out: one level, the nearer of the two in a band, through the door.
            (left, _) if left < 1.0 => Some(Drawn { first: (model.places[level], left), second: None }),
            (_, band) if band >= 0.0 => {
                let finer = band.floor() as usize;
                let share = band.fract().max(f32::MIN_POSITIVE);
                let (a, b) = (model.places[finer], model.places[(finer + 1).min(2)]);
                match a == b {
                    true => Some(Drawn { first: (a, 0.0), second: None }),
                    false => Some(Drawn { first: (a, share), second: Some((b, -share)) }),
                }
            }
            _ => Some(Drawn { first: (model.places[level], 0.0), second: None }),
        };
        decided.insert(slot, made);
        made
    };
    let (mut culled, mut counts, mut out) = (0u64, [0u64; 3], Vec::with_capacity(draws.len()));
    let mut done: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for (key, slot, draw) in draws.drain(..) {
        let Some(model) = (key != u32::MAX && draw.tile.is_none()).then(|| model_of(draw.mesh)).flatten()
        else {
            out.push((key, slot, draw));
            continue;
        };
        if !done.insert(slot) {
            continue;
        }
        let Some(chosen) = decide(slot) else {
            culled += 1;
            continue;
        };
        let level = |place: usize| model.places.iter().position(|at| *at == place).unwrap_or(0);
        for (place, door) in std::iter::once(chosen.first).chain(chosen.second) {
            let (first, count) = model.ranges[level(place)];
            counts[level(place)] += 1;
            for mesh in first..first + count {
                let key = draw.material << 24 | mesh;
                let at = (mesh - first) as usize;
                let named = table.get(place).and_then(|drawn| drawn.materials.get(at)?.as_deref());
                let same = named.and_then(|name| by_material.get(&(slot, name)));
                let part = same.or_else(|| colours.get(&slot).and_then(|parts| parts.get(at)));
                let color = part.copied().unwrap_or(draw.color);
                let dither = if door >= 1.0 { 0.0 } else { door };
                out.push((key, slot, MeshDraw { mesh, color, dither, ..draw }));
            }
        }
        let second = chosen.second.unwrap_or((usize::MAX, 0.0));
        drawn.push((slot, [chosen.first, second]));
    }
    *draws = out;
    for (at, count) in counts.iter().enumerate() {
        frost_profile::count(["lod0", "lod1", "lod2"][at], *count);
    }
    frost_profile::count("far_culled", culled);
}
