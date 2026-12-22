//! 2D skins: a picture bent by a skeleton's bones. A skin (`[skins.NAME]`, handed over by
//! [`Renderer::set_skin`]) is points on its picture and triangles between them; each point
//! lists the bones that move it, with its place in each bone's own units and how much that
//! bone moves it, as Spine's weighted meshes are. Where a point is drawn depends only on
//! where its bones are now: the weighted sum of its places carried by each bone's whole
//! place ([`frost_core::World::place`], the parents' composition a `Rect` under a bone is
//! drawn by). There is no rest pose to keep, and the pose is the bones' fields, which the
//! checksum holds.
//!
//! A thing with `Skin = { of = "NAME" }` draws it, its bones found from that thing as a
//! clip's keys find theirs ([`frost_core::World::bone`]). Each triangle is one quad of
//! [`frost_gfx::ShapeKind::Triangle`], its corners and their places on the picture two rows
//! of the batch's numbers: drawn by the shapes' pipeline as a box with a picture is, with
//! no pipeline of its own, the same on the three backends.

use frost_core::{ComponentId, Entity, Place, Schema, Value, World};
use frost_gfx::{Color, Quad, Shape, ShapeKind};

use crate::Renderer;

/// A skin as a project gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skin {
    /// The picture it shows, as a `Sprite` names one.
    pub image: String,
    /// Its points, in the order its triangles count them.
    pub points: Vec<SkinPoint>,
    /// Its triangles, three points each, by their place in `points`.
    pub triangles: Vec<[u32; 3]>,
}

/// One point of a skin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkinPoint {
    /// Its place on the picture, in the picture's pixels from its top-left corner.
    pub at: [f32; 2],
    /// The bones that move it: each one's name, the point's place in its own units (x
    /// along it, y across, as a thing under it is placed) and how much of the point it
    /// moves. The weights add up to 1.
    pub bones: Vec<(String, [f32; 2], f32)>,
}

/// The `Skin` part: the skin a thing draws (`of`, empty for none) and its layer.
pub(crate) fn schema() -> Schema {
    Schema::new("Skin").field("of", Value::Str(String::new())).field("layer", Value::I32(0))
}

/// How many versions of the world a skin's bones are found at (`Skins::rows`).
const STAMP: usize = 6;

/// A skin handed over, with its bones' names once each and every point's bones by their
/// place among those.
#[derive(Debug)]
struct Known {
    name: String,
    skin: Skin,
    bones: Vec<String>,
    weights: Vec<Vec<(u32, [f64; 2], f64)>>,
}

/// The skins, the `Skin` part, and the triangles of the batch built last.
#[derive(Debug)]
pub(crate) struct Skins {
    part: ComponentId,
    skins: Vec<Known>,
    /// Of every `Skin` row, the skin it draws and where its bones start in `bones`, found at
    /// these versions of the world's names, which world it is, `Skin`'s rows and its `of`,
    /// and `Parent`'s rows and its `of`: a bone is found through the things a skin is under.
    rows: Vec<Option<(usize, usize)>>,
    stamp: [u64; STAMP],
    /// The bones found, each skin's in its order: None where no thing is that bone.
    bones: Vec<Option<Entity>>,
    /// The places of the bones of the skin being drawn, and of its points: reused.
    places: Vec<Option<Place>>,
    points: Vec<[f32; 2]>,
    /// The triangles of the batch built last: each one's layer, its thing and its quad.
    pub(crate) made: Vec<(i32, Entity, Quad)>,
}

impl Skins {
    pub(crate) fn new(part: ComponentId) -> Self {
        Self {
            part,
            skins: Vec::new(),
            rows: Vec::new(),
            stamp: [u64::MAX; STAMP],
            bones: Vec::new(),
            places: Vec::new(),
            points: Vec::new(),
            made: Vec::new(),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.skins.len()
    }

    /// Finds each `Skin` row's skin and bones again, when a name, a parent or a row changed.
    fn find(&mut self, world: &World) {
        let parent = world.component("Parent");
        let stamp = [
            world.names_version(),
            world.lineage(),
            world.rows_version(self.part),
            world.version(self.part, "of").unwrap_or(0),
            parent.map_or(0, |parent| world.rows_version(parent)),
            parent.and_then(|parent| world.version(parent, "of")).unwrap_or(0),
        ];
        if self.stamp == stamp {
            return;
        }
        self.rows.clear();
        self.bones.clear();
        let ofs = world.column_str(self.part, "of").unwrap_or_default();
        for (entity, of) in world.entities(self.part).zip(ofs) {
            let skin = self.skins.iter().position(|known| known.name == *of);
            self.rows.push(skin.map(|skin| (skin, self.bones.len())));
            if let Some(skin) = skin {
                self.bones.extend(self.skins[skin].bones.iter().map(|bone| world.bone(entity, bone)));
            }
        }
        self.stamp = stamp;
    }

    /// Makes the triangles of every skin drawn (`made`), each with its two rows put at the
    /// end of `numbers`. A skin whose picture is not loaded, or a bone of which is missing
    /// or has no place, draws nothing (the load said so: [`Renderer::check_skins`]).
    pub(crate) fn triangles(
        &mut self,
        world: &World,
        (named, pictures): (&std::collections::HashMap<String, u32>, &[crate::Picture]),
        numbers: &mut Vec<[f32; 8]>,
    ) {
        self.made.clear();
        if world.len(self.part) == 0 || self.skins.is_empty() {
            return;
        }
        self.find(world);
        let layers = world.column_i32(self.part, "layer").unwrap_or_default();
        for (row, entity) in world.entities(self.part).enumerate() {
            let Some((skin, first)) = self.rows.get(row).copied().flatten() else { continue };
            let Known { skin, bones: names, weights: weighted, .. } = &self.skins[skin];
            let Some(image) = named.get(&skin.image).copied() else { continue };
            let spread = pictures[image as usize].spread();
            let bones = &self.bones[first..first + names.len()];
            self.places.clear();
            self.places.extend(bones.iter().map(|bone| bone.and_then(|bone| world.place(bone))));
            if self.places.iter().any(Option::is_none) {
                continue;
            }
            self.points.clear();
            for weights in weighted {
                let mut at = [0.0f64; 2];
                for &(bone, place, weight) in weights {
                    let Some(bone) = self.places[bone as usize] else { continue };
                    let local = Place { at: [place[0], place[1], 0.0], ..Place::ORIGIN };
                    let moved = bone.compose(&local).at;
                    at = [at[0] + moved[0] * weight, at[1] + moved[1] * weight];
                }
                self.points.push(at.map(|side| side as f32));
            }
            let layer = layers.get(row).unwrap_or(0);
            for corners in &skin.triangles {
                let [a, b, c] = corners.map(|point| self.points[point as usize]);
                let (left, right) = (a[0].min(b[0]).min(c[0]), a[0].max(b[0]).max(c[0]));
                let (bottom, top) = (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
                let (w, h) = (right - left, top - bottom);
                if w <= 0.0 || h <= 0.0 {
                    continue;
                }
                let middle = ((left + right) / 2.0, (bottom + top) / 2.0);
                let part = |p: [f32; 2]| [(p[0] - middle.0) / w, (p[1] - middle.1) / h];
                let [pa, pb, pc] = [part(a), part(b), part(c)];
                let on = |point: u32| {
                    let at = skin.points[point as usize].at;
                    [at[0] / spread.0 as f32, at[1] / spread.1 as f32]
                };
                let [ua, ub, uc] = corners.map(on);
                numbers.push([pa[0], pa[1], pb[0], pb[1], pc[0], pc[1], 0.0, 0.0]);
                numbers.push([ua[0], ua[1], ub[0], ub[1], uc[0], uc[1], 0.0, 0.0]);
                let quad = Quad {
                    image: Some(image),
                    shape: Some(Shape::plain(ShapeKind::Triangle, 0.0, 0.0, 0.0, 0.0)),
                    numbers: numbers.len() as u32 - 2,
                    ..Quad::flat(middle.0, middle.1, w, h, Color::rgb(0xffffff))
                };
                self.made.push((layer, entity, quad));
            }
        }
    }
}

impl Renderer {
    /// Gives the renderer a skin a `Skin` may name (`skin2d.rs`), replacing one of that name.
    pub fn set_skin(&mut self, name: &str, skin: Skin) {
        let mut names: Vec<String> = Vec::new();
        let weighted = skin
            .points
            .iter()
            .map(|point| {
                let by = |(bone, at, weight): &(String, [f32; 2], f32)| {
                    let place = names.iter().position(|known| known == bone).unwrap_or_else(|| {
                        names.push(bone.clone());
                        names.len() - 1
                    });
                    (place as u32, at.map(f64::from), f64::from(*weight))
                };
                point.bones.iter().map(by).collect()
            })
            .collect();
        let skins = &mut self.skins.skins;
        skins.retain(|known| known.name != name);
        skins.push(Known { name: name.to_owned(), skin, bones: names, weights: weighted });
        self.skins.stamp = [u64::MAX; STAMP];
    }

    /// Why a world's `Skin`s cannot be drawn: one names a skin the project has not, or a
    /// bone of its skin no thing is (E0608, as the game loads).
    pub fn check_skins(&self, world: &World) -> Result<(), String> {
        let part = self.skins.part;
        let ofs = world.column_str(part, "of").unwrap_or_default();
        let called = |entity: Entity| {
            world.name_of(entity).map_or_else(|| format!("thing {}", entity.index()), str::to_owned)
        };
        for (entity, of) in world.entities(part).zip(ofs).filter(|(_, of)| !of.is_empty()) {
            let Some(Known { bones: names, .. }) = self.skins.skins.iter().find(|known| known.name == *of)
            else {
                let known: Vec<&str> = self.skins.skins.iter().map(|known| known.name.as_str()).collect();
                let declared = match known.is_empty() {
                    true => "the project declares none".to_owned(),
                    false => format!("the project declares {}", known.join(", ")),
                };
                return Err(format!(
                    "{}'s Skin draws the skin \"{of}\", and {declared}: add `[skins.{of}]` to the project file, or name one of those",
                    called(entity)
                ));
            };
            if let Some(bone) = names.iter().find(|bone| world.bone(entity, bone).is_none()) {
                let name = called(entity);
                return Err(format!(
                    "{name}'s skin \"{of}\" is bent by the bone \"{bone}\", and no thing is named {name}/{bone} or {bone}: add the bone under {name}, as `[\"{name}/{bone}\"]` with `Parent = {{ of = \"{name}\" }}`, a `Transform` and a `Rotation`"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "skin2d_tests.rs"]
mod tests;
