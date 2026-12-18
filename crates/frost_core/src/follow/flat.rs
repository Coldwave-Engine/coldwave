//! A 2D game's followers, framed as a camera operator would: the thing (with every thing
//! `Tags` names `tag`, kept in frame together) may wander a dead zone of `dead_w` by `dead_h`
//! about the middle of the frame before the camera moves, never leaves the soft zone
//! (`soft_w` by `soft_h`), is led by `ahead` seconds of its own motion, and is eased to,
//! across and up by `speed` and `speed_y`. With `fit` the camera's `zoom` is eased to keep
//! them all in frame with that margin, and with `within` the frame is held inside a
//! thing's box or polygon collider. Worked in 64 bits and rounded to the fields' 32, as in
//! 3D: the same bits on every machine and in a browser.

use crate::{ComponentId, Entity, Value, World};

/// The fields of a 2D `Follow`, after the first: added without moving a recorded run.
pub(super) const ADDED: [&str; 14] = [
    "speed_y", "dead_w", "dead_h", "soft_w", "soft_h", "ahead", "lead_x", "lead_y", "was_x", "was_y", "seen",
    "tag", "fit", "fit_most",
];

fn number(world: &World, entity: Entity, component: ComponentId, field: &str) -> f64 {
    match world.get(entity, component, field) {
        Ok(Value::F32(n)) => f64::from(n),
        Ok(Value::I32(n)) => f64::from(n),
        Ok(Value::Bool(n)) => f64::from(u8::from(n)),
        _ => 0.0,
    }
}

fn named(world: &World, entity: Entity, component: ComponentId, field: &str) -> Option<Entity> {
    match world.get(entity, component, field) {
        Ok(Value::Str(name)) => world.named(&name),
        _ => None,
    }
}

/// Moves each follower in `followers` by `seconds` (at once for 0), in their order. `frame`
/// is the frame's width and height in world units at a zoom of 1.
pub(super) fn follow_2d(
    world: &mut World,
    seconds: f32,
    follow: ComponentId,
    followers: &[Entity],
    frame: [f64; 2],
) {
    let Some(transform) = world.component("Transform") else { return };
    let (Some(x_at), Some(y_at)) = (world.field(transform, "x"), world.field(transform, "y")) else { return };
    let camera = world.component("Camera");
    for &entity in followers {
        let (Some(of), Some(now)) = (named(world, entity, follow, "of"), world.own_place(entity)) else {
            continue;
        };
        let Some(target) = world.place(of) else { continue };
        let read = |field: &str| number(world, entity, follow, field);
        let [speed, dx, dy, ahead, fit] = ["speed", "x", "y", "ahead", "fit"].map(read);
        let speed_y = if read("speed_y") < 0.0 { speed } else { read("speed_y") };
        let (was, led, seen) =
            ([read("was_x"), read("was_y")], [read("lead_x"), read("lead_y")], read("seen") > 0.0);
        let dead = [read("dead_w") / 2.0, read("dead_h") / 2.0];
        let soft = [read("soft_w") / 2.0, read("soft_h") / 2.0];
        let fit_most = read("fit_most").max(1e-3);
        let snap = seconds <= 0.0;
        let k = |speed: f64| if snap || speed <= 0.0 { 1.0 } else { (speed * f64::from(seconds)).min(1.0) };
        let ks = [k(speed), k(speed_y)];
        // The point framed: the thing, or the middle of it and every thing tagged `tag`.
        let tag = match world.get(entity, follow, "tag") {
            Ok(Value::Str(tag)) => tag,
            _ => String::new(),
        };
        let mut low = [target.at[0], target.at[1]];
        let mut high = low;
        for place in tagged(world, &tag).into_iter().filter_map(|thing| world.place(thing)) {
            for axis in 0..2 {
                low[axis] = low[axis].min(place.at[axis]);
                high[axis] = high[axis].max(place.at[axis]);
            }
        }
        let middle =
            [0, 1].map(|axis| if tag.is_empty() { target.at[axis] } else { (low[axis] + high[axis]) / 2.0 });
        let mut wanted = [middle[0] + dx, middle[1] + dy];
        // Led by its own motion: how far it went last step, over that step, `ahead` seconds on.
        if ahead > 0.0 {
            let seen = seen && !snap;
            let lead = [0, 1].map(|axis| {
                let goal = if seen { (middle[axis] - was[axis]) / f64::from(seconds) * ahead } else { 0.0 };
                led[axis] + (goal - led[axis]) * ks[axis]
            });
            wanted = [wanted[0] + lead[0], wanted[1] + lead[1]];
            let kept = [("lead_x", lead[0]), ("lead_y", lead[1]), ("was_x", middle[0]), ("was_y", middle[1])];
            for (field, value) in kept {
                let _ = world.set(entity, follow, field, Value::F32(value as f32));
            }
            let _ = world.set(entity, follow, "seen", Value::Bool(true));
        }
        let mut place = [0, 1].map(|axis| {
            let (now, wanted) = (now.at[axis], wanted[axis]);
            // Inside the dead zone it stays; past it, it goes as far as brings the point to
            // its edge.
            let goal = if snap {
                wanted
            } else if wanted > now + dead[axis] {
                wanted - dead[axis]
            } else if wanted < now - dead[axis] {
                wanted + dead[axis]
            } else {
                now
            };
            let next = now + (goal - now) * ks[axis];
            match soft[axis] > 0.0 {
                true => next.clamp(wanted - soft[axis], wanted + soft[axis]),
                false => next,
            }
        });
        let zoom_at = camera
            .filter(|camera| world.has(entity, *camera))
            .map(|camera| (camera, number(world, entity, camera, "zoom")));
        let mut zoom = zoom_at.map_or(1.0, |(_, zoom)| zoom);
        if let (Some((camera, _)), true) = (zoom_at, fit > 0.0) {
            let span = [0, 1].map(|axis| high[axis] - low[axis] + 2.0 * fit);
            let goal = (frame[0] / span[0]).min(frame[1] / span[1]).min(fit_most);
            zoom += (goal - zoom) * ks[0];
            let _ = world.set(entity, camera, "zoom", Value::F32(zoom as f32));
        }
        if let Some(within) = named(world, entity, follow, "within") {
            let half = [frame[0] / (2.0 * zoom.max(1e-6)), frame[1] / (2.0 * zoom.max(1e-6))];
            if let Some(corners) = outline(world, within) {
                place = confine(place, half, &corners);
            }
        }
        world.put(entity, x_at, &Value::F32(place[0] as f32));
        world.put(entity, y_at, &Value::F32(place[1] as f32));
    }
}

/// Every thing whose `Tags` hold the word `tag`, in the order the world keeps them: none
/// for an empty one.
fn tagged(world: &World, tag: &str) -> Vec<Entity> {
    let Some(tags) = world.component("Tags").filter(|_| !tag.is_empty()) else { return Vec::new() };
    let lists = world.column_str(tags, "list").unwrap_or_default();
    let words = |list: &String| list.split(|c: char| c == ',' || c.is_whitespace()).any(|word| word == tag);
    world.entities(tags).zip(lists).filter(|(_, list)| words(list)).map(|(thing, _)| thing).collect()
}

/// The corners of the box or the polygon `thing`'s `Collider` is, in the world: grown by
/// its `Scale`, not turned.
fn outline(world: &World, thing: Entity) -> Option<Vec<[f64; 2]>> {
    let collider = world.component("Collider").filter(|collider| world.has(thing, *collider))?;
    let at = world.place(thing)?.at;
    let grown = world
        .component("Scale")
        .filter(|scale| world.has(thing, *scale))
        .map_or([1.0, 1.0], |scale| [number(world, thing, scale, "x"), number(world, thing, scale, "y")]);
    let shape = match world.get(thing, collider, "shape") {
        Ok(Value::Str(shape)) => shape,
        _ => return None,
    };
    let local: Vec<[f64; 2]> = match shape.as_str() {
        "box" => {
            let (w, h) =
                (number(world, thing, collider, "w") / 2.0, number(world, thing, collider, "h") / 2.0);
            vec![[-w, -h], [w, -h], [w, h], [-w, h]]
        }
        "polygon" => {
            let points = match world.get(thing, collider, "points") {
                Ok(Value::Str(points)) => points,
                _ => return None,
            };
            points
                .split_whitespace()
                .map(|pair| {
                    let (x, y) = pair.split_once(',')?;
                    Some([x.trim().parse().ok()?, y.trim().parse().ok()?])
                })
                .collect::<Option<_>>()?
        }
        _ => return None,
    };
    (local.len() >= 3)
        .then(|| local.iter().map(|p| [at[0] + p[0] * grown[0], at[1] + p[1] * grown[1]]).collect())
}

/// `place` moved the least way that keeps a view `half` wide and high each side of it
/// inside the convex `corners`: projected onto each edge's limit in turn, a few times
/// round. Along an axis the view is wider than the outline, it is put at the outline's
/// middle.
fn confine(mut place: [f64; 2], half: [f64; 2], corners: &[[f64; 2]]) -> [f64; 2] {
    let area: f64 =
        corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
    let turn = if area >= 0.0 { 1.0 } else { -1.0 };
    let edges: Vec<([f64; 2], f64)> = corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .filter_map(|(a, b)| {
            // The outward normal of an anticlockwise edge is its direction turned clockwise.
            let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
            let long = (ex * ex + ey * ey).sqrt();
            (long > 1e-9).then(|| {
                let n = [turn * ey / long, -turn * ex / long];
                let limit = n[0] * a[0] + n[1] * a[1] - (half[0] * n[0].abs() + half[1] * n[1].abs());
                (n, limit)
            })
        })
        .collect();
    for _ in 0..8 {
        for (n, limit) in &edges {
            let over = n[0] * place[0] + n[1] * place[1] - limit;
            if over > 0.0 {
                place = [place[0] - n[0] * over, place[1] - n[1] * over];
            }
        }
    }
    for axis in 0..2 {
        let low = corners.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
        let high = corners.iter().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max);
        if 2.0 * half[axis] >= high - low {
            place[axis] = (low + high) / 2.0;
        }
    }
    place
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Schema;

    /// A 2D world with a runner at (0, 0), a camera at (0, 0) following it with `with`, and a
    /// level box 400 by 200 about (0, 0).
    fn world(with: &[(&str, Value)]) -> (World, Entity, Entity) {
        let mut world = World::new();
        world.declare(crate::Space::Two.transform()).unwrap();
        world.declare(crate::parent_schema()).unwrap();
        world.declare(super::super::follow_schema_2d()).unwrap();
        world.declare(Schema::new("Camera").field("zoom", Value::F32(1.0))).unwrap();
        world.declare(Schema::new("Tags").field("list", Value::Str(String::new()))).unwrap();
        world
            .declare(
                Schema::new("Collider")
                    .field("shape", Value::Str("box".to_owned()))
                    .field("w", Value::F32(16.0))
                    .field("h", Value::F32(16.0))
                    .field("points", Value::Str(String::new())),
            )
            .unwrap();
        let mut thing = |name: &str, parts: &[&str]| {
            let entity = world.spawn();
            world.name(entity, name).unwrap();
            for part in ["Transform"].iter().chain(parts) {
                let part = world.component(part).unwrap();
                world.insert(entity, part).unwrap();
            }
            entity
        };
        let runner = thing("runner", &[]);
        let camera = thing("camera", &["Follow", "Camera"]);
        let level = thing("level", &["Collider", "Tags"]);
        let follow = world.component("Follow").unwrap();
        world.set(camera, follow, "of", Value::Str("runner".to_owned())).unwrap();
        for (field, value) in with {
            world.set(camera, follow, field, value.clone()).unwrap();
        }
        let collider = world.component("Collider").unwrap();
        world.set(level, collider, "w", Value::F32(400.0)).unwrap();
        world.set(level, collider, "h", Value::F32(200.0)).unwrap();
        let tags = world.component("Tags").unwrap();
        world.set(level, tags, "list", Value::Str("framed, solid".to_owned())).unwrap();
        (world, runner, camera)
    }

    fn at(world: &World, entity: Entity) -> [f32; 2] {
        let transform = world.component("Transform").unwrap();
        ["x", "y"].map(|field| match world.get(entity, transform, field) {
            Ok(Value::F32(n)) => n,
            _ => f32::NAN,
        })
    }

    fn put(world: &mut World, entity: Entity, x: f32, y: f32) {
        let transform = world.component("Transform").unwrap();
        world.set(entity, transform, "x", Value::F32(x)).unwrap();
        world.set(entity, transform, "y", Value::F32(y)).unwrap();
    }

    fn step(world: &mut World) {
        let follow = world.component("Follow").unwrap();
        let followers: Vec<Entity> = world.entities(follow).collect();
        follow_2d(world, 1.0 / 60.0, follow, &followers, [320.0, 180.0]);
    }

    #[test]
    fn inside_the_dead_zone_the_camera_stays_and_past_it_follows_to_its_edge() {
        let (mut world, runner, camera) =
            world(&[("dead_w", Value::F32(40.0)), ("dead_h", Value::F32(20.0)), ("speed", Value::F32(0.0))]);
        put(&mut world, runner, 15.0, -8.0);
        step(&mut world);
        assert_eq!(at(&world, camera), [0.0, 0.0], "within 20 and 10 of the middle");
        put(&mut world, runner, 50.0, -30.0);
        step(&mut world);
        assert_eq!(at(&world, camera), [30.0, -20.0], "the runner at the dead zone's edge");
    }

    #[test]
    fn the_soft_zone_holds_the_point_and_speed_y_eases_up_and_down_apart() {
        let look = [("soft_w", Value::F32(100.0)), ("speed", Value::F32(6.0)), ("speed_y", Value::F32(0.6))];
        let (mut world, runner, camera) = world(&look);
        put(&mut world, runner, 200.0, 60.0);
        step(&mut world);
        let [x, y] = at(&world, camera);
        assert!((x - 150.0).abs() < 1e-3, "pulled to the soft zone's edge at once: {x}");
        assert!((y - 0.6).abs() < 1e-3, "a hundredth of the way up: {y}");
    }

    #[test]
    fn ahead_leads_the_frame_where_the_thing_runs() {
        let (mut world, runner, camera) = world(&[("ahead", Value::F32(0.5)), ("speed", Value::F32(0.0))]);
        for n in 0..10 {
            put(&mut world, runner, n as f32 * 2.0, 0.0);
            step(&mut world);
        }
        // Two units a sixtieth of a second is 120 a second: half a second on, 60 ahead.
        let [x, _] = at(&world, camera);
        assert!((x - 78.0).abs() < 1e-2, "{x}");
    }

    #[test]
    fn the_frame_is_held_inside_a_box_and_a_polygon() {
        let (mut world, runner, camera) =
            world(&[("within", Value::Str("level".to_owned())), ("speed", Value::F32(0.0))]);
        put(&mut world, runner, 500.0, -300.0);
        step(&mut world);
        // A 320 by 180 frame in a 400 by 200 box about the middle: at most 40 and 10 off.
        assert_eq!(at(&world, camera), [40.0, -10.0]);
        // A triangle: its slanted side pushes the frame in along its normal.
        let corners = [[-200.0, -100.0], [200.0, -100.0], [-200.0, 300.0]];
        let held = confine([150.0, 150.0], [10.0, 10.0], &corners);
        assert!(held[0] + held[1] <= 100.0 - 20.0 + 1e-6, "{held:?}");
        assert!(held[0] >= -190.0 && held[1] >= -90.0);
    }

    #[test]
    fn fit_zooms_to_keep_them_all_in_frame() {
        let look =
            [("tag", Value::Str("framed".to_owned())), ("fit", Value::F32(20.0)), ("speed", Value::F32(0.0))];
        let (mut world, runner, camera) = world(&look);
        put(&mut world, runner, 600.0, 0.0);
        step(&mut world);
        // From the level at 0 to the runner at 600: the middle, and 640 wide in 320.
        assert_eq!(at(&world, camera), [300.0, 0.0]);
        let zoom = world.get(camera, world.component("Camera").unwrap(), "zoom").unwrap();
        assert_eq!(zoom, Value::F32(0.5));
    }
}
