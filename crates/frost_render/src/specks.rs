//! The specks of a 2D game (`frost_core::specks`), as quads in the batch: a square of
//! colour, or a picture, a frame of an atlas or a clip's frames played over its life,
//! tinted by its colour, turned by its turn and spin; and behind it its trail, a ribbon of
//! quads through where it was, thinning and fading to its tail.

mod decals;
mod facing;
mod ribbons;
mod sheet;

pub(crate) use sheet::{frames, EFFECTS};

use frost_core::{quat, Entity, Eyes, Place, Rows, Specks, World, BURST, TRAIL_POINTS};
use frost_gfx::{Color, MeshDraw, Quad};

use crate::flipbook::{Face, Known};
use crate::Renderer;

/// The texts of a burst that say what its specks show: `image`, `frame` and `clip`.
pub(crate) fn shown(world: &World, burst: Entity) -> [String; 3] {
    let part = world.component(BURST);
    ["image", "frame", "clip"].map(|field| match part.map(|part| world.get(burst, part, field)) {
        Some(Ok(frost_core::Value::Str(text))) => text,
        _ => String::new(),
    })
}

/// The specks of a 2D world's bursts (`frost_core::specks`: worked out from each burst's
/// seed and age, in no world) as quads, each handed to `push` with its layer and burst.
pub(crate) fn flat(world: &World, known: Known, push: impl FnMut(i32, Entity, Quad)) {
    quads(world, frost_core::specks(world, false), &known, push);
}

/// Every speck of `specks` as its quads, each handed to `push` with its layer and burst.
pub(crate) fn quads(world: &World, specks: Specks, known: &Known, mut push: impl FnMut(i32, Entity, Quad)) {
    // A burst's picture is read once for its specks; a clip's frame by each speck's age.
    let mut looks: Option<(Entity, [String; 3])> = None;
    for speck in &specks.list {
        if looks.as_ref().is_none_or(|(of, _)| *of != speck.burst) {
            looks = Some((speck.burst, shown(world, speck.burst)));
        }
        let Some((_, [image, frame, clip])) = looks.as_ref() else { continue };
        let [r, g, b] = speck.color;
        let a = (speck.opacity * 255.0).round() as u8;
        let add = speck.add.clamp(0.0, 1.0);
        if let Some(first) = speck.trail {
            let points = &specks.trails[first as usize..first as usize + TRAIL_POINTS];
            let last = (TRAIL_POINTS - 1) as f32;
            for (k, pair) in points.windows(2).enumerate() {
                let ([x0, y0, _], [x1, y1, _]) = (pair[0], pair[1]);
                let (dx, dy) = (x1 - x0, y1 - y0);
                let long = (dx * dx + dy * dy).sqrt();
                if long <= 1e-6 {
                    continue;
                }
                // Thinner and fainter toward its tail.
                let share = (k + 1) as f32 / last;
                let color = Color { r, g, b, a: (f32::from(a) * share).round() as u8 };
                let quad = Quad::flat((x0 + x1) / 2.0, (y0 + y1) / 2.0, long, speck.size * share, color);
                push(speck.layer, speck.burst, Quad { rotation: dy.atan2(dx), add, ..quad });
            }
        }
        let color = Color { r, g, b, a };
        // Facing the way it flies, it runs from where it was `stretch` before to where it
        // is, as wide as it is big; any other way, it is turned by its own turn.
        let (dx, dy) = (speck.at[0] - speck.from[0], speck.at[1] - speck.from[1]);
        let long = (dx * dx + dy * dy).sqrt();
        let (rotation, wide, middle) = match speck.face == frost_core::Face::Velocity && long > 1e-6 {
            true => (dy.atan2(dx), long + speck.size, [speck.at[0] - dx / 2.0, speck.at[1] - dy / 2.0]),
            false => (speck.turn, speck.size, [speck.at[0], speck.at[1]]),
        };
        let quad = match known.face([image, frame, clip], speck.age, speck.sheet) {
            None => Quad::flat(middle[0], middle[1], wide, speck.size, color),
            Some(face) => Quad {
                image: Some(face.at),
                uv: face.uv,
                ..Quad::flat(middle[0], middle[1], wide, speck.size * face.tall, color)
            },
        };
        push(speck.layer, speck.burst, Quad { add, rotation, ..quad });
    }
}

/// A speck model the renderer painted with a picture: the picture (its place among the
/// pictures), the size of the part of it the model reads (as bits), and its name among the
/// models. Found by the first two, so a frame names no model.
pub(crate) type Painted = (u32, [u32; 2], String);

/// What a renderer keeps of what specks show beside the clips they may play
/// ([`Renderer::set_flipbook`]): the speck models it painted with pictures.
#[derive(Debug, Default)]
pub(crate) struct Looks {
    pub(crate) painted: Vec<Painted>,
    /// The ribbons' looks and their models (`ribbons.rs`).
    pub(crate) ribbons: ribbons::Kept,
}

/// What a 3D frame's specks are drawn from: the renderer's pictures and the speck models it
/// painted with them ([`Renderer::make_speck_faces`]).
pub(crate) struct Shown<'a> {
    pub(crate) known: Known<'a>,
    pub(crate) painted: &'a [Painted],
    /// This frame's ribbons, a look each ([`Renderer::make_ribbons`]).
    pub(crate) ribbons: &'a [ribbons::Group],
    /// The seconds of the step drawn, which the wind carries specks by.
    pub(crate) clock: f32,
}

/// The name of the engine's speck square painted with the picture `name`, read through a
/// part `size` of it wide and high.
fn face_model(name: &str, size: [u32; 2]) -> String {
    format!("speck {name} {:08x} {:08x}", size[0], size[1])
}

/// The part of its picture a face reads, as bits: what its painted model is found by.
fn face_size(face: &Face) -> [u32; 2] {
    let [left, top, right, bottom] = face.uv;
    [(right - left).to_bits(), (bottom - top).to_bits()]
}

/// The uv move to a face's part: its model reads a part as wide and high as the face's,
/// from the picture's corner, so a move of whole cells lands on a cell of a sheet and the
/// speck's rim stays where its square's is.
fn face_shift(face: &Face) -> [f32; 2] {
    let [left, top, right, bottom] = face.uv;
    let size = [right - left, bottom - top];
    [left / size[0].max(f32::MIN_POSITIVE), top / size[1].max(f32::MIN_POSITIVE)]
}

/// A row of a text column: empty for none.
fn text_at(column: &[String], row: usize) -> &str {
    column.get(row).map_or("", String::as_str)
}

impl Renderer {
    /// Makes, the first time one is wanted (a burst's, or an emitter's first cell, so a
    /// scene's emitters are made before their first burst), each speck model painted with a
    /// picture: the engine's `speck` square, its picture and its uv scale its own, unlit as
    /// the square is. Before the meshes go to the device, so a new one is drawn at once.
    /// Each burst's columns are read once, and nothing is made or named when every face
    /// wanted has its model.
    /// A decal's picture is one more such face, its whole picture or a frame of it.
    /// The engine's effect sheet, when a world first names it, is made and put on `gfx`
    /// first, so the squares painted with it read it.
    pub(crate) fn make_speck_faces(
        &mut self,
        world: &World,
        gfx: &frost_gfx::Gfx,
    ) -> Result<(), frost_gfx::GfxError> {
        if self.make_effects(world) {
            self.upload(gfx)?;
        }
        // A painted model let go (a script's meshes forgotten by name) is made again.
        let meshes = &self.meshes;
        self.looks.painted.retain(|(.., name)| meshes.iter().any(|(known, _)| known == name));
        let mut wanted: Vec<(u32, [u32; 2])> = Vec::new();
        {
            let known = Known {
                named: &self.named,
                pictures: &self.pictures,
                frames: &self.frames,
                flipbooks: &self.flipbooks,
            };
            let painted = &self.looks.painted;
            let mut want = |face: &Face| {
                let key = (face.at, face_size(face));
                if !painted.iter().any(|(at, size, _)| (*at, *size) == key) && !wanted.contains(&key) {
                    wanted.push(key);
                }
            };
            let parts = [BURST, frost_core::EMITTER, frost_core::DECAL].map(|name| world.component(name));
            for part in parts.into_iter().flatten() {
                let burst = Some(part) == world.component(BURST);
                let words = |field: &str| world.column_str(part, field).unwrap_or(&[]);
                let [models, images, frames, clips] = ["model", "image", "frame", "clip"].map(words);
                let cells = |field: &str| world.column_i32(part, field).unwrap_or_default();
                let [across, down] = ["cells_across", "cells_down"].map(cells);
                let times = world.column_f32(part, "time").filter(|_| burst).unwrap_or_default();
                for row in 0..world.len(part) {
                    let [image, frame, clip] = [images, frames, clips].map(|column| text_at(column, row));
                    if !text_at(models, row).is_empty() || (image.is_empty() && clip.is_empty()) {
                        continue;
                    }
                    // A face's part is as large in every cell of its sheet: the first's.
                    let whole = |column: Rows<'_, i32>| column.get(row).map_or(1.0, |n| n.max(1) as f32);
                    let sheet = [0.0, 0.0, 1.0 / whole(across), 1.0 / whole(down)];
                    let age = times.get(row).unwrap_or(0.0);
                    if let Some(face) = known.face([image, frame, clip], age, sheet) {
                        want(&face);
                    }
                }
            }
        }
        if wanted.is_empty() {
            return Ok(());
        }
        let Some(square) =
            self.meshes.iter().find(|(known, _)| known == "speck").map(|(_, parts)| parts.clone())
        else {
            return Ok(());
        };
        for (at, size) in wanted {
            let Some(picture) =
                self.named.iter().find(|(_, known)| **known == at).map(|(name, _)| name.clone())
            else {
                continue;
            };
            let name = face_model(&picture, size);
            let parts: crate::Parts = square
                .iter()
                .map(|(data, look)| {
                    let uv = [0.0, 0.0, 0.0, f32::from_bits(size[0]), f32::from_bits(size[1])];
                    (data.clone(), crate::Look { base: Some(picture.clone()), uv, ..look.clone() })
                })
                .collect();
            self.set_model(&name, parts);
            self.looks.painted.push((at, size, name));
        }
        Ok(())
    }
}

/// Whether `image` is the engine's effect sheet, which no file of a game is.
pub(crate) fn is_effects(image: &str) -> bool {
    image == sheet::EFFECTS
}

impl Renderer {
    /// Makes the engine's effect sheet (`sheet.rs`) the first time an emitter, a burst or a
    /// decal of `world` names it as its `image`, with a frame for each of its shapes: says
    /// whether it did, and the pictures must go to the device again before the meshes
    /// painted with it.
    fn make_effects(&mut self, world: &World) -> bool {
        if self.named.contains_key(sheet::EFFECTS) {
            return false;
        }
        let named = [frost_core::EMITTER, BURST, frost_core::DECAL].iter().any(|part| {
            let column = world.component(part).and_then(|part| world.column_str(part, "image"));
            column.is_some_and(|images| images.iter().any(|image| is_effects(image)))
        });
        if !named {
            return false;
        }
        let (wide, high, levels) = sheet::levels();
        let made = self.set_model_picture(sheet::EFFECTS, wide, high, levels).is_ok();
        if made {
            self.set_frames(sheet::EFFECTS, sheet::frames());
        }
        made
    }

    /// The engine's effect sheet made again when a world named it: on a new device its
    /// pixels, let go once they were on the old one, are wanted again, and no file holds
    /// them ([`Renderer::device_changed`]).
    pub(crate) fn remake_effects(&mut self) {
        if self.named.contains_key(sheet::EFFECTS) {
            let (wide, high, levels) = sheet::levels();
            let _ = self.set_model_picture(sheet::EFFECTS, wide, high, levels);
        }
    }
}

/// One draw of a 3D speck: under the key no mesh has, after every mesh, as its burst.
type Drawn = (u32, u32, MeshDraw);

/// What a burst's specks are drawn as: the burst, its model's meshes (first and count), and
/// how far their uv is moved (None: by the sheet's cell, for a game's model), and whether
/// it is the engine's plain square.
type Drawing = (Entity, Option<(u32, u32)>, Option<[f32; 2]>, bool);

/// The specks of the bursts emitters let go (`frost_core::specks`, worked out into `specks`,
/// whose room is kept from frame to frame) in a 3D game seen from a camera placed at `seen`,
/// as draws: each the engine's `speck` square, the square painted with its burst's
/// picture (`shown`), or the model its burst names, placed for the way it faces
/// (`facing.rs`: turned as the eye is and then by its own turn about the eye's line, along
/// the way it flies, or lying on the ground), as big as the speck and in its colour, unlit, its
/// uv moved to the cell its sheet has come to. Its alpha is how much it covers what is
/// behind it rather than adds to it, its opacity how much of it is left, and its own four
/// numbers how soft its rim is, whether it is the plain square (which any painted square's
/// run may draw, [`ride`]), whether its uv is moved by whole cells, and how far before a
/// surface it fades out (`shaders/main.wgsl`, `speck_fragment`). Behind it, its trail: the
/// plain square stretched along each piece of where it was, across the eye's line. A world
/// with a `Wind` has carried each, and its trail with it, as far as it blew where the speck
/// is over its age (`frost_core::Wind::carried`): drawing alone, the world's specks stay.
pub(crate) fn speck_draws(
    eyes: &Eyes,
    shown: &Shown,
    mesh_of: &dyn Fn(&str) -> Option<(u32, u32)>,
    (seen, near): (&Place, f64),
    (specks, draws): (&mut frost_core::Specks, &mut Vec<Drawn>),
) {
    let world = eyes.world();
    specks.fill(world, true);
    ribbons::draws(shown.ribbons, mesh_of, |ribbon, draw| draws.push((u32::MAX, ribbon.index(), draw)));
    decals::draws(eyes, shown, mesh_of, (seen, near), |decal, draw| draws.push((u32::MAX, decal, draw)));
    let Some(burst) = world.component(frost_core::BURST) else { return };
    let words = |field: &str| world.column_str(burst, field).unwrap_or(&[]);
    let [models, images, frames, clips] = ["model", "image", "frame", "clip"].map(words);
    let speck = mesh_of("speck");
    let forward = quat::rotate(seen.turn, [0.0, 0.0, -1.0]);
    let wind = crate::sky::wind(eyes);
    let blown = wind.strength() > 0.0;
    let mut model: Option<Drawing> = None;
    // Whether the burst's picture is the engine's effect sheet, read as one whatever its
    // emitter sets.
    let mut effects = false;
    for one in &specks.list {
        let carried =
            if blown { wind.carried([one.at[0], one.at[2]], shown.clock, one.age) } else { [0.0; 2] };
        let blow = |at: [f32; 3]| [at[0] + carried[0], at[1], at[2] + carried[1]];
        if model.is_none_or(|(of, ..)| of != one.burst) {
            let row = world.row(one.burst, burst).unwrap_or(usize::MAX);
            let file = text_at(models, row);
            let [image, frame, clip] = [images, frames, clips].map(|column| text_at(column, row));
            effects = file.is_empty() && is_effects(image);
            let face = (file.is_empty() && !(image.is_empty() && clip.is_empty()))
                .then(|| shown.known.face([image, frame, clip], one.age, one.sheet))
                .flatten();
            let painted = face.as_ref().and_then(|face| {
                let key = (face.at, face_size(face));
                let (.., name) = shown.painted.iter().find(|(at, size, _)| (*at, *size) == key)?;
                Some((mesh_of(name), face_shift(face)))
            });
            model = Some(match (file.is_empty(), painted) {
                // For another player: it has no mesh to be drawn as.
                _ if !eyes.see(one.burst) => (one.burst, None, None, false),
                // A model's uvs cover the sheet's first cell: moved by the cell's place.
                (false, _) => (one.burst, mesh_of(file), None, false),
                (true, Some((mesh, shift))) => (one.burst, mesh, Some(shift), false),
                (true, None) => (one.burst, speck, Some([0.0; 2]), true),
            });
        }
        let Some((_, Some((first, count)), shift, plain)) = model else { continue };
        let uv = shift.unwrap_or([one.sheet[0], one.sheet[1]]);
        // A painted square reads its cell by whole cells from the square's own uv (`own.z`,
        // `speck_fragment`); a plain square and a model read theirs as they are.
        let cells = if shift.is_some() && !plain { 1.0 } else { 0.0 };
        let [r, g, b] = one.color;
        let fade = one.depth_fade.max(0.0);
        // Its light times `glow`, its core and halo, in its emission, whose last number in the
        // shader is the draw's `dither`: below 0 how much it is lit; how much of it is eroded where its roughness would be, below 0 for a picture of
        // colour, not an effect sheet (`speck_fragment`).
        let draw =
            |rows: [[f32; 4]; 3], alpha: f32, soft: f32, plain: bool, uv: [f32; 2], erode: f32| MeshDraw {
                mesh: 0,
                rows,
                color: Color { r, g, b, a: ((1.0 - one.add.clamp(0.0, 1.0)) * 255.0).round() as u8 },
                material: 0,
                own: [soft, if plain { 1.0 } else { 0.0 }, if plain { 0.0 } else { cells }, fade],
                look: [erode, -1.0, 0.0, alpha],
                emission: [one.glow, one.core, one.shade, 0.0],
                tile: None,
                skin: 0,
                dither: 0.0 - one.lit,
                outline: frost_gfx::MeshDraw::NO_OUTLINE,
                uv,
                solid: false,
                impostors: false,
            };
        if let (Some(at), Some((square, _))) = (one.trail, speck) {
            let points = &specks.trails[at as usize..at as usize + frost_core::TRAIL_POINTS];
            let last = (frost_core::TRAIL_POINTS - 1) as f64;
            for (k, pair) in points.windows(2).enumerate() {
                let (from, to) = (blow(pair[0]).map(f64::from), blow(pair[1]).map(f64::from));
                let along = [0, 1, 2].map(|i| to[i] - from[i]);
                let long = along.iter().map(|n| n * n).sum::<f64>().sqrt();
                let across = cross(along, forward);
                let wide = across.iter().map(|n| n * n).sum::<f64>().sqrt();
                if long <= 1e-9 || wide <= 1e-9 {
                    continue;
                }
                // Thinner and fainter toward its tail.
                let share = (k + 1) as f64 / last;
                let thick = f64::from(one.size) * share / wide;
                let normal = forward.map(|n| -n);
                let mid = [0, 1, 2].map(|i| (from[i] + to[i]) / 2.0);
                let rows =
                    [0, 1, 2].map(|r| [along[r], across[r] * thick, normal[r], mid[r]].map(|n| n as f32));
                // A trail is a ribbon of its colour, never cut from a sheet.
                let piece = draw(rows, one.opacity * share as f32, 0.0, true, [0.0; 2], -1.0);
                let piece = MeshDraw { mesh: square, ..piece };
                draws.push((u32::MAX, one.burst.index(), piece));
            }
        }
        // A square lying on the ground carries how it lies where its depth fade and its
        // metal would be, how near the eye it is drawn where how it is blended would, and says
        // so by two more on its own third number. It is placed where the wind carried it, its
        // path with it.
        let carried_one = frost_core::Speck { at: blow(one.at), from: blow(one.from), ..*one };
        let facing::Placed { rows, lying } =
            facing::place(&carried_one, (seen.at, seen.turn, near), shift.is_some());
        let erode = one.erode.or(effects.then_some(0.0)).unwrap_or(-1.0);
        for mesh in first..first + count {
            let mut drawn =
                MeshDraw { mesh, ..draw(rows, one.opacity, one.soft.clamp(0.0, 1.0), plain, uv, erode) };
            if let Some([along, across, share]) = lying {
                (drawn.own[2], drawn.own[3]) = (drawn.own[2] + 2.0, across);
                (drawn.look[1], drawn.look[2]) = (along, share);
            }
            draws.push((u32::MAX, one.burst.index(), drawn));
        }
    }
}

/// Whether a speck's draw is a square lying on the ground (`facing.rs`) or a decal
/// (`decals.rs`): drawn before every other speck, under them.
pub(crate) fn lies(draw: &MeshDraw) -> bool {
    draw.own[2] > 1.5
}

/// Lets each plain square of `specks` (the frame's last draws, in the order they are drawn)
/// be drawn by the run of a painted square next to it: the square is the same, and the
/// speck fragment reads no picture for a plain one (`own.y`), so its pixels are the same
/// bits, and specks of one picture and plain ones beside them, drawn farthest first, are
/// one instanced draw rather than one a change of picture. Nothing is moved in the order.
/// `squares` says which meshes are painted squares.
pub(crate) fn ride(specks: &mut [MeshDraw], squares: &dyn Fn(u32) -> bool) {
    let plain = |draw: &MeshDraw| draw.own[1] > 0.5;
    // Each run of plain squares takes the painted square before it, or else the one after.
    let mut before: Option<u32> = None;
    for draw in specks.iter_mut() {
        if plain(draw) {
            if let Some(mesh) = before {
                draw.mesh = mesh;
            }
        } else {
            before = squares(draw.mesh).then_some(draw.mesh);
        }
    }
    let mut after: Option<u32> = None;
    for draw in specks.iter_mut().rev() {
        if !plain(draw) {
            after = squares(draw.mesh).then_some(draw.mesh);
        } else if let Some(mesh) = after.filter(|_| !squares(draw.mesh)) {
            draw.mesh = mesh;
        }
    }
}

/// The cross product of `a` and `b`.
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
