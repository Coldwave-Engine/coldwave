//! Baked light (`[render.baked]`) in a world of kilometres: one with a `Ground` or a `Scatter`
//! and no box written for its probes. There is nothing to bake before it is played: its light
//! is worked out round the eye as the game goes (`frost_render`'s `bake/round.rs`), from its
//! ground's cooked heights and layers' mean colours and from its models made simple
//! (`bake/stands.rs`). Those are made here from the models and their pictures, kept in the
//! cook's cache, and written by `frost export` beside each scene (`SCENE.baked`), where a
//! player, which reads no picture for it, finds them.

use frost_core::World;
use frost_render::bake::{Land, Outdoors, Pace, Round, Scene, Shape};

use super::grounds::Kept;
use super::Painter;

/// What the bytes beside a scene begin with when its light is round the eye.
const MAGIC: &[u8; 8] = b"VRND\x01\0\0\0";

/// How a world's light is kept round the eye, and its models as light meets them, by name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Simple {
    /// Metres between the finest probes.
    pub(crate) spacing: f32,
    /// Probes a step and rays each.
    pub(crate) pace: Pace,
    /// How many times light bounces.
    pub(crate) bounces: u32,
    pub(crate) models: Vec<(String, Shape)>,
}

impl Simple {
    /// Its bytes: the numbers, how many models, then each one's name, with its length, and
    /// shape ([`Shape::put`]).
    #[cfg(feature = "protocol")]
    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend(self.spacing.to_le_bytes());
        for v in [self.pace.probes, self.pace.rays, self.bounces, self.models.len() as u32] {
            out.extend(v.to_le_bytes());
        }
        for (name, shape) in &self.models {
            out.extend((name.len() as u32).to_le_bytes());
            out.extend(name.as_bytes());
            shape.put(&mut out);
        }
        out
    }

    #[cfg(any(not(feature = "protocol"), test))]
    /// Whether `bytes`, the file beside a scene, are such a world's and not a bake.
    pub(crate) fn begins(bytes: &[u8]) -> bool {
        bytes.starts_with(MAGIC)
    }

    #[cfg(any(not(feature = "protocol"), test))]
    /// What [`Simple::to_bytes`] wrote; None when they are cut short.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut rest = bytes.strip_prefix(MAGIC)?;
        let mut numbers = [0u32; 5];
        for v in &mut numbers {
            *v = word(&mut rest)?;
        }
        let [spacing, probes, rays, bounces, count] = numbers;
        let mut models = Vec::new();
        for _ in 0..count {
            let long = word(&mut rest)? as usize;
            let (name, after) = rest.split_at_checked(long)?;
            rest = after;
            models.push((String::from_utf8(name.to_vec()).ok()?, Shape::take(&mut rest)?));
        }
        let pace = Pace { probes, rays };
        rest.is_empty().then_some(Self { spacing: f32::from_bits(spacing), pace, bounces, models })
    }
}

#[cfg(any(not(feature = "protocol"), test))]
fn word(rest: &mut &[u8]) -> Option<u32> {
    let (first, after) = rest.split_first_chunk::<4>()?;
    *rest = after;
    Some(u32::from_le_bytes(*first))
}

/// The mean colour of a picture in linear light: its last level's.
fn mean(picture: &frost_assets::Texture) -> [f32; 3] {
    let last = picture.mips.last().unwrap_or(&picture.rgba);
    let texels = last.as_chunks::<4>().0;
    let sum =
        texels.iter().fold([0.0f32; 3], |sum, p| [0, 1, 2].map(|c| sum[c] + frost_core::linear_of(p[c])));
    sum.map(|v| v / texels.len().max(1) as f32)
}

/// The widest ground of `world` as light meets it: its heights, and at each the colours of its
/// layers by how much each covers. None in a world with none.
fn land(world: &World, kept: &Kept) -> Option<Land> {
    let part = world.component("Ground")?;
    let (files, colors) = (world.column_str(part, "file")?, world.column_i32(part, "color")?);
    let grounds = kept.0.borrow();
    let known = |file: &str| grounds.iter().find(|(name, _)| name == file).map(|(_, ground)| ground);
    let (at, ground, color) = world
        .entities(part)
        .zip(files.iter().zip(colors))
        .filter_map(|(entity, (file, color))| Some((world.own_place(entity)?.at, known(file)?, color)))
        .max_by(|a, b| (a.1.size[0] * a.1.size[1]).total_cmp(&(b.1.size[0] * b.1.size[1])))?;
    let plain = [16, 8, 0].map(|shift| frost_core::linear_of((color >> shift & 255) as u8));
    let sum = |weights: &mut dyn Iterator<Item = f32>, means: &[[f32; 3]]| {
        let (mut out, mut all) = ([0.0f32; 3], 0.0f32);
        for (weight, mean) in weights.zip(means) {
            (0..3).for_each(|c| out[c] += weight * mean[c]);
            all += weight;
        }
        if all > 0.0 {
            out.map(|v| v / all)
        } else {
            plain
        }
    };
    if let Some(painted) = &ground.painted {
        // Its tints are half way from one to the other on the mean.
        let [from, to, tinted] = painted.tints;
        let half = [16, 8, 0].map(|shift| ((from >> shift & 255) + (to >> shift & 255)) as f32 / 200.0);
        let means: Vec<[f32; 3]> = painted
            .layers
            .iter()
            .enumerate()
            .map(|(at, layer)| {
                let own = mean(&layer.colour);
                if tinted >> at & 1 == 1 {
                    [0, 1, 2].map(|c| own[c] * half[c])
                } else {
                    own
                }
            })
            .collect();
        let colour = |i, j| sum(&mut painted.sample(ground.side, i, j), &means);
        return Some(Land::of(at, ground, &colour));
    }
    let means: Vec<[f32; 3]> = ground.layers.iter().map(|layer| mean(&layer.picture)).collect();
    let cell = ground.spacing();
    let colour = |i: u32, j: u32| {
        let along = |k: u32, a: usize| k as f32 * cell[a] - ground.size[a] / 2.0;
        let height = ground.sample(i, j) + at[1] as f32;
        sum(&mut ground.weights(along(i, 0), along(j, 1), height).into_iter(), &means)
    };
    Some(Land::of(at, ground, &colour))
}

impl Painter {
    /// Whether `world`'s light goes round the eye: it has a ground or a scatter.
    #[cfg(feature = "protocol")]
    pub(super) fn wide(&self, world: &World) -> bool {
        !Self::ground_names(world).is_empty() || !self.renderer.scatter_names(world).is_empty()
    }

    /// Lights every frame from now on by the light round the eye of `world` as it stands: its
    /// ground, its scatters' places and its still things (all but those `moving` names), each
    /// the shape `simple` has for its model. A model with none there is not in the light.
    pub(super) fn light_round(&mut self, world: &World, moving: &[String], simple: &Simple) {
        let still = |entity| frost_render::bake::stands_still(world, entity, moving);
        let mut names: Vec<String> = simple.models.iter().map(|(name, _)| name.clone()).collect();
        let mut shapes: Vec<Shape> = simple.models.iter().map(|(_, shape)| shape.clone()).collect();
        let placed = self.renderer.stands(world, self.camera, &still, &mut names);
        shapes.resize(names.len(), Shape::default());
        let outdoors = Outdoors::new(land(world, &self.grounds), &shapes, &placed);
        let glowing = Outdoors::glowing(&shapes, &placed);
        let scene = Scene { outdoors: Some(std::sync::Arc::new(outdoors)), ..glowing };
        let round = Round::new(scene, simple.spacing, simple.pace, simple.bounces);
        self.renderer.set_round(Some((round, moving.to_vec())));
    }

    /// The models of `world` that stand still or are scattered, each as light meets it, made
    /// from its corners and pictures or taken from the cache.
    #[cfg(feature = "protocol")]
    pub(super) fn shapes(
        &mut self,
        world: &World,
        moving: &[String],
        source: &crate::source::Source,
    ) -> Vec<(String, Shape)> {
        let still = |entity| frost_render::bake::stands_still(world, entity, moving);
        let mut names = Vec::new();
        self.renderer.stands(world, self.camera, &still, &mut names);
        let made: Vec<Shape> = names.iter().map(|name| self.shape_of(name, source)).collect();
        names.into_iter().zip(made).collect()
    }

    /// The model `name` as light meets it.
    #[cfg(feature = "protocol")]
    fn shape_of(&self, name: &str, source: &crate::source::Source) -> Shape {
        let painted = std::cell::RefCell::new(Vec::new());
        let surface = |part: &frost_render::bake::Part<'_>| {
            painted.borrow_mut().push(super::baking::paint_of(part));
            frost_render::bake::plain_surface(part)
        };
        let Some(mut scene) = self.renderer.model_scene(name, &surface) else { return Shape::default() };
        let painted = painted.into_inner();
        let pictures = super::baking::named(&painted);
        let code = format!("{}{}", Shape::CODE, include_str!("painted.rs"));
        let text = format!(
            "frost simple\ncode {}\ncuts {:?}\nmodel {}\n{}",
            frost_assets::sha256::sha256(code.as_bytes()),
            painted.iter().map(|(_, uv, cut)| (uv, cut)).collect::<Vec<_>>(),
            frost_assets::sha256::sha256(&scene.key_bytes()),
            self.prints(&pictures, source)
        );
        let key = frost_assets::Key::of_text(&text);
        let cache = crate::cooking::cache().map(|(cache, _)| cache);
        if let Some(shape) =
            cache.and_then(|cache| cache.get(&key)).and_then(|blob| Shape::take(&mut blob.as_slice()))
        {
            return shape;
        }
        let small = self.small(&pictures, source);
        let shown = super::painted::paint(&mut scene, &painted, &small);
        let shape = Shape::of(&scene, &shown);
        if let Some(cache) = cache {
            let mut bytes = Vec::new();
            shape.put(&mut bytes);
            let _ = cache.put(&key, &bytes);
        }
        shape
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_export_writes_a_player_reads_back() {
        let shape = Shape {
            triangles: vec![[[0.0, 1.0, 2.0], [3.0, 4.0, 5.0], [6.0, 7.0, 8.5]]],
            colours: vec![0x1234_5678],
            crown: None,
            glows: vec![([[0.5; 3]; 3], Default::default())],
        };
        let models = vec![("art/a.glb".to_owned(), shape), ("b.glb".to_owned(), Shape::default())];
        let simple = Simple { spacing: 1.5, pace: Pace { probes: 32, rays: 48 }, bounces: 2, models };
        let bytes = simple.to_bytes();
        assert!(Simple::begins(&bytes));
        assert_eq!(Simple::from_bytes(&bytes), Some(simple));
        assert_eq!(Simple::from_bytes(&bytes[..bytes.len() - 1]), None);
    }
}
