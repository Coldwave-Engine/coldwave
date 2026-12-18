//! `frame.at` and `frame.in` in a 3D game: the things a ray through a pixel meets, the
//! nearest first, and the things whose boxes, as the camera projects them, touch a box
//! of the frame. A thing is met by its collider as the physics holds it (a box, a
//! sphere, a capsule or a cylinder), else by the box around its model; a thing with
//! neither is not met. The ray is the one the frame's own matrix (frame.view's
//! `view_projection`) puts through the pixel's middle. Sums, quotients and square roots
//! of 64 bits only, so the answer is the same on every machine; nothing is drawn or
//! written.

use frost_core::Entity;
use serde_json::{json, Value};

use super::id;
use crate::session::Session;

type V3 = [f64; 3];
/// The part of a ray inside something: where it goes in and where it comes out, as
/// multiples of its direction.
type Span = Option<(f64, f64)>;

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Where three planes meet, each `[a, b, c, d]` with `ax + by + cz + d = 0`.
fn meet(planes: [[f64; 4]; 3]) -> Option<V3> {
    let [a, b, c] = planes.map(|plane| [plane[0], plane[1], plane[2]]);
    let (bc, ca, ab) = (cross(b, c), cross(c, a), cross(a, b));
    let det = dot(a, bc);
    (det != 0.0).then(|| {
        [0, 1, 2].map(|k| -(planes[0][3] * bc[k] + planes[1][3] * ca[k] + planes[2][3] * ab[k]) / det)
    })
}

/// A ray between two planes across each of its axes.
fn slab(from: &[f64], along: &[f64], low: &[f64], high: &[f64]) -> Span {
    let mut span = (f64::NEG_INFINITY, f64::INFINITY);
    for k in 0..from.len() {
        if along[k] == 0.0 {
            if from[k] < low[k] || from[k] > high[k] {
                return None;
            }
            continue;
        }
        let (a, b) = ((low[k] - from[k]) / along[k], (high[k] - from[k]) / along[k]);
        span = (span.0.max(a.min(b)), span.1.min(a.max(b)));
    }
    (span.0 <= span.1).then_some(span)
}

/// A ray in a ball about the origin, or with two axes a circle.
fn ball(from: &[f64], along: &[f64], radius: f64) -> Span {
    let sum = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let (a, b, c) = (sum(along, along), sum(from, along), sum(from, from) - radius * radius);
    if a == 0.0 {
        return (c <= 0.0).then_some((f64::NEG_INFINITY, f64::INFINITY));
    }
    let under = b * b - a * c;
    (under >= 0.0).then(|| ((-b - under.sqrt()) / a, (-b + under.sqrt()) / a))
}

/// What a ray is in when it is in both.
fn both(a: Span, b: Span) -> Span {
    let (a, b) = (a?, b?);
    let span = (a.0.max(b.0), a.1.min(b.1));
    (span.0 <= span.1).then_some(span)
}

/// From where a ray goes into either to where it leaves the last: parts of one convex
/// shape.
fn either(a: Span, b: Span) -> Span {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
        (a, b) => a.or(b),
    }
}

/// What stands in a thing's own frame, along its y. Only the physics makes the round ones.
#[derive(Clone, Copy)]
#[cfg_attr(not(feature = "physics3d"), allow(dead_code))]
enum Form {
    /// The box from `low` to `high`.
    Box,
    /// A ball by its radius.
    Sphere(f64),
    /// A capsule by its radius and half the length of its straight middle.
    Capsule(f64, f64),
    /// A cylinder by its radius and half its height.
    Cylinder(f64, f64),
}

/// A thing a ray can meet: its own frame in the world, and what stands in it.
struct Thing {
    entity: Entity,
    /// The component it is met by.
    kind: &'static str,
    /// Its frame's origin and three axes, in the world.
    at: V3,
    axes: [V3; 3],
    form: Form,
    /// The box around it in its own frame.
    low: V3,
    high: V3,
}

impl Thing {
    /// A direction of the world along the thing's own axes; None for a frame squashed flat.
    fn own(&self, v: V3) -> Option<V3> {
        let [a, b, c] = self.axes;
        let det = dot(a, cross(b, c));
        (det != 0.0).then(|| [dot(cross(b, c), v), dot(cross(c, a), v), dot(cross(a, b), v)].map(|n| n / det))
    }

    /// The part of the ray that is inside the thing.
    fn span(&self, from: V3, along: V3) -> Span {
        let from = self.own([0, 1, 2].map(|k| from[k] - self.at[k]))?;
        let along = self.own(along)?;
        let round = |radius: f64, half: f64| {
            let circle = ball(&[from[0], from[2]], &[along[0], along[2]], radius);
            both(circle, slab(&from[1..2], &along[1..2], &[-half], &[half]))
        };
        match self.form {
            Form::Box => slab(&from, &along, &self.low, &self.high),
            Form::Sphere(radius) => ball(&from, &along, radius),
            Form::Cylinder(radius, half) => round(radius, half),
            Form::Capsule(radius, half) => {
                let end = |y: f64| ball(&[from[0], from[1] - y, from[2]], &along, radius);
                either(either(round(radius, half), end(half)), end(-half))
            }
        }
    }

    /// The box around the thing as the picture shows it, in pixels (left, top, right,
    /// bottom), and how far in front of the camera its nearest part is. Only what is
    /// between the camera's near plane and its far one counts; None when nothing is.
    fn shown(&self, seen: &Seen) -> Option<([f64; 4], f64)> {
        let corner = |at: usize| {
            let own = [0, 1, 2].map(|k| if at & (1 << k) == 0 { self.low[k] } else { self.high[k] });
            seen.clip(
                [0, 1, 2]
                    .map(|k| self.at[k] + (0..3).map(|axis| self.axes[axis][k] * own[axis]).sum::<f64>()),
            )
        };
        let mut around = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        let mut nearest = f64::INFINITY;
        // Each of the box's twelve edges, cut where it leaves the part of the world drawn.
        for (from, bit) in (0..8).flat_map(|from| [1, 2, 4].map(|bit| (from, bit))) {
            if from & bit != 0 {
                continue;
            }
            let (a, b) = (corner(from), corner(from | bit));
            let (mut first, mut last) = (0.0_f64, 1.0_f64);
            for inside in [|c: &[f64; 4]| c[3] - c[2], |c: &[f64; 4]| c[2]] {
                let (a, b) = (inside(&a), inside(&b));
                if a < 0.0 && b < 0.0 {
                    (first, last) = (1.0, 0.0);
                } else if a < 0.0 {
                    first = first.max(a / (a - b));
                } else if b < 0.0 {
                    last = last.min(a / (a - b));
                }
            }
            if first > last {
                continue;
            }
            for part in [first, last] {
                let c = [0, 1, 2, 3].map(|k| a[k] + (b[k] - a[k]) * part);
                if c[3] > 0.0 {
                    let (x, y) = seen.pixel(&c);
                    around = [around[0].min(x), around[1].min(y), around[2].max(x), around[3].max(y)];
                    // With no perspective w is 1 everywhere, and depth says how near.
                    nearest = nearest.min(if seen.flat() { -c[2] } else { c[3] });
                }
            }
        }
        (around[0] <= around[2]).then_some((around, nearest))
    }
}

/// How the frame sees the world: the rows of its matrix to clip space, its size, and
/// where it is seen from.
struct Seen {
    rows: [[f64; 4]; 4],
    size: (f64, f64),
    from: V3,
}

impl Seen {
    fn clip(&self, point: V3) -> [f64; 4] {
        self.rows.map(|row| row[0] * point[0] + row[1] * point[1] + row[2] * point[2] + row[3])
    }

    /// Where a point of clip space in front of the camera is in the picture, in pixels.
    fn pixel(&self, clip: &[f64; 4]) -> (f64, f64) {
        ((clip[0] / clip[3] + 1.0) / 2.0 * self.size.0, (1.0 - clip[1] / clip[3]) / 2.0 * self.size.1)
    }

    /// The ray through the middle of a pixel: where it leaves the camera's near plane,
    /// and its direction, one long.
    fn ray(&self, (x, y): (u32, u32)) -> Option<(V3, V3)> {
        let [across, up, depth, away] = self.rows;
        let (x, y) =
            ((f64::from(x) + 0.5) / self.size.0 * 2.0 - 1.0, 1.0 - (f64::from(y) + 0.5) / self.size.1 * 2.0);
        // Every point drawn at the pixel is on two planes; the ray is where they cross.
        let column = [0, 1, 2, 3].map(|k| across[k] - x * away[k]);
        let row = [0, 1, 2, 3].map(|k| up[k] - y * away[k]);
        let near = [0, 1, 2, 3].map(|k| away[k] - depth[k]);
        let from = meet([column, row, near])?;
        let along = cross([column[0], column[1], column[2]], [row[0], row[1], row[2]]);
        // Away from the camera: the way clip space's w grows, or with no perspective the
        // way its depth, which is reversed, falls.
        let forward = match self.flat() {
            true => -dot(along, [depth[0], depth[1], depth[2]]),
            false => dot(along, [away[0], away[1], away[2]]),
        };
        let long = dot(along, along).sqrt() * forward.signum();
        (forward != 0.0 && long.is_finite()).then(|| (from, along.map(|n| n / long)))
    }

    /// Whether the picture has no perspective: every ray through it runs the same way.
    fn flat(&self) -> bool {
        self.rows[3][..3] == [0.0; 3]
    }

    /// How far from the camera a point on the ray `along` is: from the one point with no
    /// place in the picture, or with no perspective from the plane the eye is in, along
    /// the way it looks, so a thing is as far whatever its place in the picture.
    fn distance(&self, point: V3, along: V3) -> Option<f64> {
        if self.flat() {
            return Some(dot([0, 1, 2].map(|k| point[k] - self.from[k]), along));
        }
        let eye = meet([self.rows[0], self.rows[1], self.rows[3]])?;
        let away = [0, 1, 2].map(|k| point[k] - eye[k]);
        Some(dot(away, away).sqrt())
    }
}

/// The frame's view and every thing in the game a ray can meet, in slot order; None in
/// a 2D game, and in a program that draws nothing.
fn things(session: &mut Session) -> Option<(Seen, Vec<Thing>)> {
    #[cfg(feature = "render")]
    {
        let game = &mut session.game;
        let solids = game.painter.solids(&game.world)?;
        let (width, height) = game.painter.frame();
        let m = solids.clip.map(f64::from);
        let seen = Seen {
            rows: [0, 1, 2, 3].map(|row| [m[row], m[4 + row], m[8 + row], m[12 + row]]),
            size: (f64::from(width), f64::from(height)),
            from: solids.eye.map(f64::from),
        };
        let mut things: Vec<Thing> = Vec::new();
        #[cfg(feature = "physics3d")]
        for shape in game.physics.shapes3d() {
            // A collider made from a model is met as its thing's mesh is, below: its model's
            // box, which a box about the body's middle is not.
            if matches!(shape.shape, "mesh" | "hull") {
                continue;
            }
            let [x, y, z] = shape.size.map(|side| f64::from(side) / 2.0);
            let form = match shape.shape {
                "sphere" => Form::Sphere(x),
                "capsule" => Form::Capsule(x, y - x),
                "cylinder" => Form::Cylinder(x, y),
                _ => Form::Box,
            };
            let turn = frost_core::quat::unit(shape.turn.map(f64::from));
            let axis = |axis: V3| frost_core::quat::rotate(turn, axis);
            things.push(Thing {
                entity: shape.entity,
                kind: "Collider",
                at: shape.at.map(f64::from),
                axes: [axis([1.0, 0.0, 0.0]), axis([0.0, 1.0, 0.0]), axis([0.0, 0.0, 1.0])],
                form,
                low: [-x, -y, -z],
                high: [x, y, z],
            });
        }
        // A thing is met once, by its collider when it has one, else by its first mesh: a
        // set of those taken, not a search of the list, in a city of 80,000 meshes.
        let mut taken: std::collections::HashSet<Entity> = things.iter().map(|thing| thing.entity).collect();
        for solid in solids.meshes {
            if !taken.insert(solid.entity) {
                continue;
            }
            let column = |k: usize| [0, 1, 2].map(|row| f64::from(solid.rows[row][k]));
            things.push(Thing {
                entity: solid.entity,
                kind: "Mesh",
                at: column(3),
                axes: [column(0), column(1), column(2)],
                form: Form::Box,
                low: solid.low.map(f64::from),
                high: solid.high.map(f64::from),
            });
        }
        things.sort_by_key(|thing| thing.entity.index());
        Some((seen, things))
    }
    #[cfg(not(feature = "render"))]
    {
        let _ = session;
        None
    }
}

/// Three places: a thousandth of a pixel or of a unit of the world.
fn places(number: f64) -> f64 {
    (number * 1000.0).round() / 1000.0
}

/// A hit as a client reads it: every key a 2D hit has, and `projected`.
fn hit(
    session: &Session,
    seen: &Seen,
    thing: &Thing,
    [left, top, right, bottom]: [f64; 4],
    at: bool,
) -> Value {
    let world = session.world();
    let mesh = world.component("Mesh").filter(|mesh| world.has(thing.entity, *mesh));
    let material =
        mesh.and_then(|mesh| world.get(thing.entity, mesh, "material").ok()).and_then(|name| match name {
            frost_core::Value::Str(name) if !name.is_empty() => Some(name),
            _ => None,
        });
    let steps = &session.game.painter.compiled().steps;
    let meshes = steps.iter().find(|step| step.work == frost_gfx::graph::Work::Meshes);
    let (wide, tall) = (right.min(seen.size.0) - left.max(0.0), bottom.min(seen.size.1) - top.max(0.0));
    let frame = seen.size.0 * seen.size.1;
    let fills = if frame > 0.0 { (wide.max(0.0) * tall.max(0.0) / frame).min(1.0) } else { 0.0 };
    json!({
        "entity": id(thing.entity),
        "name": world.name_of(thing.entity),
        "kind": thing.kind,
        "tile": null,
        "node": false,
        "layer": 0,
        "alpha": 255,
        "coverage": at.then_some(255),
        "added": false,
        "box": {"x": places(left), "y": places(top), "w": places(right - left), "h": places(bottom - top)},
        "turned": null,
        "fills": places(fills),
        "pass": mesh.and(meshes).map(|step| step.name.as_str()),
        "material": material,
        "projected": true,
    })
}

/// The part of its model a thing with a `Mesh` is met at by the ray: which of the model's
/// parts as they are drawn, the mesh and primitive of its file the triangle came from,
/// its material's name there, and where and how far; None when the ray meets no triangle
/// of it between the camera's near plane and its far one.
fn part(session: &Session, seen: &Seen, thing: &Thing, from: V3, along: V3) -> Option<Value> {
    #[cfg(feature = "render")]
    {
        let world = session.world();
        let mesh = world.component("Mesh").filter(|mesh| world.has(thing.entity, *mesh))?;
        let frost_core::Value::Str(file) = world.get(thing.entity, mesh, "file").ok()? else { return None };
        let own = thing.own([0, 1, 2].map(|k| from[k] - thing.at[k]))?;
        let met = session.game.painter.part_met(&file, own, thing.own(along)?)?;
        let point = [0, 1, 2].map(|k| from[k] + along[k] * met.along);
        let distance = seen.distance(point, along).filter(|_| seen.clip(point)[2] >= 0.0)?;
        Some(json!({
            "index": met.part,
            "mesh": met.mesh,
            "primitive": met.primitive,
            "material": met.material,
            "point": point.map(places),
            "distance": places(distance),
        }))
    }
    #[cfg(not(feature = "render"))]
    {
        let _ = (session, seen, thing, from, along);
        None
    }
}

/// What a 3D game draws at `pixel`: of every thing with a `Mesh`, the triangle the ray
/// through the pixel's middle meets first past the near plane and before the far one, as
/// the thing is drawn (its matrix, and its pose's shapes), whatever colliders the game
/// has; with its part, mesh, primitive, triangle and material. Null where no mesh is, and
/// in a 2D game. The device's own rules decide a pixel on a triangle's very edge, and a
/// masked material's cut-outs are not looked at (`masked` says so).
pub(crate) fn drawn(session: &mut Session, pixel: (u32, u32)) -> Result<Value, crate::RemoteError> {
    #[cfg(feature = "render")]
    {
        let Some((seen, _)) = things(session) else { return Ok(Value::Null) };
        let Some((from, along)) = seen.ray(pixel) else { return Ok(Value::Null) };
        let mut lit = None;
        let game = &mut session.game;
        let Some(solids) = game.painter.solids(&game.world) else { return Ok(Value::Null) };
        let world = &game.world;
        let files = world
            .component("Mesh")
            .and_then(|mesh| world.column_str(mesh, "file").map(|files| (mesh, files)));
        let Some((mesh, files)) = files else { return Ok(Value::Null) };
        let mut nearest: Option<(f64, &frost_render::Solid)> = None;
        let mut best = None;
        for solid in &solids.meshes {
            let column = |k: usize| [0, 1, 2].map(|row| f64::from(solid.rows[row][k]));
            let thing = Thing {
                entity: solid.entity,
                kind: "Mesh",
                at: column(3),
                axes: [column(0), column(1), column(2)],
                form: Form::Box,
                low: solid.low.map(f64::from),
                high: solid.high.map(f64::from),
            };
            // A thing whose box the ray misses, or meets behind what is nearer, has no triangle met.
            let Some((enters, leaves)) = thing.span(from, along) else { continue };
            if leaves < 0.0 || nearest.is_some_and(|(known, _)| enters > known) {
                continue;
            }
            let (Some(own), Some(own_along)) =
                (thing.own([0, 1, 2].map(|k| from[k] - thing.at[k])), thing.own(along))
            else {
                continue;
            };
            let Some(row) = world.row(solid.entity, mesh) else { continue };
            // The level of detail drawn at this pixel: in a band, the one its screen door keeps.
            let (model, lod) = game.painter.level_at(solid.entity, pixel).unwrap_or((solid.model, 0));
            let Some(drawn) = game.painter.renderer_model_called(model) else { continue };
            let Some(met) = game.painter.met_drawn(drawn, &files[row], own, own_along) else { continue };
            let point = [0, 1, 2].map(|k| from[k] + along[k] * met.along);
            if seen.clip(point)[2] < 0.0 || nearest.is_some_and(|(known, _)| met.along >= known) {
                continue;
            }
            let Some(distance) = seen.distance(point, along) else { continue };
            nearest = Some((met.along, solid));
            lit = Some(super::light::Met {
                entity: solid.entity,
                drawn: drawn.to_owned(),
                part: met.part,
                corners: met.corners,
                weights: met.weights,
                rows: solid.rows,
                point,
            });
            best = Some(json!({
                "entity": id(solid.entity),
                "name": world.name_of(solid.entity),
                "part": met.part,
                "mesh": met.mesh,
                "primitive": met.primitive,
                "triangle": met.triangle,
                "material": met.material,
                "masked": met.masked,
                "lod": lod,
                "point": point.map(places),
                "distance": places(distance),
            }));
        }
        let (Some(mut best), Some(lit)) = (best, lit) else { return Ok(Value::Null) };
        // How much of its light each light gives, as the lit pass works it out.
        if let Some(Value::Object(said)) = super::light::light(session, &lit)? {
            best.as_object_mut().expect("a record").extend(said);
        }
        Ok(best)
    }
    #[cfg(not(feature = "render"))]
    {
        let _ = (session, pixel);
        Ok(Value::Null)
    }
}

/// Puts a 3D game's hits among the 2D ones, which are in front first: behind what the
/// layers draw over the meshes, in front of what a pass before the meshes' draws.
pub(crate) fn among(session: &Session, flat: Vec<Value>, solid: Vec<Value>) -> Vec<Value> {
    let steps = &session.game.painter.compiled().steps;
    let at = |name: &Value| steps.iter().position(|step| Some(step.name.as_str()) == name.as_str());
    let meshes = steps.iter().position(|step| step.work == frost_gfx::graph::Work::Meshes);
    let under = |hit: &Value| at(&hit["pass"]).zip(meshes).is_some_and(|(pass, meshes)| pass < meshes);
    let (behind, over): (Vec<Value>, Vec<Value>) = flat.into_iter().partition(under);
    over.into_iter().chain(solid).chain(behind).collect()
}

/// `flat`, what frame.at found drawn at `pixel` in 2D, with what a 3D game has there:
/// every thing the ray through the pixel meets past the camera's near plane and before
/// its far one, the nearest first, each with the point where it is met and how far that
/// is from the camera. A thing the ray starts inside is not met. A 2D game's hits are
/// returned as they came.
pub(crate) fn met(session: &mut Session, pixel: (u32, u32), flat: Vec<Value>) -> Vec<Value> {
    let Some((seen, things)) = things(session) else { return flat };
    let Some((from, along)) = seen.ray(pixel) else { return flat };
    let mut found = Vec::new();
    for thing in &things {
        let Some((enters, _)) = thing.span(from, along).filter(|(enters, _)| *enters >= 0.0) else {
            continue;
        };
        let point = [0, 1, 2].map(|k| from[k] + along[k] * enters);
        // Past the far plane nothing is drawn.
        let Some((around, _)) = thing.shown(&seen).filter(|_| seen.clip(point)[2] >= 0.0) else { continue };
        let Some(distance) = seen.distance(point, along) else { return flat };
        found.push((distance, point, thing, around));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.entity.index().cmp(&b.2.entity.index())));
    let solid = found.into_iter().map(|(distance, point, thing, around)| {
        let mut hit = hit(session, &seen, thing, around, true);
        hit["point"] = json!(point.map(places));
        hit["distance"] = json!(places(distance));
        hit["part"] =
            json!((thing.kind == "Mesh").then(|| part(session, &seen, thing, from, along)).flatten());
        hit
    });
    let solid = solid.collect();
    among(session, flat, solid)
}

/// `flat`, what frame.in found drawn in a box of the frame in 2D (`[x, y, w, h]` in
/// pixels), with what a 3D game has there: every thing whose box, as the camera projects
/// what of it is in front, touches the box asked, the nearest first; of the things `of`
/// alone when it names them.
pub(crate) fn inside(
    session: &mut Session,
    [x, y, w, h]: [u32; 4],
    flat: Vec<Value>,
    of: Option<&[frost_core::Entity]>,
) -> Vec<Value> {
    let Some((seen, mut things)) = things(session) else { return flat };
    if let Some(of) = of {
        things.retain(|thing| of.contains(&thing.entity));
    }
    let (left, top) = (f64::from(x), f64::from(y));
    let (right, bottom) = (left + f64::from(w), top + f64::from(h));
    let mut found = Vec::new();
    for thing in &things {
        let Some((around, nearest)) = thing.shown(&seen) else { continue };
        if around[0] < right && around[2] > left && around[1] < bottom && around[3] > top {
            found.push((nearest, thing, around));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.entity.index().cmp(&b.1.entity.index())));
    let solid =
        found.into_iter().map(|(_, thing, around)| hit(session, &seen, thing, around, false)).collect();
    among(session, flat, solid)
}
