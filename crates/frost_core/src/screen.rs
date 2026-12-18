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
