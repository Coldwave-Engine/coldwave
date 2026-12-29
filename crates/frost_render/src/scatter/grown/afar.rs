//! What a painted ground shows of the cover grown on it, past where that is grown: a picture
//! over the whole ground of the cover's own colour and how much of the ground it hides, by
//! the rules its kinds are grown by and their models' own colours, so a drift of flowers is
//! still a drift of their colour on a hill nothing is grown on. `frost_gfx`'s `painted.wgsl`
//! mixes it in, in grains, from where the first kind thins out to where the last is gone.
//!
//! A kind that takes over from others far off (it has a `near`) stands for them: it is no
//! part of the picture, and takes the painted colour as its ground's.

use std::sync::Arc;

use frost_assets::Texture;
use frost_gfx::{split, GfxError, MeshData};

use super::{linear, Field, Kind};
use crate::meshes::Parts;

/// Most of a ground's layers one that shows its cover has: past them, their weights take the
/// place of the picture.
pub(super) const LAYERS: usize = 12;

/// How much more of the cover an eye far off sees than one above it: it looks along it.
pub(super) const ALONG: f32 = 2.5;

/// What an eye far off sees of a crop where all of it stands.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Shown {
    /// Its colour in linear light, higher parts of it more: they hide the lower.
    colour: [f32; 3],
    /// Square metres of it over a square metre of ground, and those times their height.
    much: f32,
    high: f32,
    /// The part of its colour that is its own, not taken from the ground.
    own: f32,
}

impl Shown {
    /// Of a crop of `kind`, its copies the model `body`; `average` is a picture's colour and
    /// alpha, None where it is not known: such a part is taken to be of its ground's colour.
    pub(super) fn of(kind: &Kind, body: &Parts, average: impl Fn(&str) -> Option<[f32; 4]>) -> Self {
        let Some(rule) = kind.grown.filter(|rule| rule.near[1] <= 0.0) else { return Self::default() };
        let (mut much, mut high, mut known, mut colour) = (0.0f32, 0.0f32, 0.0f32, [0.0f32; 3]);
        for (data, look) in body.iter() {
            let picture = look.base.as_deref().map_or(Some([1.0; 4]), &average);
            let [.., alpha] = picture.unwrap_or([1.0; 4]);
            for corners in data.indices.as_chunks::<3>().0 {
                let area = area(data, corners) * alpha;
                let lifted = area
                    * corners.iter().map(|at| data.positions[*at as usize][1].max(0.0)).sum::<f32>()
                    / 3.0;
                (much, high) = (much + area, high + lifted);
                let Some(picture) = picture else { continue };
                known += lifted;
                for (channel, sum) in colour.iter_mut().enumerate() {
                    let of =
                        |at: &u32| data.colors.get(*at as usize).map_or(1.0, |color| linear(color[channel]));
                    *sum += lifted * picture[channel] * corners.iter().map(of).sum::<f32>() / 3.0;
                }
            }
        }
        let tint = [kind.tint.r, kind.tint.g, kind.tint.b].map(linear);
        let size = (rule.scale[0] + rule.scale[1]) / 2.0;
        // Seen from any side, a sheet hides half its area.
        let whole = rule.density / 100.0 * size * size * 0.5;
        Self {
            colour: std::array::from_fn(|at| colour[at] / known.max(1e-9) * tint[at]),
            much: much * whole,
            high: high * whole * size,
            own: known / high.max(1e-9) * (1.0 - rule.blend),
        }
    }
}

/// How large the triangle of `corners` is.
fn area(data: &MeshData, corners: &[u32; 3]) -> f32 {
    let [a, b, c] = corners.map(|at| data.positions[at as usize]);
    let (u, v): ([f32; 3], [f32; 3]) =
        (std::array::from_fn(|k| b[k] - a[k]), std::array::from_fn(|k| c[k] - a[k]));
    let across = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    across.iter().map(|n| n * n).sum::<f32>().sqrt() / 2.0
}

/// Linear light as an sRGB byte's part of 1.
fn encoded(light: f32) -> f32 {
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.min(1.0).powf(1.0 / 2.4) - 0.055
    }
}

impl Field {
    /// The colour (sRGB, 0 to 1) of what stands where its crops have `shares`, and how much of
    /// the ground that hides.
    pub(super) fn hidden(&self, shares: &[f32]) -> [f32; 4] {
        let (mut much, mut high, mut own, mut colour) = (0.0, 0.0, 0.0, [0.0f32; 3]);
        for (crop, share) in self.crops.iter().zip(shares) {
            let shown = &crop.shown;
            much += share * shown.much;
            high += share * shown.high;
            let mine = share * shown.high * shown.own;
            own += mine;
            colour.iter_mut().zip(shown.colour).for_each(|(sum, of)| *sum += mine * of);
        }
        if own <= 0.0 {
            return [0.0; 4];
        }
        let [r, g, b] = colour.map(|sum| encoded(sum / own));
        [r, g, b, (1.0 - (-ALONG * much).exp()) * own / high]
    }

    /// Metres from the eye the ground begins to show it, and shows all of it.
    pub(super) fn reach(&self) -> [f32; 2] {
        let grown = || self.crops.iter().filter(|crop| crop.shown.own > 0.0);
        let from = grown().map(|crop| crop.far[0]).fold(f32::MAX, f32::min);
        [from, grown().map(|crop| crop.far[1]).fold(0.0, f32::max)]
    }

    /// The picture of it over the whole ground, its rows from -z, with every level.
    pub(super) fn afar(&self) -> Texture {
        let long = self.ground.size[0].max(self.ground.size[1]);
        let side = if long > 512.0 { 512 } else { 256 };
        let mut rgba = vec![0u8; side * side * 4];
        let rows = side.div_ceil(split::parts(side, 16));
        split::each(rgba.chunks_mut(rows * side * 4).enumerate(), |(part, rgba)| {
            let mut weights = Vec::new();
            for (at, texel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                // Where the device reads the texel: as its weights, half a sample out.
                let on = |n: usize, axis: usize| {
                    let (size, last) = (self.ground.size[axis], (self.ground.side - 1) as f32);
                    let sample = (n as f32 + 0.5) / side as f32 * (last + 1.0) - 0.5;
                    ((sample / last).clamp(0.0, 1.0) - 0.5) * size * 0.999_999
                };
                let place = (on(at % side, 0), on(part * rows + at / side, 1));
                let hidden = self.shares(place, &mut weights).map(|(_, shares)| self.hidden(&shares));
                *texel = hidden.unwrap_or_default().map(|n| (n * 255.0).round() as u8);
            }
        });
        // Where nothing stands it is of the whole's colour, none of it: no dark edge is mixed in.
        let mut whole = [0u64; 4];
        for [r, g, b, share] in rgba.as_chunks::<4>().0.iter().map(|texel| texel.map(u64::from)) {
            whole.iter_mut().zip([r * share, g * share, b * share, share]).for_each(|(sum, n)| *sum += n);
        }
        let [r, g, b, _] = whole.map(|sum| (sum / whole[3].max(1)) as u8);
        for texel in rgba.as_chunks_mut::<4>().0.iter_mut().filter(|texel| texel[3] == 0) {
            *texel = [r, g, b, 0];
        }
        Texture::made(side as u32, side as u32, rgba, true, 0)
    }
}

impl crate::Renderer {
    /// Keeps the average of a model's picture, its smallest level's, for the colour of what is
    /// grown of it.
    pub(crate) fn keep_average(&mut self, name: &str, smallest: &[u8]) {
        let Some(solid) = &mut self.solid else { return };
        let texels = smallest.as_chunks::<4>().0;
        let mean =
            |of: &dyn Fn(&[u8; 4]) -> f32| texels.iter().map(of).sum::<f32>() / texels.len().max(1) as f32;
        let [r, g, b] = [0, 1, 2].map(|at| mean(&|texel| linear(texel[at])));
        let average = [r, g, b, mean(&|texel| f32::from(texel[3]) / 255.0)];
        solid.growing.get_mut().averages.insert(name.to_owned(), average);
    }

    /// Paints on each painted ground what is grown on it, where its layers leave a place for
    /// the picture; says whether any was.
    pub(super) fn show_cover(&mut self) -> Result<bool, GfxError> {
        let Some(solid) = &mut self.solid else { return Ok(false) };
        let layers =
            |field: &Field| field.ground.painted.as_ref().map_or(usize::MAX, |painted| painted.layers.len());
        let shows = |field: &&Field| layers(field) <= LAYERS && field.reach()[1] > 0.0;
        let made: Vec<_> = solid
            .growing
            .get_mut()
            .fields
            .iter()
            .filter(shows)
            .map(|field| (field.name.clone(), field.reach(), field.afar()))
            .collect();
        for (ground, reach, Texture { width, height, rgba, mips, .. }) in &made {
            let Some((_, tiled)) = self.grounds.iter_mut().find(|(known, _)| known == ground) else {
                continue;
            };
            // Two whole numbers of metres in one an f32 holds.
            let [from, to] = reach.map(|n| n.round().clamp(1.0, 4095.0));
            tiled.tints[3] = from + 4096.0 * to;
            let picture = format!("{ground}#cover");
            if let Some((_, parts)) = self.meshes.iter_mut().find(|(known, _)| known == ground) {
                Arc::make_mut(parts)[0].1.glow = Some(picture.clone());
            }
            let levels = std::iter::once(rgba).chain(mips).cloned().collect();
            self.set_model_picture(&picture, *width, *height, levels)?;
        }
        Ok(!made.is_empty())
    }
}
