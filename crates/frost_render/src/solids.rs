//! Where a 3D game's meshes stand, asked instead of drawn: each thing with a `Mesh`, the
//! box around its model and the matrix it is drawn with, beside the camera's. No graphics
//! device is needed, so a tool can say which thing a pixel of a 3D picture shows.

use frost_core::{Entity, World};
use frost_gfx::Camera;

use crate::Renderer;

/// One thing a 3D game draws a model for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    /// The entity.
    pub entity: Entity,
    /// The rows of the 3 by 4 matrix from the model's own frame to the world: the one
    /// its meshes are drawn with, its parents in it.
    pub rows: [[f32; 4]; 3],
    /// The lowest x, y and z of the model's corners, in its own frame.
    pub low: [f32; 3],
    /// The highest.
    pub high: [f32; 3],
    /// The model it is drawn with, by its place among the renderer's
    /// ([`Renderer::model_called`]): the one its `Mesh` names, or a pose of it.
    pub model: usize,
}

/// How a 3D game is seen now, and the models in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Solids {
    /// The world to clip space, as [`Renderer::frame_view_projection`] answers it.
    pub clip: [f32; 16],
    /// Where it is seen from, in the world.
    pub eye: [f32; 3],
    /// Every thing with a `Mesh` whose model is known and has a corner, in slot order.
    pub meshes: Vec<Solid>,
}

impl Renderer {
    /// The parts of the model `Mesh` components call `name`, as they were kept and in
    /// the order they are drawn, or a pose's shapes kept as `name` ([`Self::set_shapes`]):
    /// what a tool reads a model's own corners from.
    pub fn model(&self, name: &str) -> Option<&crate::Parts> {
        let found = self.meshes.iter().find(|(known, _)| known == name).map(|(_, parts)| &**parts);
        found.or_else(|| self.posing.shapes(name).map(|(_, parts)| parts))
    }

    /// In a 3D game, the view block a picture of the frame `camera` lights its meshes with
    /// now, drawing nothing: the sun, the light everywhere, the eight point and spot lights
    /// and the shadow map's matrix, from which [`frost_gfx::lit`] works a pixel's light out.
    /// None in a 2D game.
    pub fn frame_view(&mut self, world: &World, camera: Camera) -> Option<frost_gfx::View3> {
        self.solid.as_ref()?;
        self.batch(world, camera);
        Some(self.solid(world, camera, camera))
    }

    /// An entity's instance inputs from the last batch made by [`Self::frame_view`],
    /// [`Self::solids`] or a draw, for its model's part `part` (its place among them).
    /// Its parts share these inputs (including its parents' tint, opacity and emission)
    /// but for the colour of a part whose material `Tints.list` names. None when the
    /// entity is not drawn.
    pub fn mesh_instance(&self, entity: Entity, part: usize) -> Option<frost_gfx::MeshDraw> {
        let own = || {
            let all = self.placed.iter().zip(&self.draws);
            all.filter(|((_, slot), _)| *slot == entity.index()).map(|(_, draw)| draw)
        };
        let first = own().map(|draw| draw.mesh).min()?;
        own().find(|draw| draw.mesh == first + part as u32).or_else(|| own().next()).copied()
    }

    /// The name of the model at `place` among the renderer's, as a [`Solid`] says it: the
    /// models, then poses' shapes.
    pub fn model_called(&self, place: usize) -> Option<&str> {
        match place.checked_sub(self.meshes.len()) {
            None => self.meshes.get(place).map(|(name, _)| name.as_str()),
            Some(shape) => self.posing.shapes.get(shape).map(|(name, _)| name.as_str()),
        }
    }

    /// In a 3D game, the view a picture of the frame `camera` at its own shape draws its
    /// meshes of `world` with now and where each stands, drawing nothing. None in a 2D game.
    pub fn solids(&mut self, world: &World, camera: Camera) -> Option<Solids> {
        self.solid.as_ref()?;
        self.batch(world, camera);
        let view = self.solid(world, camera, camera);
        // The box around each model's parts, in the order the device has them.
        let around = |parts: &crate::Parts| {
            parts.iter().flat_map(|(data, _)| &data.positions).fold(None, |around, corner| {
                let (low, high): ([f32; 3], [f32; 3]) = around.unwrap_or((*corner, *corner));
                Some(([0, 1, 2].map(|k| low[k].min(corner[k])), [0, 1, 2].map(|k| high[k].max(corner[k]))))
            })
        };
        let mut boxes = Vec::new();
        for (model, (_, parts)) in self.meshes.iter().enumerate() {
            let around = around(parts).map(|(low, high)| (low, high, model));
            boxes.extend(std::iter::repeat_n(around, parts.len()));
        }
        // Each thing's first part says where all of them stand: one matrix a thing.
        let mut meshes: Vec<Solid> = Vec::new();
        let mut slots: Vec<(u32, &frost_gfx::MeshDraw)> =
            self.placed.iter().zip(&self.draws).map(|((_, slot), draw)| (*slot, draw)).collect();
        slots.sort_unstable_by_key(|(slot, draw)| (*slot, draw.mesh));
        slots.dedup_by_key(|(slot, _)| *slot);
        for (slot, draw) in slots {
            // A posed thing whose pose's shapes are kept stands as they do.
            let shapes = self.posing.of(slot).and_then(|(_, shape)| self.posing.shapes(shape));
            let posed = shapes.and_then(|(at, parts)| Some((around(parts)?, self.meshes.len() + at)));
            let posed = posed.map(|((low, high), model)| (low, high, model));
            let around = posed.or_else(|| boxes.get(draw.mesh as usize).copied().flatten());
            if let (Some(entity), Some((low, high, model))) = (world.entity_at(slot), around) {
                meshes.push(Solid { entity, rows: draw.rows, low, high, model });
            }
        }
        Some(Solids { clip: view.clip, eye: view.eye, meshes })
    }
}

#[cfg(test)]
mod tests {
    use frost_core::{Value, World};
    use frost_gfx::{Camera, MeshData};

    use crate::Renderer;

    const VIEW: Camera = Camera { left: 0.0, right: 320.0, bottom: 0.0, top: 180.0 };

    /// A model of two parts has one box, around both, and stands where its thing's
    /// parent puts it; a model with no corner, and a 2D game, have none.
    #[test]
    fn a_model_s_box_is_around_all_its_parts_where_its_parents_put_it() {
        let mut flat = World::new();
        assert_eq!(Renderer::new(&mut flat).unwrap().solids(&flat, VIEW), None);

        let mut world = World::new();
        world.declare(frost_core::Space::Three.transform()).unwrap();
        let mut r = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
        let parent = world.declare(frost_core::parent_schema()).unwrap();
        let part = |corners: &[[f32; 3]]| {
            (MeshData { positions: corners.to_vec(), ..MeshData::default() }, crate::Look::default())
        };
        r.set_mesh("none.glb", MeshData::default());
        let parts = vec![part(&[[-1.0, 0.0, -2.0], [1.0, 1.0, 0.0]]), part(&[[0.0, 3.0, 0.5]])];
        r.set_model("crate.glb", parts);
        let (transform, mesh) = (world.component("Transform").unwrap(), world.component("Mesh").unwrap());
        let cart = world.spawn();
        world.name(cart, "cart").unwrap();
        world.insert(cart, transform).unwrap();
        world.set(cart, transform, "x", Value::F32(5.0)).unwrap();
        let mut load = |file: &str| {
            let load = world.spawn();
            for part in [transform, mesh, parent] {
                world.insert(load, part).unwrap();
            }
            world.set(load, mesh, "file", Value::Str(file.into())).unwrap();
            world.set(load, transform, "z", Value::F32(-2.0)).unwrap();
            world.set(load, parent, "of", Value::Str("cart".into())).unwrap();
            load
        };
        let (_, laden) = (load("none.glb"), load("crate.glb"));
        let before = world.checksum();
        let solids = r.solids(&world, VIEW).unwrap();
        assert_eq!(Some(solids.clip), r.frame_view_projection(&world, VIEW));
        assert_eq!(solids.meshes.len(), 1, "{:?}", solids.meshes);
        let solid = solids.meshes[0];
        assert_eq!((solid.entity, solid.low, solid.high), (laden, [-1.0, 0.0, -2.0], [1.0, 3.0, 0.5]));
        assert_eq!([solid.rows[0][3], solid.rows[1][3], solid.rows[2][3]], [5.0, 0.0, -2.0]);
        assert_eq!(world.checksum(), before, "asking moved no checksum");
    }
}
