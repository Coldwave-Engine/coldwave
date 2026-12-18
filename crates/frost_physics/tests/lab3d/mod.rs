//! A world with 3D physics and a short way to fill it, for the tests of this crate.
#![allow(dead_code)]

use frost_core::{Entity, Schema, Value, World};
use frost_physics::{Physics3d, Settings3d};

/// A world with 3D physics, and a short way to make entities in it.
pub struct Lab {
    pub world: World,
    pub physics: Physics3d,
}

impl Lab {
    pub fn new() -> Self {
        Self::with(Settings3d::default())
    }

    /// A lab whose `[physics]` table is `settings`.
    pub fn with(settings: Settings3d) -> Self {
        let mut world = World::new();
        let physics = Physics3d::new(&mut world, settings).unwrap();
        Self { world, physics }
    }

    /// An entity at a place with the named components, then the fields to set, each as
    /// `("Component.field", value)`.
    pub fn spawn(&mut self, at: [f32; 3], components: &[&str], fields: &[(&str, Value)]) -> Entity {
        let entity = self.world.spawn();
        for name in ["Transform"].iter().chain(components) {
            let component = self.world.component(name).unwrap();
            self.world.insert(entity, component).unwrap();
        }
        for (field, value) in ["Transform.x", "Transform.y", "Transform.z"].into_iter().zip(at) {
            self.set(entity, field, Value::F32(value));
        }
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
    pub fn wall(&mut self, at: [f32; 3], size: [f32; 3]) -> Entity {
        let fields = [
            ("Collider.w", Value::F32(size[0])),
            ("Collider.h", Value::F32(size[1])),
            ("Collider.d", Value::F32(size[2])),
        ];
        self.spawn(at, &["Collider"], &fields)
    }

    pub fn step(&mut self, steps: u32) {
        for _ in 0..steps {
            self.world.clear_events();
            self.physics.step(&mut self.world, 1.0 / 60.0).unwrap();
        }
    }

    pub fn place(&self, entity: Entity) -> [f32; 3] {
        [self.get(entity, "Transform.x"), self.get(entity, "Transform.y"), self.get(entity, "Transform.z")]
    }
}

/// A small generator of numbers from 0 to 1, the same everywhere.
pub struct Dice(pub u32);

impl Dice {
    pub fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

/// A floor and four walls round a pit 12 metres across, and `count` boxes of three sizes
/// dropped into it in layers of 64, each turned at random: the boxes, lowest first.
pub fn pit(lab: &mut Lab, count: usize) -> Vec<Entity> {
    lab.wall([0.0, -0.5, 0.0], [40.0, 1.0, 40.0]);
    for (at, size) in [
        ([6.0, 10.0, 0.0], [1.0, 20.0, 12.0]),
        ([-6.0, 10.0, 0.0], [1.0, 20.0, 12.0]),
        ([0.0, 10.0, 6.0], [12.0, 20.0, 1.0]),
        ([0.0, 10.0, -6.0], [12.0, 20.0, 1.0]),
    ] {
        lab.wall(at, size);
    }
    let sizes = [[0.6, 0.6, 0.6], [1.0, 0.4, 0.6], [0.4, 1.2, 0.4]];
    let mut dice = Dice(12345);
    let mut boxes = Vec::new();
    for i in 0..count {
        let (layer, cell) = ((i / 64) as f32, i % 64);
        let at = [
            -4.4 + 1.25 * (cell % 8) as f32 + 0.2 * dice.roll(),
            1.0 + 1.4 * layer + 0.2 * dice.roll(),
            -4.4 + 1.25 * (cell / 8) as f32 + 0.2 * dice.roll(),
        ];
        // A turn from four numbers made one long: a square root is the same bits
        // everywhere, where a sine is not.
        let turn = [dice.roll() - 0.5, dice.roll() - 0.5, dice.roll() - 0.5, dice.roll() - 0.5];
        let length = turn.iter().map(|n| n * n).sum::<f32>().sqrt();
        let [w, h, d] = sizes[i % 3];
        let fields = [
            ("Collider.w", Value::F32(w)),
            ("Collider.h", Value::F32(h)),
            ("Collider.d", Value::F32(d)),
            ("Transform.qx", Value::F32(turn[0] / length)),
            ("Transform.qy", Value::F32(turn[1] / length)),
            ("Transform.qz", Value::F32(turn[2] / length)),
            ("Transform.qw", Value::F32(turn[3] / length)),
        ];
        boxes.push(lab.spawn(at, &["Collider", "Body"], &fields));
    }
    boxes
}

/// A bowl 16 metres across as a mesh of 16 by 16 squares, two triangles each, falling from
/// its rim at y 4 to 0 in the middle, given to the physics as the model "bowl"; and a rock,
/// fourteen corners round its middle drawn at random, as the model "rock" (with no
/// triangles: a hull reads only its corners). Declares `Mesh` with its `file`, as a 3D game
/// with a renderer has it.
pub fn models(lab: &mut Lab) {
    lab.world.declare(Schema::new("Mesh").field("file", Value::Str(String::new()))).unwrap();
    let (mut points, mut triangles) = (Vec::new(), Vec::new());
    for j in 0..=16_u32 {
        for i in 0..=16_u32 {
            let (x, z) = (i as f32 - 8.0, j as f32 - 8.0);
            points.push([x, (x * x + z * z) / 32.0, z]);
        }
    }
    for j in 0..16_u32 {
        for i in 0..16_u32 {
            let at = j * 17 + i;
            // Anticlockwise seen from above: the bowl's inside faces up.
            triangles.push([at, at + 17, at + 18]);
            triangles.push([at, at + 18, at + 1]);
        }
    }
    lab.physics.set_model("bowl", &points, &triangles);
    let mut dice = Dice(494);
    let rock: Vec<[f32; 3]> =
        (0..14).map(|_| [dice.roll() - 0.5, 0.6 * (dice.roll() - 0.5), dice.roll() - 0.5]).collect();
    lab.physics.set_model("rock", &rock, &[]);
}

/// The bowl of [`models`] as a static mesh collider at the origin, and `count` rocks as
/// dynamic hulls dropped into it, each turned and scaled at random (some mirrored): the
/// bowl, then the rocks.
pub fn quarry(lab: &mut Lab, count: usize) -> (Entity, Vec<Entity>) {
    models(lab);
    let named = |shape: &str, file: &str| {
        [("Collider.shape", Value::Str(shape.to_owned())), ("Mesh.file", Value::Str(file.to_owned()))]
    };
    let bowl = lab.spawn([0.0; 3], &["Collider", "Mesh"], &named("mesh", "bowl"));
    let mut dice = Dice(5);
    let mut rocks = Vec::new();
    for i in 0..count {
        let (layer, cell) = ((i / 36) as f32, i % 36);
        let at = [
            -5.0 + 2.0 * (cell % 6) as f32 + 0.3 * dice.roll(),
            5.0 + 1.5 * layer,
            -5.0 + 2.0 * (cell / 6) as f32 + 0.3 * dice.roll(),
        ];
        let turn = [dice.roll() - 0.5, dice.roll() - 0.5, dice.roll() - 0.5, dice.roll() - 0.5];
        let length = turn.iter().map(|n| n * n).sum::<f32>().sqrt();
        let mirror = if i % 5 == 0 { -1.0 } else { 1.0 };
        let mut fields = named("hull", "rock").to_vec();
        fields.extend([
            ("Transform.qx", Value::F32(turn[0] / length)),
            ("Transform.qy", Value::F32(turn[1] / length)),
            ("Transform.qz", Value::F32(turn[2] / length)),
            ("Transform.qw", Value::F32(turn[3] / length)),
            ("Transform.sx", Value::F32(mirror * (0.8 + 0.8 * dice.roll()))),
            ("Transform.sy", Value::F32(0.8 + 0.8 * dice.roll())),
            ("Transform.sz", Value::F32(0.8 + 0.8 * dice.roll())),
        ]);
        rocks.push(lab.spawn(at, &["Collider", "Mesh", "Body"], &fields));
    }
    (bowl, rocks)
}

/// Many checksums as one number (FNV-1a over their bytes).
pub fn fold(sums: &[u64]) -> u64 {
    sums.iter().flat_map(|sum| sum.to_le_bytes()).fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

impl Lab {
    /// The events of the last step, as `(name, entity, other)`.
    pub fn events(&self) -> Vec<(String, Entity, Entity)> {
        let events = self.world.events().iter();
        events
            .map(|e| (self.world.event_name(e.id).to_owned(), e.entity.unwrap(), e.other.unwrap()))
            .collect()
    }

    /// Steps and gathers every event on the way, each with the step it came in (from 1).
    pub fn events_over(&mut self, steps: u32) -> Vec<(u32, String, Entity, Entity)> {
        let mut all = Vec::new();
        for step in 1..=steps {
            self.step(1);
            all.extend(self.events().into_iter().map(|(name, a, b)| (step, name, a, b)));
        }
        all
    }

    /// The world's checksum after each of `steps` steps.
    pub fn sums(&mut self, steps: u32) -> Vec<u64> {
        (0..steps)
            .map(|_| {
                self.step(1);
                self.world.checksum()
            })
            .collect()
    }
}
