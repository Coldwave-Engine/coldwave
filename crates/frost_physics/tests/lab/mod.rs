//! A world with physics and a short way to fill it, for the tests of this crate.
#![allow(dead_code)]

use frost_core::{Entity, Schema, Value, World};
use frost_physics::{Physics, Settings};

/// A world with physics, and a short way to make entities in it.
pub struct Lab {
    pub world: World,
    pub physics: Physics,
}

impl Lab {
    pub fn new() -> Self {
        Self::with(Settings::default())
    }

    /// A lab whose `[physics]` table is `settings`.
    pub fn with(settings: Settings) -> Self {
        let mut world = World::new();
        let physics = Physics::new(&mut world, settings).unwrap();
        // The renderer's component, as it declares it: no renderer is linked here.
        let text = |value: &str| Value::Str(value.to_owned());
        world
            .declare(
                Schema::new("Tilemap")
                    .field("image", text(""))
                    .field("tile", Value::I32(16))
                    .field("tile_h", Value::I32(0))
                    .field("legend", text(""))
                    .field("rows", text(""))
                    .field("layer", Value::I32(0)),
            )
            .unwrap();
        Self { world, physics }
    }

    /// An entity at a place with the named components, then the fields to set, each as
    /// `("Component.field", value)`.
    pub fn spawn(&mut self, at: (f32, f32), components: &[&str], fields: &[(&str, Value)]) -> Entity {
        let entity = self.world.spawn();
        for name in ["Transform"].iter().chain(components) {
            let component = self.world.component(name).unwrap();
            self.world.insert(entity, component).unwrap();
        }
        self.set(entity, "Transform.x", Value::F32(at.0));
        self.set(entity, "Transform.y", Value::F32(at.1));
        for (field, value) in fields {
            self.set(entity, field, value.clone());
        }
        entity
    }

    pub fn set(&mut self, entity: Entity, field: &str, value: Value) {
        let (component, field) = field.split_once('.').unwrap();
        let component = self.world.component(component).unwrap();
        self.world.set(entity, component, field, value).unwrap();
    }

    pub fn get(&self, entity: Entity, field: &str) -> f32 {
        let (component, field) = field.split_once('.').unwrap();
        match self.world.get(entity, self.world.component(component).unwrap(), field) {
            Ok(Value::F32(value)) => value,
            other => panic!("{component}.{field}: {other:?}"),
        }
    }

    pub fn flag(&self, entity: Entity, field: &str) -> bool {
        let (component, field) = field.split_once('.').unwrap();
        self.world.get(entity, self.world.component(component).unwrap(), field) == Ok(Value::Bool(true))
    }

    /// A static box, by its centre and size.
    pub fn wall(&mut self, at: (f32, f32), size: (f32, f32)) -> Entity {
        self.spawn(
            at,
            &["Collider"],
            &[("Collider.w", Value::F32(size.0)), ("Collider.h", Value::F32(size.1))],
        )
    }

    /// A dynamic box of 16 by 16.
    pub fn crate_at(&mut self, at: (f32, f32)) -> Entity {
        self.spawn(at, &["Collider", "Body"], &[])
    }

    /// A mover: a capsule 16 wide and 32 tall.
    pub fn mover(&mut self, at: (f32, f32)) -> Entity {
        let capsule = [
            ("Collider.shape", Value::Str("capsule".into())),
            ("Collider.w", Value::F32(16.0)),
            ("Collider.h", Value::F32(32.0)),
        ];
        self.spawn(at, &["Collider", "Mover"], &capsule)
    }

    pub fn step(&mut self, steps: u32) {
        for _ in 0..steps {
            self.world.clear_events();
            self.physics.step(&mut self.world, 1.0 / 60.0).unwrap();
        }
    }

    /// The events of the last step, as `(name, entity, other)`.
    pub fn events(&self) -> Vec<(&str, Entity, Entity)> {
        let events = self.world.events().iter();
        events.map(|e| (self.world.event_name(e.id), e.entity.unwrap(), e.other.unwrap())).collect()
    }

    /// Steps and gathers every event on the way.
    pub fn events_over(&mut self, steps: u32) -> Vec<(String, Entity, Entity)> {
        let mut all = Vec::new();
        for _ in 0..steps {
            self.step(1);
            all.extend(self.events().into_iter().map(|(name, a, b)| (name.to_owned(), a, b)));
        }
        all
    }
}

impl Lab {
    /// A tilemap of 16-unit tiles with its bottom-left corner at `at`: `#` is solid and
    /// `-` a one-way platform.
    pub fn tiles(&mut self, at: (f32, f32), rows: &str) -> Entity {
        let fields = [
            ("Tilemap.rows", Value::Str(rows.to_owned())),
            ("TileCollider.solid", Value::Str("#".into())),
            ("TileCollider.one_way", Value::Str("-".into())),
        ];
        self.spawn(at, &["Tilemap", "TileCollider"], &fields)
    }

    /// Walks a mover as a script would: holds `Mover.vx` at `run`, lets gravity pull
    /// while it is in the air, and jumps at `jump` on the steps in `jumps`.
    pub fn walk(&mut self, mover: Entity, run: f32, steps: u32, jumps: &[u32], jump: f32) {
        for step in 0..steps {
            let grounded = self.flag(mover, "Mover.grounded");
            let mut vy = self.get(mover, "Mover.vy");
            vy = if grounded { 0.0 } else { vy - 1200.0 / 60.0 };
            if grounded && jumps.contains(&step) {
                vy = jump;
            }
            self.set(mover, "Mover.vx", Value::F32(run));
            self.set(mover, "Mover.vy", Value::F32(vy.max(-900.0)));
            self.step(1);
        }
    }

    pub fn place(&self, entity: Entity) -> (f32, f32) {
        (self.get(entity, "Transform.x"), self.get(entity, "Transform.y"))
    }
}
