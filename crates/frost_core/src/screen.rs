//! Projection for gameplay, in the pointer's coordinates (-1 to 1, y down).
use crate::{quat, Entity, Mat4, Place, Value, World};

/// Values not yet in their columns, read in their place ([`crate::Written`]).
type Written<'a> = &'a [crate::Written];

fn camera(
    world: &World,
    entity: Entity,
    size: (f32, f32),
    written: Written,
) -> Result<(Place, [f64; 16]), String> {
    let bad =
        || "E0575: screen projection needs a 3D Camera with a Transform and a positive frame size".to_owned();
    let c = world.component("Camera").ok_or_else(bad)?;
    if !world.has(entity, c) || world.field(c, "fov").is_none() || size.0 <= 0.0 || size.1 <= 0.0 {
        return Err(bad());
    }
    let read = |f| match world.get(entity, c, f) {
        Ok(Value::F32(n)) => f64::from(n),
        _ => 0.0,
    };
    let place = world.place_with(entity, written).ok_or_else(bad)?;
    Ok((place, Mat4::lens(read("fov"), f64::from(size.0 / size.1), read("near"), read("far"))))
}

/// A world point as pointer x/y and signed distance along the camera's forward axis.
/// Positive depth is in front; zero depth cannot be projected. No screen clipping. Values
/// in `written` are read in place of their columns ([`crate::Written`]).
pub fn screen_project(
    world: &World,
    entity: Entity,
    size: (f32, f32),
    point: [f64; 3],
    written: Written,
) -> Result<[f64; 3], String> {
    let (camera, lens) = camera(world, entity, size, written)?;
    if !point.iter().all(|n| n.is_finite()) {
        return Err("E0575: project a finite world point".into());
    }
    let local = Place { scale: [1.0; 3], ..camera }.local(&Place { at: point, ..Place::ORIGIN });
    let depth = -local.at[2];
    if depth.abs() < 1e-12 {
        return Err("E0575: a point on the camera plane has no screen point; choose one in front".into());
    }
    Ok([local.at[0] * lens[0] / depth, -local.at[1] * lens[5] / depth, depth])
}

/// A ray from the camera through pointer coordinates: world origin and unit direction,
/// with `written` read as [`screen_project`] reads it.
pub fn screen_ray(
    world: &World,
    entity: Entity,
    size: (f32, f32),
    point: [f64; 2],
    written: Written,
) -> Result<([f64; 3], [f64; 3]), String> {
    let (camera, lens) = camera(world, entity, size, written)?;
    if !point.iter().all(|n| n.is_finite()) {
        return Err("E0575: a screen ray needs finite pointer coordinates".into());
    }
    let direction = quat::rotate(camera.turn, [point[0] / lens[0], -point[1] / lens[5], -1.0]);
    let length = f64::sqrt(direction.iter().map(|n| n * n).sum());
    Ok((camera.at, direction.map(|n| n / length)))
}

/// Where `thing` is seen on a frame `size` units across and up (the units of an entity
/// with `Screen`, from the frame's bottom-left corner), through `camera`, a player's
/// ([`crate::Eyes::camera`]). In 2D as the renderer draws it, by the
/// camera's place, its `Shake` and its `zoom` (with none, the world is the frame); in 3D
/// by [`screen_project`], with how far in front of the camera it is. A thing with `Screen`
/// is on the frame where it is. None for a thing with no place, or in 3D one on or behind
/// the camera's plane.
pub fn seen(world: &World, camera: Option<Entity>, thing: Entity, size: (f32, f32)) -> Option<[f64; 3]> {
    let at = world.place(thing)?.at;
    if world.component("Screen").is_some_and(|screen| world.has(thing, screen)) {
        return Some([at[0], at[1], 0.0]);
    }
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let Some((c, camera)) = world.component("Camera").zip(camera) else {
        return Some([at[0], at[1], 0.0]);
    };
    if world.field(c, "fov").is_some() {
        let [x, y, depth] = screen_project(world, camera, size, at, &[]).ok()?;
        return (depth > 0.0).then_some([(x + 1.0) / 2.0 * w, (1.0 - y) / 2.0 * h, depth]);
    }
    let number = |component, field| match world.get(camera, component, field) {
        Ok(Value::F32(n)) => f64::from(n),
        _ => 0.0,
    };
    let eye = world.place(camera)?.at;
    let shake = world.component(crate::SHAKE).filter(|shake| world.has(camera, *shake));
    let off = shake.map_or([0.0; 2], |shake| [number(shake, "x"), number(shake, "y")]);
    let zoom = Some(number(c, "zoom")).filter(|zoom| *zoom > 0.0).unwrap_or(1.0);
    Some([w / 2.0 + (at[0] - eye[0] - off[0]) * zoom, h / 2.0 + (at[1] - eye[1] - off[1]) * zoom, 0.0])
}

#[cfg(test)]
mod tests {
    use crate::{Entity, Schema, Space, Value, World};

    /// A world in `space` with a `Camera` of `fields`, and a thing at `at`.
    fn world(space: Space, camera: Schema) -> (World, crate::ComponentId, crate::ComponentId) {
        let mut world = World::new();
        let transform = world.declare(space.transform()).unwrap();
        let camera = world.declare(camera).unwrap();
        (world, transform, camera)
    }

    /// Where the game's one camera sees `thing`.
    fn seen(world: &World, thing: Entity, size: (f32, f32)) -> Option<[f64; 3]> {
        super::seen(world, world.eyes(crate::PlayerId(0)).camera(), thing, size)
    }

    fn put(world: &mut World, transform: crate::ComponentId, at: &[(&str, f32)]) -> Entity {
        let thing = world.spawn();
        world.insert(thing, transform).unwrap();
        for (field, value) in at {
            world.set(thing, transform, field, Value::F32(*value)).unwrap();
        }
        thing
    }

    #[test]
    fn a_thing_is_seen_where_the_camera_draws_it_in_2d_and_in_3d() {
        let (mut flat, transform, camera) =
            world(Space::Two, Schema::new("Camera").field("zoom", Value::F32(1.0)));
        let thing = put(&mut flat, transform, &[("x", 120.0), ("y", 50.0)]);
        // No camera: the world is the frame.
        assert_eq!(seen(&flat, thing, (320.0, 180.0)), Some([120.0, 50.0, 0.0]));
        let eye = put(&mut flat, transform, &[("x", 60.0), ("y", 40.0)]);
        flat.insert(eye, camera).unwrap();
        flat.set(eye, camera, "zoom", Value::F32(2.0)).unwrap();
        assert_eq!(seen(&flat, thing, (320.0, 180.0)), Some([280.0, 110.0, 0.0]));
        let screen = flat.declare(Schema::new("Screen")).unwrap();
        flat.insert(thing, screen).unwrap();
        assert_eq!(seen(&flat, thing, (320.0, 180.0)), Some([120.0, 50.0, 0.0]), "on the screen");

        let lens = Schema::new("Camera")
            .field("fov", Value::F32(90.0))
            .field("near", Value::F32(0.1))
            .field("far", Value::F32(100.0));
        let (mut deep, transform, camera) = world(Space::Three, lens);
        let eye = put(&mut deep, transform, &[]);
        deep.insert(eye, camera).unwrap();
        deep.set(eye, camera, "fov", Value::F32(90.0)).unwrap();
        // Looking down -z: ahead in the middle, as far as it is in front; behind, not seen.
        let ahead = put(&mut deep, transform, &[("z", -10.0)]);
        assert_eq!(seen(&deep, ahead, (200.0, 100.0)), Some([100.0, 50.0, 10.0]));
        let up = put(&mut deep, transform, &[("y", 10.0), ("z", -10.0)]);
        let [x, y, _] = seen(&deep, up, (200.0, 100.0)).unwrap();
        assert!(x == 100.0 && (y - 100.0).abs() < 1e-9, "{x} {y}: on the top edge at 90 degrees");
        let behind = put(&mut deep, transform, &[("z", 10.0)]);
        assert_eq!(seen(&deep, behind, (200.0, 100.0)), None);
    }
}
