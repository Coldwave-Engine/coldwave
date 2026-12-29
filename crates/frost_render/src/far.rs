//! Models drawn from their far pictures (`frost_assets::far`): one that is small in the
//! picture is a square with pictures of it from the way it is seen, lit as the model is, and
//! casts its shadow from a card, whatever number of triangles it has.
//!
//! With no setting written a model has them when it is worth it: it has more triangles than
//! a frame of its pictures has pixels ([`MANY`]), so that far off they are smaller than the
//! picture's own, and a scatter strews it or the world holds several things of it
//! ([`SEVERAL`]); or it has fewer ([`SOME`]) and so many places that as they are drawn far
//! off, at its last level, they are a load ([`LOAD`]). It is then drawn from them under
//! [`SIZE`] of the picture's height, where a frame is about as large as it is in a picture
//! 1080 pixels tall. `[lods] impostor` is another size for all, 0 for none; a scatter's kind
//! may say its own (`impostor`), and then has them whatever its triangles. A model with bones
//! never has: its pictures are of one pose.
//!
//! What nobody asked for changes no picture for the worse: a model that glows or is see-through
//! in part, or one drawn with a material that moves its corners or reads what a square has not
//! (`impostor::lost`), or its parts with several, is drawn as itself however far, unless its kind says `impostor`
//! ([`Renderer::far_size`], which every place that draws one asks).
//!
//! The host asks which ([`Renderer::far_wanted`]), cooks or reads them, and hands them over
//! ([`Renderer::set_far`]). A thing's are one more level of its model (`lods.rs`), a mesh of
//! one place; a scatter's kind has every place of it in meshes of its own
//! (`scatter/far.rs`).

use frost_core::World;
use frost_gfx::{impostor, MeshData};

use crate::Renderer;

/// The part of the picture's height under which a model is drawn from its far pictures, by
/// the longest side of its box as if it stood upright, unless the project says.
pub const SIZE: f32 = 0.05;
/// More triangles than this are worth pictures: a frame's pixels.
const MANY: usize = (frost_assets::far::FRAME * frost_assets::far::FRAME) as usize;
/// As many things of one model are worth pictures of it.
const SEVERAL: usize = 8;
/// Fewer triangles than this are as good as a square.
const SOME: usize = 512;
/// As many triangles in all of a model's places, at its last level, are worth pictures of it.
const LOAD: usize = 1_000_000;
/// How far either way of the size a scatter's place and its square are both drawn at least, as a
/// part of it. The device works a place's size out by its own arithmetic, so without a band
/// a place at the size could be drawn as neither.
const LEAST: f32 = 0.002;

/// The band about the size, for one asked to be this wide.
pub(crate) fn band(asked: f32) -> f32 {
    asked.max(LEAST)
}

/// The far pictures the renderer has.
#[derive(Debug)]
pub(crate) struct Fars {
    /// The project's size for every model; 0: none.
    pub(crate) size: f32,
    shapes: Vec<(String, Shape)>,
}

impl Default for Fars {
    fn default() -> Self {
        Self { size: SIZE, shapes: Vec::new() }
    }
}

/// What a model's far places are made of, its pictures by name.
#[derive(Clone, Debug)]
pub(crate) struct Shape {
    pub(crate) kind: impostor::Kind,
    pub(crate) card: [f32; 5],
    pub(crate) look: crate::Look,
}

/// The name of the pictures `model` (its name among the game's models) is drawn with far off:
/// its colours, or its normals.
pub fn far_picture(model: &str, normal: bool) -> String {
    format!("{model}#far{}", if normal { ".normal" } else { "" })
}

/// The name the mesh of one far place of `model` is kept by, a level of it.
pub(crate) fn far_level(model: &str) -> String {
    format!("{model}#far")
}

impl Renderer {
    /// Draws every model from its far pictures under `size` of the picture's height
    /// (`[lods] impostor`), but for a scatter's kind that says its own; 0: none is.
    pub fn set_far_size(&mut self, size: f32) {
        self.lods.fars.size = size;
        self.lods.table = None;
    }

    /// The part of the picture's height under which `model`, drawn with `material` (empty:
    /// none), is drawn from its far pictures, where it has any; 0: never. What its scatter's
    /// kind `said`, or the project's size where they show it as it is.
    pub(crate) fn far_size(&self, model: &str, material: &str, said: Option<f32>) -> f32 {
        let shown = self.whole(model, material).is_some_and(|name| {
            let number = self.materials.iter().position(|known| known == name);
            number.and_then(|at| self.lods.cache.near.get(at)) != Some(&true)
        });
        said.unwrap_or(if shown { self.far_of(model) } else { 0.0 })
    }

    /// The project's size for `model`, whatever it is drawn with, where its pictures show it.
    pub(crate) fn far_of(&self, model: &str) -> f32 {
        if self.far_loses(model).is_some() {
            0.0
        } else {
            self.lods.fars.size
        }
    }

    /// What far pictures of `model` would not show of it.
    pub fn far_loses(&self, model: &str) -> Option<&'static str> {
        let mut looks = self.model(model)?.iter().map(|(_, look)| look);
        looks.find_map(|look| match look.glow_factor {
            [r, g, b, _] if r.max(g).max(b) > 0.0 => Some("glows"),
            _ => look.blend.then_some("is see-through in part"),
        })
    }

    /// The models worth far pictures: those a kind of a scatter asks for (true: it said so
    /// itself), or that this file's rule finds worth them, each by its name among the game's.
    pub fn far_wanted(&self, world: &World) -> Vec<(String, bool)> {
        // Of each model: how many places a scatter and how many things draw it far off with
        // nothing said, and whether a kind says so.
        let mut drawn: std::collections::BTreeMap<&str, (usize, usize, bool)> = Default::default();
        for kind in self.strewn().flat_map(|(_, strewn)| &strewn.kinds) {
            if self.far_size(&kind.model, &kind.material, kind.impostor) > 0.0 {
                let (strewn, _, said) = drawn.entry(&kind.model).or_default();
                *strewn += if kind.impostor.is_none() { kind.rows.len() } else { 0 };
                *said |= kind.impostor.is_some();
            }
        }
        if let Some(solid) = &self.solid {
            // The files past the things' are the speck models'.
            for ((_, material), name) in solid.drawn_with(world).zip(solid.files(world)) {
                if self.far_size(name, material, None) > 0.0 {
                    drawn.entry(name).or_default().1 += 1;
                }
            }
        }
        let worth = |name: &str, strewn: usize, things: usize| {
            let triangles = |name: &str| -> usize {
                self.model(name).map_or(0, |parts| parts.iter().map(|(data, _)| data.indices.len() / 3).sum())
            };
            let (whole, last) = (triangles(name), triangles(self.last_level(name)));
            (whole > MANY && (strewn > 0 || things >= SEVERAL))
                || (whole > SOME && last * (strewn + things) >= LOAD)
        };
        let wanted =
            drawn.into_iter().filter(|(name, (strewn, things, said))| *said || worth(name, *strewn, *things));
        wanted.map(|(name, (.., said))| (name.to_owned(), said)).collect()
    }

    /// Has `model` drawn far off from the pictures `made` of it, which the host hands over
    /// under [`far_picture`]'s names.
    pub fn set_far(&mut self, model: &str, made: &frost_assets::far::Impostor) {
        let (low, high, reach, frames) = (made.low, made.high, made.reach, made.frames);
        let shape = Shape {
            kind: impostor::Kind { low, high, reach, frames, alpha: self.model(model).map_or(255, alpha) },
            card: made.card,
            look: crate::Look {
                base: Some(far_picture(model, false)),
                normal: Some(far_picture(model, true)),
                // Its third number, a normal picture's strength, is how dense it is, and its
                // fourth, how much its occlusion picture (it has none) darkens, how much of it
                // faces away.
                factors: [made.surface[0], made.surface[1], made.dense, made.away],
                glow_factor: [0.0, 0.0, 0.0, f32::from(frost_assets::far::CUTOFF) / 255.0],
                double_sided: true,
                ..crate::Look::default()
            },
        };
        // One place where the model stands: its square, and the card the shadows take.
        let stands = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
        let mut data = MeshData::default();
        impostor::square(&shape.kind, &stands, &mut data);
        impostor::card(&shape.kind, &shape.card, &stands, &mut data);
        let (low, high) = held(&shape.kind, &stands);
        impostor::hold(low, high, &mut data);
        self.set_model(&far_level(model), vec![(data, shape.look.clone())]);
        self.lods.fars.shapes.retain(|(known, _)| known != model);
        self.lods.fars.shapes.push((model.to_owned(), shape));
        self.strew_far();
    }

    /// The models with far pictures.
    pub fn far_models(&self) -> impl Iterator<Item = &str> {
        self.lods.fars.shapes.iter().map(|(model, _)| model.as_str())
    }

    /// Each scatter's kind that asks for its model's far pictures itself and has them: its
    /// scatter's file, its model and the material they are drawn with, by name (empty: none;
    /// None: its parts have several, so none is).
    pub fn far_asked(&self) -> impl Iterator<Item = (&str, &str, Option<&str>)> {
        self.strewn().flat_map(move |(file, strewn)| {
            let asked = strewn.kinds.iter().filter(|kind| kind.flat.is_some() && kind.impostor.is_some());
            asked.map(move |kind| {
                (file.as_str(), kind.model.as_str(), self.whole(&kind.model, &kind.material))
            })
        })
    }

    /// What `model`'s far places are made of, where it has pictures.
    pub(crate) fn far_shape(&self, model: &str) -> Option<&Shape> {
        self.lods.fars.shapes.iter().find(|(known, _)| known == model).map(|(_, shape)| shape)
    }
}

/// The alpha of a model's corners, their mean by how large its triangles are.
fn alpha(parts: &crate::Parts) -> u8 {
    let (mut sum, mut whole) = (0.0f64, 0.0f64);
    for (data, _) in parts.iter() {
        for three in data.indices.as_chunks::<3>().0 {
            let [a, b, c] = three.map(|at| data.positions[at as usize].map(f64::from));
            let [u, v] = [b, c].map(|to| [to[0] - a[0], to[1] - a[1], to[2] - a[2]]);
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let large = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let alphas =
                three.map(|at| data.colors.get(at as usize).map_or(255.0, |color| f64::from(color[3])));
            sum += large * alphas.iter().sum::<f64>() / 3.0;
            whole += large;
        }
    }
    if whole > 0.0 {
        (sum / whole).round() as u8
    } else {
        255
    }
}

/// A box that holds a far place of `kind` that stands by `rows`: its square whichever way it
/// is seen, and its card, pushed from the sun as far as it is wide.
pub(crate) fn held(kind: &impostor::Kind, rows: &impostor::Place) -> ([f32; 3], [f32; 3]) {
    let centre: [f32; 3] = std::array::from_fn(|a| (kind.low[a] + kind.high[a]) / 2.0);
    let middle = rows.map(|r| r[0] * centre[0] + r[1] * centre[1] + r[2] * centre[2] + r[3]);
    let most = (0..3).map(|a| rows.iter().map(|row| row[a] * row[a]).sum::<f32>().sqrt());
    let reach = 2.0 * kind.reach * most.fold(0.0, f32::max);
    (middle.map(|n| n - reach), middle.map(|n| n + reach))
}

#[cfg(test)]
mod tests {
    /// Four corners of two triangles, one eight times as large as the other: the alpha a far
    /// place's material reads is mostly the large one's, and all of it with no colours.
    #[test]
    fn a_far_place_s_alpha_is_its_model_s_mean_by_how_large_its_triangles_are() {
        let mut data = frost_gfx::MeshData {
            positions: vec![
                [0.0; 3],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0; 3],
                [4.0, 0.0, 0.0],
                [0.0, 2.0, 0.0],
            ],
            indices: vec![0, 1, 2, 3, 4, 5],
            ..Default::default()
        };
        let mean = |data: &frost_gfx::MeshData| super::alpha(&vec![(data.clone(), crate::Look::default())]);
        assert_eq!(mean(&data), 255);
        data.colors = [[9, 9, 9, 0]; 3].into_iter().chain([[9, 9, 9, 180]; 3]).collect();
        assert_eq!(mean(&data), 160);
        assert_eq!(mean(&frost_gfx::MeshData::default()), 255);
    }
}
