//! `MouseLook`: a camera that shows its player's look at once in a game played over the net.
//! What a player does is given to a step a little ahead (`[net] delay`, and what a slow
//! machine adds), and a head that turns a twentieth of a second late is what is felt most of
//! it. The component says how a script turns the camera by the player's look: which actions,
//! how far, within what, round what. So the engine turns the picture's camera by the looks
//! that are given and not yet played, and when their steps are played the script has turned
//! it as far and there is nothing left to add.
//!
//! The camera is lent to the drawing turned and then put back, as [`World::drawn_between`]
//! lends it, so no step, checksum, snapshot or script ever sees it; and a game with nothing
//! given ahead (alone, a replay, a kept picture) is drawn as it is.

use crate::{quat, Entity, Place, Queries, Schema, Value, World};

/// The component's name.
pub const MOUSE_LOOK: &str = "MouseLook";

/// How far in front of a wall the camera is kept, in metres: as a `Follow`.
const CLEAR: f64 = 0.2;

/// The `MouseLook` component: declared in a 3D game that names it.
pub fn mouse_look_schema() -> Schema {
    Schema::new(MOUSE_LOOK)
        .field("right", Value::Str(String::new()))
        .field("up", Value::Str(String::new()))
        .field("right_degrees", Value::F32(0.1))
        .field("up_degrees", Value::F32(0.1))
        .field("lowest", Value::F32(-89.0))
        .field("highest", Value::F32(89.0))
        .entity("around", "")
        .field("height", Value::F32(0.0))
        .field("walls", Value::I32(0xffff))
        .field("on", Value::Bool(true))
}

impl World {
    /// The actions the `MouseLook` of `camera` reads, right and up, an empty name for none:
    /// None with no such component, or with `on` false.
    pub fn looks_by(&self, camera: Entity) -> Option<[&str; 2]> {
        let part = self.component(MOUSE_LOOK)?;
        let row = self.row(camera, part)?;
        self.column_bool(part, "on")?.at(row).then_some(())?;
        let name = |field| Some(self.column_str(part, field)?[row].as_str());
        Some([name("right")?, name("up")?])
    }

    /// The own place of `camera` once its `MouseLook` turned it by each of `looks`, the
    /// values of its two actions step by step. A line from what it goes round that `walls`
    /// ends keeps it in front of there; but where one stands already between the two, the
    /// script does not mind them, and nor does this. None where nothing is turned.
    pub fn looked(
        &self,
        camera: Entity,
        looks: impl Iterator<Item = [f32; 2]>,
        walls: Option<&dyn Queries>,
    ) -> Option<Place> {
        let part = self.component(MOUSE_LOOK)?;
        let row = self.row(camera, part)?;
        let number = |field| Some(f64::from(self.column_f32(part, field)?.at(row)));
        let (seen, own) = (self.place(camera)?, self.own_place(camera)?);
        let ahead = quat::rotate(seen.turn, [0.0, 0.0, -1.0]);
        let was = quat::angle(ahead[1], f64::sqrt(ahead[0] * ahead[0] + ahead[2] * ahead[2])).to_degrees();
        // One that stands past them already is not pulled back.
        let (lowest, highest) = (number("lowest")?.min(was), number("highest")?.max(was));
        let (right_by, up_by) = (number("right_degrees")?, number("up_degrees")?);
        let (mut yaw, mut pitch) = (0.0, was);
        for [right, up] in looks {
            yaw -= f64::from(right) * right_by;
            pitch = (pitch + f64::from(up) * up_by).clamp(lowest, highest);
        }
        if yaw == 0.0 && pitch == was || !(yaw.is_finite() && pitch.is_finite()) {
            return None;
        }
        let turn =
            quat::mul(quat::mul(quat::turn(yaw, 0.0, 0.0), seen.turn), quat::turn(0.0, pitch - was, 0.0));
        let away = |turn: quat::Quat| [-turn[0], -turn[1], -turn[2], turn[3]];
        let mut moved = [0.0; 3];
        let around = self.column_str(part, "around")?[row].as_str();
        if let Some((round, at)) = self.named(around).and_then(|round| Some((round, self.place(round)?.at))) {
            let middle = [at[0], at[1] + number("height")?, at[2]];
            let off = quat::rotate(away(seen.turn), [0, 1, 2].map(|axis| seen.at[axis] - middle[axis]));
            let mut off = quat::rotate(turn, off);
            let mask = self.column_i32(part, "walls")?.at(row) as u32;
            if let Some(walls) = walls.filter(|_| mask != 0) {
                let from = middle.map(|n| n as f32);
                let hit = |to: [f64; 3]| walls.ray3d(from, to.map(|n| n as f32), mask, Some(round));
                let to = [0, 1, 2].map(|axis| middle[axis] + off[axis]);
                if let Some(hit) = hit(to).filter(|_| hit(seen.at).is_none()) {
                    let long = f64::sqrt(off.iter().map(|n| n * n).sum());
                    let share = (f64::from(hit.fraction) - CLEAR / long).max(0.0);
                    off = off.map(|n| n * share);
                }
            }
            moved = [0, 1, 2].map(|axis| middle[axis] + off[axis] - seen.at[axis]);
        }
        // What is above it stays: the change is made in the camera's own frame, and its way
        // in the frame of what it is under.
        let above = quat::mul(seen.turn, away(own.turn));
        let way = quat::rotate(away(above), moved);
        let at = [0, 1, 2].map(|axis| own.at[axis] + way[axis] * own.scale[axis] / seen.scale[axis]);
        let turn = quat::unit(quat::mul(own.turn, quat::mul(away(seen.turn), turn)));
        at.iter().all(|n| n.is_finite()).then_some(Place { at, turn, scale: own.scale })
    }

    /// Lends the world to `draw` with a thing at an own place that is not its own, and puts
    /// its own back.
    pub fn drawn_at<R>(&mut self, at: Option<(Entity, Place)>, draw: impl FnOnce(&mut World) -> R) -> R {
        let Some(((thing, place), transform)) = at.zip(self.component("Transform")) else {
            return draw(self);
        };
        let [x, y, z] = place.at.map(|n| n as f32);
        let [qx, qy, qz, qw] = quat::fields(place.turn);
        let lent = [("x", x), ("y", y), ("z", z), ("qx", qx), ("qy", qy), ("qz", qz), ("qw", qw)];
        let held = lent.map(|(field, value)| self.lend(thing, transform, field, &Value::F32(value)));
        let drawn = draw(self);
        for ((field, _), held) in lent.into_iter().zip(held) {
            if let Some(held) = held {
                self.lend(thing, transform, field, &held);
            }
        }
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera three metres behind and one to the right of a point 1.5 above the hero, as a
    /// script places it for a yaw and a pitch.
    fn placed(yaw: f64, pitch: f64) -> Place {
        let turn = quat::turn(yaw, pitch, 0.0);
        let off = quat::rotate(turn, [1.0, 0.0, 3.0]);
        Place { at: [5.0 + off[0], 1.5 + off[1], -2.0 + off[2]], turn, scale: [1.0; 3] }
    }

    fn put(world: &mut World, thing: Entity, place: Place) {
        let transform = world.component("Transform").unwrap();
        let [qx, qy, qz, qw] = quat::fields(place.turn);
        let at = place.at.map(|n| n as f32);
        for (field, value) in
            ["x", "y", "z", "qx", "qy", "qz", "qw"].into_iter().zip([at[0], at[1], at[2], qx, qy, qz, qw])
        {
            world.set(thing, transform, field, Value::F32(value)).unwrap();
        }
    }

    fn world(around: &str) -> (World, Entity) {
        let mut world = World::new();
        world.declare(crate::Space::Three.transform()).unwrap();
        world.declare(crate::parent_schema()).unwrap();
        world.declare(mouse_look_schema()).unwrap();
        let [transform, look] = ["Transform", MOUSE_LOOK].map(|part| world.component(part).unwrap());
        let [hero, eye] = ["hero", "eye"].map(|name| {
            let thing = world.spawn();
            world.name(thing, name).unwrap();
            world.insert(thing, transform).unwrap();
            thing
        });
        world.insert(eye, look).unwrap();
        for (field, value) in [
            ("right", Value::Str("look_x".to_owned())),
            ("around", Value::Str(around.to_owned())),
            ("height", Value::F32(1.5)),
            ("right_degrees", Value::F32(0.5)),
            ("up_degrees", Value::F32(0.25)),
            ("highest", Value::F32(40.0)),
        ] {
            world.set(eye, look, field, value).unwrap();
        }
        put(&mut world, hero, Place { at: [5.0, 0.0, -2.0], ..Place::ORIGIN });
        (world, eye)
    }

    fn near(one: Place, other: Place) {
        let turned = quat::mul([-one.turn[0], -one.turn[1], -one.turn[2], one.turn[3]], other.turn);
        assert!(turned[..3].iter().all(|n| n.abs() < 1e-6), "{one:?} {other:?}");
        assert!((0..3).all(|axis| (one.at[axis] - other.at[axis]).abs() < 1e-5), "{one:?} {other:?}");
    }

    #[test]
    fn a_camera_is_turned_to_where_the_script_will_put_it_step_by_step_within_its_limits() {
        let (mut world, eye) = world("hero");
        put(&mut world, eye, placed(170.0, 20.0));
        // 30 degrees right over the back of the turn; up past 40, held there, and down 5.
        let looks = [[20.0, 40.0], [20.0, 60.0], [20.0, -20.0]];
        near(world.looked(eye, looks.into_iter(), None).unwrap(), placed(140.0, 35.0));
        assert_eq!(world.looked(eye, std::iter::empty(), None), None);
        assert_eq!(world.looked(eye, [[0.0; 2]; 4].into_iter(), None), None, "nothing to turn");
        // One the script put past its limit is not pulled back.
        put(&mut world, eye, placed(0.0, 60.0));
        near(world.looked(eye, [[2.0, 9.0]].into_iter(), None).unwrap(), placed(-1.0, 60.0));
    }

    #[test]
    fn an_eye_under_a_turned_and_larger_body_turns_on_the_spot() {
        let (mut world, eye) = world("");
        let body = world.named("hero").unwrap();
        let [transform, parent] = ["Transform", "Parent"].map(|part| world.component(part).unwrap());
        put(
            &mut world,
            body,
            Place { at: [1.0, 2.0, 3.0], turn: quat::turn(70.0, 0.0, 0.0), scale: [1.0; 3] },
        );
        for side in ["sx", "sy", "sz"] {
            world.set(body, transform, side, Value::F32(2.0)).unwrap();
        }
        world.insert(eye, parent).unwrap();
        world.set(eye, parent, "of", Value::Str("hero".to_owned())).unwrap();
        put(
            &mut world,
            eye,
            Place { at: [0.0, 1.6, 0.1], turn: quat::turn(0.0, 10.0, 0.0), scale: [1.0; 3] },
        );
        let (was, sum) = (world.place(eye).unwrap(), world.checksum());
        let own = world.looked(eye, [[20.0, 40.0]].into_iter(), None);
        let drawn = world.drawn_at(own.map(|own| (eye, own)), |world| world.place(eye).unwrap());
        near(drawn, Place { turn: quat::turn(60.0, 20.0, 0.0), ..was });
        assert_eq!((world.place(eye).unwrap(), world.checksum()), (was, sum), "put back to the bit");
    }

    #[test]
    fn a_wall_brings_it_closer_but_not_where_the_script_looks_through_it() {
        /// Solid past x = 7, for a line from the point it goes round.
        struct Wall(Entity);
        impl Queries for Wall {
            fn ray(&self, _: (f32, f32), _: (f32, f32), _: u32, _: Option<Entity>) -> Option<crate::RayHit> {
                None
            }
            fn cast(
                &self,
                _: (f32, f32),
                _: (f32, f32),
                _: (f32, f32),
                _: u32,
                _: Option<Entity>,
            ) -> Option<crate::RayHit> {
                None
            }
            fn overlap(&self, _: (f32, f32), _: (f32, f32), _: u32, _: Option<Entity>) -> Vec<Entity> {
                Vec::new()
            }
            fn ground(&self, _: Entity) -> Option<Entity> {
                None
            }
            fn mass(&self, _: Entity) -> Option<crate::Mass> {
                None
            }
            fn ray3d(
                &self,
                from: [f32; 3],
                to: [f32; 3],
                _: u32,
                _: Option<Entity>,
            ) -> Option<crate::RayHit3d> {
                (to[0] > 7.0).then(|| crate::RayHit3d {
                    entity: self.0,
                    at: to,
                    normal: [-1.0, 0.0, 0.0],
                    fraction: (7.0 - from[0]) / (to[0] - from[0]),
                })
            }
        }
        let (mut world, eye) = world("hero");
        put(&mut world, eye, placed(20.0, 0.0));
        let turned =
            |world: &World| world.looked(eye, [[-100.0, 0.0]].into_iter(), Some(&Wall(eye))).unwrap();
        let close = turned(&world);
        assert!(placed(70.0, 0.0).at[0] > 7.5 && (6.5..7.0).contains(&close.at[0]), "{close:?}");
        near(Place { at: placed(70.0, 0.0).at, ..close }, placed(70.0, 0.0));
        put(&mut world, eye, placed(50.0, 0.0));
        near(turned(&world), placed(100.0, 0.0));
    }

    #[test]
    fn one_that_is_off_names_no_action() {
        let (mut world, eye) = world("hero");
        assert_eq!(world.looks_by(eye), Some(["look_x", ""]));
        world.set(eye, world.component(MOUSE_LOOK).unwrap(), "on", Value::Bool(false)).unwrap();
        assert_eq!(world.looks_by(eye), None);
        assert_eq!(world.looks_by(world.named("hero").unwrap()), None);
    }
}
