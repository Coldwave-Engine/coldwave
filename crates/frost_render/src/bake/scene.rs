//! What the renderer gives a bake: its still meshes as they are drawn, and every light.

use frost_core::{Entity, World};
use frost_gfx::{Camera, MeshData, MeshDraw};

use super::{Scene, Surface};
use crate::{Look, Renderer};

/// What a part of a model is, for the surface a bake sees: its model's name, its place among
/// the model's parts, its corners and its look.
pub struct Part<'a> {
    /// The model `Mesh` components call it by.
    pub model: &'a str,
    /// Its place among the model's parts.
    pub part: usize,
    /// Its corners.
    pub data: &'a MeshData,
    /// Its paint.
    pub look: &'a Look,
}

impl Renderer {
    /// The game's baked light, which every frame from now on is lit by in place of the light
    /// that is everywhere; None: none. Only a 3D game whose graph was made with
    /// `Raster::baked` reads it.
    pub fn set_baked(&mut self, baked: Option<std::sync::Arc<frost_gfx::Baked>>) {
        if let Some(solid) = &mut self.solid {
            solid.baked = baked;
        }
    }

    /// The baked light the game is lit by, when it has some.
    pub fn baked(&self) -> Option<&frost_gfx::Baked> {
        self.solid.as_ref()?.baked.as_deref()
    }

    /// The scene a bake sees in `world` now: of every thing drawn whole (not posed, not
    /// a ground's tile, not see-through unless it glows) that `still` says stands still, its triangles in
    /// the world and the surface `surface` makes of each part, times the thing's tint, with
    /// its own glow added; and the light of the frame `camera` sees, with every point and
    /// spot light. None in a 2D game.
    pub fn bake_scene(
        &mut self,
        world: &World,
        camera: Camera,
        still: &dyn Fn(Entity) -> bool,
        surface: &dyn Fn(&Part<'_>) -> Surface,
    ) -> Option<Scene> {
        self.solid.as_ref()?;
        self.batch(world, camera);
        let view = self.solid(world, camera, camera);
        let parts: Vec<Part<'_>> = self
            .meshes
            .iter()
            .flat_map(|(model, parts)| {
                parts.iter().enumerate().map(move |(part, (data, look))| Part { model, part, data, look })
            })
            .collect();
        let mut scene = Scene {
            ambient: view.ambient,
            sun: (view.sun, view.sun_color),
            sky: view.atmosphere.clone(),
            ..Scene::default()
        };
        for ((_, slot), draw) in self.placed.iter().zip(&self.draws) {
            let Some(part) = parts.get(draw.mesh as usize) else { continue };
            // A see-through part is left out, but for one that glows (a lamp's glass): it is
            // the lamp's light, and what it shuts out of the bulb it holds is the lamp's own.
            let glows = part.look.glow_factor[..3].iter().chain(&draw.emission[..3]).any(|c| *c > 0.0);
            let seen = !(part.look.blend || draw.look[2] >= 0.5) || glows;
            let whole = draw.skin == 0 && draw.tile.is_none() && seen;
            if !whole || !world.entity_at(*slot).is_some_and(still) {
                continue;
            }
            let MeshDraw { rows, color, emission, .. } = *draw;
            let tint = [color.r, color.g, color.b].map(frost_core::linear_of);
            let made = surface(part);
            scene.surfaces.push(Surface {
                albedo: [0, 1, 2].map(|c| made.albedo[c] * tint[c]),
                glow: [0, 1, 2].map(|c| made.glow[c] + emission[c]),
                double_sided: made.double_sided,
            });
            let id = scene.surfaces.len() as u32 - 1;
            let place = |p: [f32; 3]| rows.map(|row| row[0] * p[0] + row[1] * p[1] + row[2] * p[2] + row[3]);
            for corners in part.data.indices.as_chunks::<3>().0 {
                let corner = |i: u32| part.data.positions.get(i as usize).copied().map(place);
                if let (Some(a), Some(b), Some(c)) =
                    (corner(corners[0]), corner(corners[1]), corner(corners[2]))
                {
                    scene.triangles.push([a, b, c]);
                    let uv = |i: u32| part.data.uvs.get(i as usize).copied().unwrap_or([0.0; 2]);
                    scene.uvs.push([uv(corners[0]), uv(corners[1]), uv(corners[2])]);
                    scene.surface_of.push(id);
                }
            }
        }
        let places = self.places.as_ref();
        let place_of = |entity| places.and_then(|p| p.place(entity)).or_else(|| world.own_place(entity));
        scene.lights = self.solid.as_ref()?.every_light(world, &place_of);
        Some(scene)
    }
}
