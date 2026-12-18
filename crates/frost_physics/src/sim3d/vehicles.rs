//! Vehicles in 3D: the `Vehicle` components of the world kept as Jolt's wheeled vehicles.
//!
//! A `Vehicle` makes the dynamic body of the entity it is on the chassis of a car on four
//! wheels, facing +z in its own frame (so its left is +x). The wheels are not entities:
//! Jolt keeps them inside the car, and [`Sim::wheels`] says where each is. The car is made
//! when its entity has a dynamic body, made again when that body is or when a field that
//! says what it is made of changes, and removed with its component. What its driver does
//! (`forward`, `right`, `brake`, `handbrake`) is told to Jolt each step, and what the car
//! does (`speed`, `revs`, `gear`, `touching`) is written back after it.
//!
//! An entity whose `Vehicle` cannot be a car is given none, and [`Vehicles::unfit`] says
//! which and why ([`Unfit`]): the session that loaded the game refuses it in words.

use std::fmt;

use frost_core::{ComponentId, Entity, Handle, Value, Wheel3d, World};

use super::read::Role;
use super::Sim;
use crate::jolt::{Car, Space, CAR};
use crate::read::{num, text};

/// Which wheels the engine turns, as `Car::drive` numbers them.
const DRIVES: [&str; 3] = ["front", "back", "all"];

/// Why an entity's `Vehicle` was given no car. Written out, it is the rest of a sentence
/// that begins with the entity's name, and says what to do instead.
#[derive(Clone, Debug, PartialEq)]
pub enum Unfit {
    /// The entity has no `Collider`, so no body.
    NoCollider,
    /// Its body is not a dynamic one: `"mover"`, `"kinematic"`, `"static"`, or `"none"`
    /// for a collider with no `Body`.
    Body(&'static str),
    /// A field holds what a car cannot be made of: the field, what it holds, and what
    /// it has to be.
    Field {
        /// The field of `Vehicle`.
        field: &'static str,
        /// What it holds, as a scene writes it.
        found: String,
        /// What it has to be, as the rest of a sentence.
        wants: &'static str,
    },
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let car = "a car is a dynamic body that its wheels hold up and push";
        match self {
            Unfit::NoCollider => write!(
                f,
                "has a `Vehicle` and no `Collider`, so it has no body to be a car. Give it a `Collider` the size of the car's body (`Collider = {{ w = 1.8, h = 0.6, d = 4 }}`) and a `Body`."
            ),
            Unfit::Body("mover") => write!(
                f,
                "has a `Vehicle` and a `Mover`, and {car}. Take the `Mover` away and give it a `Body`, or take the `Vehicle` away and walk it as a mover."
            ),
            Unfit::Body("none") => write!(
                f,
                "has a `Vehicle` and no `Body`, so it never moves, and {car}. Give it a `Body` (`Body = {{}}` is a dynamic one)."
            ),
            Unfit::Body(kind) => write!(
                f,
                "has a `Vehicle` on a {kind} body, and {car}. Leave `Body.kind` at \"dynamic\", or take the `Vehicle` away and move it by its `Body`."
            ),
            Unfit::Field { field, found, wants } => {
                write!(f, "has `Vehicle.{field}` {found}, and {wants}.")
            }
        }
    }
}

/// One entity's car as it was made.
#[derive(Clone, Debug)]
struct Ridden {
    entity: Entity,
    /// Its number in Jolt's table of vehicles.
    number: u32,
    /// The number of the body it is.
    body: u32,
    car: Car,
    /// What its driver was last told: forward, right, brake, handbrake.
    driver: [f32; 4],
}

impl Ridden {
    /// Tells Jolt what the driver does, and the most the car steers (`woke`: it is new).
    fn drive(&self, space: &mut Space, woke: bool) {
        let [forward, right, brake, handbrake] = self.driver;
        space.steer(self.number, [forward, right, brake, handbrake, self.car.numbers[9]], woke);
    }
}

/// Every car, by its entity's slot.
#[derive(Clone, Debug, Default)]
pub(crate) struct Vehicles {
    held: Vec<Option<Ridden>>,
    /// Vehicle numbers given back, to be used again before a new one: the last first.
    free: Vec<u32>,
    /// The next vehicle number never used.
    next: u32,
    visit: Vec<Entity>,
    /// The first entity the last sync gave no car, and why.
    pub(crate) unfit: Option<(Entity, Unfit)>,
}

/// A field that must hold a number above `least` (or at it, with `at`).
fn held(field: &'static str, found: f32, least: f32, at: bool, wants: &'static str) -> Result<f32, Unfit> {
    match found.is_finite() && (found > least || (at && found == least)) {
        true => Ok(found),
        false => Err(Unfit::Field { field, found: found.to_string(), wants }),
    }
}

/// Reads an entity's `Vehicle` into Jolt's units (metres, radians, newton metres), and
/// what its driver does, each held to its range.
fn car(world: &World, vehicle: ComponentId, entity: Entity, unit: f32) -> Result<(Car, [f32; 4]), Unfit> {
    let n = |field: &str| num(world, entity, vehicle, field);
    let above = |field, wants| held(field, n(field), 0.0, false, wants);
    let from = |field, wants| held(field, n(field), 0.0, true, wants);
    let wheel = above("wheel", "a wheel's radius is above 0")?;
    let width = above("width", "a wheel's width is above 0")?;
    let track = above("track", "the track, from the left wheels to the right, is above 0")?;
    let (front, back, hang) = (n("front"), n("back"), n("hang"));
    for (field, found) in [("front", front), ("back", back), ("hang", hang)] {
        if !found.is_finite() {
            let wants = "it is a place in the car's own frame, a number";
            return Err(Unfit::Field { field, found: found.to_string(), wants });
        }
    }
    if front <= back {
        let wants = "the front axle's z is above `back`, the back axle's: the car faces +z";
        return Err(Unfit::Field { field: "front", found: front.to_string(), wants });
    }
    let travel = above("travel", "how far a wheel hangs below `hang` is above 0")?;
    let spring = above("spring", "the suspension's swings a second are above 0 (1.5 is a family car's)")?;
    let damping = from("damping", "the suspension's damping is 0 (it never stops swinging) or more")?;
    let steer = n("steer");
    if !(steer.is_finite() && (0.0..90.0).contains(&steer)) {
        let wants = "the most the front wheels steer is from 0 to under 90 degrees";
        return Err(Unfit::Field { field: "steer", found: steer.to_string(), wants });
    }
    let named = text(world, entity, vehicle, "drive");
    let Some(drive) = DRIVES.iter().position(|drive| *drive == named) else {
        let wants = "the wheels the engine turns are \"front\", \"back\" or \"all\"";
        return Err(Unfit::Field { field: "drive", found: format!("\"{named}\""), wants });
    };
    let torque = from("torque", "the engine's most torque is 0 (no engine) or more")?;
    let rpm = above("rpm", "the engine's most revolutions a minute are above 0")?;
    let brakes = from("brakes", "the most a brake does is 0 (no brakes) or more")?;
    let handbrakes = from("handbrakes", "the most the handbrake does is 0 (none) or more")?;
    let mut driver = [n("forward"), n("right"), n("brake"), n("handbrake")];
    for (at, field) in ["forward", "right", "brake", "handbrake"].into_iter().enumerate() {
        if driver[at].is_nan() {
            let wants =
                "what a driver does is a number: -1 to 1 for `forward` and `right`, 0 to 1 for the brakes";
            return Err(Unfit::Field { field, found: "nan".to_owned(), wants });
        }
        driver[at] = driver[at].clamp(if at < 2 { -1.0 } else { 0.0 }, 1.0);
    }
    // A torque is a mass times units squared a second squared.
    let turning = unit * unit;
    let numbers = [
        wheel / unit,
        width / unit,
        track / unit,
        front / unit,
        back / unit,
        hang / unit,
        travel / unit,
        spring,
        damping,
        steer.to_radians(),
        torque / turning,
        rpm,
        brakes / turning,
        handbrakes / turning,
    ];
    Ok((Car { numbers, drive: drive as u8 }, driver))
}

impl Vehicles {
    /// A vehicle number not in use.
    fn number(&mut self) -> u32 {
        self.free.pop().unwrap_or_else(|| {
            self.next += 1;
            self.next - 1
        })
    }

    /// Takes a car out of the table and gives its number back; Jolt's is gone already or
    /// is removed here.
    fn drop_slot(&mut self, slot: usize, space: &mut Space) {
        if let Some(ridden) = self.held.get_mut(slot).and_then(Option::take) {
            space.scrap(ridden.number);
            self.free.push(ridden.number);
        }
    }

    /// Forgets the cars that went with a body (`numbers`, as [`Space::destroy`] returns
    /// them), so the next sync makes them again on the bodies their entities have then.
    pub(crate) fn lost(&mut self, numbers: &[u32], space: &mut Space) {
        for slot in 0..self.held.len() {
            if self.held[slot].as_ref().is_some_and(|ridden| numbers.contains(&(CAR | ridden.number))) {
                self.drop_slot(slot, space);
            }
        }
    }

    /// Makes the cars equal to the components: those whose entity or component is gone
    /// removed, the rest made, made again or driven. `body_of` is the body an entity has
    /// now. The first entity that cannot be a car is left in [`Vehicles::unfit`].
    pub(crate) fn sync(
        &mut self,
        world: &World,
        vehicle: ComponentId,
        unit: f32,
        space: &mut Space,
        body_of: &dyn Fn(Entity) -> Option<(u32, Role)>,
    ) {
        self.unfit = None;
        if world.len(vehicle) == 0 && self.held.iter().all(Option::is_none) {
            return;
        }
        for slot in 0..self.held.len() {
            let gone = self.held[slot]
                .as_ref()
                .is_some_and(|ridden| !world.is_alive(ridden.entity) || !world.has(ridden.entity, vehicle));
            if gone {
                self.drop_slot(slot, space);
            }
        }
        let mut visit = std::mem::take(&mut self.visit);
        visit.clear();
        visit.extend(world.entities(vehicle));
        visit.sort_unstable_by_key(|entity| entity.index());
        for &entity in &visit {
            if let Err(unfit) = self.sync_one(world, vehicle, unit, space, body_of, entity) {
                self.drop_slot(entity.index() as usize, space);
                self.unfit.get_or_insert((entity, unfit));
            }
        }
        self.visit = visit;
    }

    fn sync_one(
        &mut self,
        world: &World,
        vehicle: ComponentId,
        unit: f32,
        space: &mut Space,
        body_of: &dyn Fn(Entity) -> Option<(u32, Role)>,
        entity: Entity,
    ) -> Result<(), Unfit> {
        let body = match body_of(entity) {
            Some((body, Role::Dynamic)) => body,
            Some((_, Role::Mover)) => return Err(Unfit::Body("mover")),
            Some((_, Role::Kinematic)) => return Err(Unfit::Body("kinematic")),
            Some((_, Role::Static)) if world.component("Body").is_some_and(|b| world.has(entity, b)) => {
                return Err(Unfit::Body("static"))
            }
            Some((_, Role::Static)) => return Err(Unfit::Body("none")),
            None => return Err(Unfit::NoCollider),
        };
        let (car, driver) = car(world, vehicle, entity, unit)?;
        let slot = entity.index() as usize;
        if self.held.len() <= slot {
            self.held.resize_with(slot + 1, || None);
        }
        let same = |ridden: &Ridden| {
            ridden.entity == entity
                && ridden.body == body
                && ridden.car == car
                && space.car(ridden.number).is_some()
        };
        if !self.held[slot].as_ref().is_some_and(same) {
            self.drop_slot(slot, space);
            let number = self.number();
            if !space.build(number, body, &car) {
                self.free.push(number);
                let wants = "Jolt could not make a car of it";
                return Err(Unfit::Field { field: "wheel", found: car.numbers[0].to_string(), wants });
            }
            // A driver who does nothing yet: whatever the fields say is new to this car.
            self.held[slot] = Some(Ridden { entity, number, body, car, driver: [0.0; 4] });
        }
        // Told each step, since a car that still rolls the other way brakes until it stops.
        let ridden = self.held[slot].as_mut().expect("made above");
        let woke = ridden.driver.map(f32::to_bits) != driver.map(f32::to_bits);
        ridden.driver = driver;
        ridden.drive(space, woke);
        Ok(())
    }

    /// Tells every car again what its driver last did. After a put back: Jolt's state
    /// holds what each driver does, and how the front wheels are turned follows from it.
    pub(crate) fn drive_again(&self, space: &mut Space) {
        for ridden in self.held.iter().flatten() {
            ridden.drive(space, false);
        }
    }

    /// Writes what each car does into its `Vehicle`: `out` is the fields `speed`, `revs`,
    /// `gear` and `touching`. Each is written only where it changed.
    pub(crate) fn write_back(&self, world: &mut World, out: [Handle; 4], space: &Space, unit: f32) {
        for ridden in self.held.iter().flatten() {
            let Some(now) = space.driven(ridden.number) else { continue };
            let touching = (0..4).filter(|wheel| now[10 + wheel * 8] == 1.0).count() as i32;
            let values = [
                Value::F32(now[0] * unit),
                Value::F32(now[1]),
                Value::I32(now[2] as i32),
                Value::I32(touching),
            ];
            for (field, value) in out.into_iter().zip(values) {
                let same = match (world.value(ridden.entity, field), &value) {
                    (Some(Value::F32(was)), Value::F32(now)) => was.to_bits() == now.to_bits(),
                    (was, now) => was.as_ref() == Some(now),
                };
                if !same {
                    world.put(ridden.entity, field, &value);
                }
            }
        }
    }

    /// The body and what it was made of for vehicle `number`, for a snapshot to make it again.
    pub(crate) fn by_number(&self, number: u32) -> Option<(u32, &Car)> {
        let ridden = self.held.iter().flatten().find(|ridden| ridden.number == number)?;
        Some((ridden.body, &ridden.car))
    }

    /// The four wheels of a car's number, in world units.
    fn wheels_of(space: &Space, number: u32, unit: f32) -> Option<[Wheel3d; 4]> {
        let now = space.driven(number)?;
        Some(std::array::from_fn(|wheel| {
            let [x, y, z, qx, qy, qz, qw, touching] = std::array::from_fn(|at| now[3 + wheel * 8 + at]);
            Wheel3d { at: [x * unit, y * unit, z * unit], turn: [qx, qy, qz, qw], touching: touching == 1.0 }
        }))
    }
}

impl Sim {
    /// The four wheels of `entity`'s car as they are now: front left, front right, back
    /// left, back right. None for an entity that is no car.
    pub(crate) fn wheels(&self, entity: Entity) -> Option<[Wheel3d; 4]> {
        let ridden = self.vehicles.held.get(entity.index() as usize)?.as_ref()?;
        (ridden.entity == entity)
            .then(|| Vehicles::wheels_of(&self.space, ridden.number, self.settings.unit))
            .flatten()
    }

    /// Every car's wheels as they are now, in the order of the entities' slots.
    pub(crate) fn vehicles(&self) -> Vec<crate::Vehicle3d> {
        let drawn = |ridden: &Ridden| {
            let wheels = Vehicles::wheels_of(&self.space, ridden.number, self.settings.unit)?;
            Some(crate::Vehicle3d { entity: ridden.entity, wheels })
        };
        self.vehicles.held.iter().flatten().filter_map(drawn).collect()
    }

    /// The first entity whose `Vehicle` the last sync could not make a car of, and why.
    pub(crate) fn unfit(&self) -> Option<(Entity, Unfit)> {
        self.vehicles.unfit.clone()
    }
}

frost_core::bytes_struct!(Ridden { entity, number, body, car, driver });

/// A moment's vehicles. Which entity could not be a car is not written: each step finds
/// it again.
impl frost_core::bytes::Bytes for Vehicles {
    fn put(&self, w: &mut frost_core::bytes::Writer) {
        w.put(&self.held);
        w.put(&self.free);
        w.put(&self.next);
        w.put(&self.visit);
    }
    fn take(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        Ok(Vehicles { held: r.take()?, free: r.take()?, next: r.take()?, visit: r.take()?, unfit: None })
    }
}
