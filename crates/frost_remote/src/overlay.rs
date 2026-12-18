//! The physics drawn over a captured frame: every collider's outline, every joint and
//! every point of contact, from exactly what `physics.read` answers. It is the picture
//! an editor's own overlay can be held against.
//!
//! Drawn on the pixels after the graphics device has made them, one pixel wide and
//! with no smoothing, so it is the same on every machine.
//! A point is drawn on the pixel its place rounds to, so a line along the top of a box is
//! on the box's top row of pixels and one along its right side is one pixel outside it.
//!
//! A 3D game's colliders are drawn as the lines that show each shape (`draw3d`, from
//! `frost_physics::Wires3d`), through the matrix the picture's meshes were drawn with: over
//! everything, with nothing hidden behind what stands in front.
//!
//! | Colour | Is |
//! | --- | --- |
//! | grey `8b93a7` | a static collider |
//! | blue `29adff` | a kinematic body |
//! | green `00e436` | a dynamic body |
//! | yellow `ffec27` | a mover |
//! | pink `ff77a8` | a sensor |
//! | orange `ffa300` | a one-way platform |
//! | white `ffffff` | a joint: a line between the two points it holds, a square on each |
//! | red `ff004d` | a contact: a dot, and a line of 6 pixels along its direction |

use frost_core::World;
use frost_physics::{Contact, Joint, Shape};

const JOINT: [u8; 3] = [0xff, 0xff, 0xff];
const CONTACT: [u8; 3] = [0xff, 0x00, 0x4d];

/// A collider's colour, by the table above.
fn colour(sensor: bool, one_way: bool, body: &str) -> [u8; 3] {
    match (sensor, one_way, body) {
        (true, ..) => [0xff, 0x77, 0xa8],
        (_, true, _) => [0xff, 0xa3, 0x00],
        (.., "kinematic") => [0x29, 0xad, 0xff],
        (.., "dynamic") => [0x00, 0xe4, 0x36],
        (.., "mover") => [0xff, 0xec, 0x27],
        _ => [0x8b, 0x93, 0xa7],
    }
}

/// A captured frame, top row first, and how the world lies on it.
struct Canvas<'p> {
    rgba: &'p mut [u8],
    size: (i32, i32),
    /// The point of the world at the middle of the frame, and pixels to a unit.
    eye: (f32, f32),
    zoom: f32,
}

impl Canvas<'_> {
    /// Where a point of the world is on the frame, in pixels from its top left.
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        ((x - self.eye.0) * self.zoom + w / 2.0, h / 2.0 - (y - self.eye.1) * self.zoom)
    }

    fn dot(&mut self, x: i32, y: i32, colour: [u8; 3]) {
        if (0..self.size.0).contains(&x) && (0..self.size.1).contains(&y) {
            let at = (y * self.size.0 + x) as usize * 4;
            self.rgba[at..at + 3].copy_from_slice(&colour);
            self.rgba[at + 3] = 0xff;
        }
    }

    /// A line between two points of the frame, by whole steps along its longer side.
    fn line(&mut self, from: (f32, f32), to: (f32, f32), colour: [u8; 3]) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        // A frame is a few thousand pixels at most; a body thrown far out of the world
        // is not walked to.
        let steps = dx.abs().max(dy.abs()).round().min(8192.0);
        if !steps.is_finite() {
            return;
        }
        for step in 0..=steps as i32 {
            let along = if steps > 0.0 { step as f32 / steps } else { 0.0 };
            self.dot((from.0 + dx * along).round() as i32, (from.1 + dy * along).round() as i32, colour);
        }
    }

    /// A circle, by the midpoint rule on whole pixels.
    fn circle(&mut self, centre: (f32, f32), radius: f32, colour: [u8; 3]) {
        if !(centre.0.is_finite() && centre.1.is_finite() && radius.is_finite()) || radius > 8192.0 {
            return;
        }
        let (cx, cy, radius) = (centre.0.round() as i32, centre.1.round() as i32, radius.round() as i32);
        let (mut x, mut y, mut error) = (radius, 0, 1 - radius);
        while x >= y {
            for (px, py) in [(x, y), (y, x), (-x, y), (-y, x), (x, -y), (y, -x), (-x, -y), (-y, -x)] {
                self.dot(cx + px, cy + py, colour);
            }
            y += 1;
            error += if error < 0 {
                2 * y + 1
            } else {
                x -= 1;
                2 * (y - x) + 1
            };
        }
    }

    /// A filled square of `2 * half + 1` pixels a side.
    fn square(&mut self, centre: (f32, f32), half: i32, colour: [u8; 3]) {
        if !(centre.0.is_finite() && centre.1.is_finite()) {
            return;
        }
        let (cx, cy) = (centre.0.round() as i32, centre.1.round() as i32);
        for y in -half..=half {
            for x in -half..=half {
                self.dot(cx + x, cy + y, colour);
            }
        }
    }

    fn shape(&mut self, shape: &Shape) {
        let colour = colour(shape.sensor, shape.one_way, shape.body);
        let points: Vec<(f32, f32)> = shape.points.iter().map(|point| self.at(*point)).collect();
        let radius = shape.radius * self.zoom;
        match (points.as_slice(), radius > 0.0) {
            ([centre], true) => self.circle(*centre, radius, colour),
            ([a, b], true) => {
                // A capsule: a circle at each end, and its two sides between them.
                self.circle(*a, radius, colour);
                self.circle(*b, radius, colour);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let long = (dx * dx + dy * dy).sqrt();
                if long > 0.0 {
                    let side = (-dy / long * radius, dx / long * radius);
                    self.line((a.0 + side.0, a.1 + side.1), (b.0 + side.0, b.1 + side.1), colour);
                    self.line((a.0 - side.0, a.1 - side.1), (b.0 - side.0, b.1 - side.1), colour);
                }
            }
            (points, _) => {
                for pair in points.windows(2) {
                    self.line(pair[0], pair[1], colour);
                }
                if let (true, [first, .., last]) = (shape.closed, points) {
                    self.line(*last, *first, colour);
                }
            }
        }
    }
}

/// Draws the shapes, then the joints, then the contacts over `rgba`, a picture of `size`
/// pixels that shows the world as its `Camera` has it (or from 0, 0 at the bottom left
/// with no camera): the game's frame of `frame` units in its middle, as large as fits, so
/// one pixel to a unit at a zoom of 1 in a picture the frame's own size.
pub(crate) fn draw(
    world: &World,
    rgba: &mut [u8],
    (size, frame): ((u32, u32), (u32, u32)),
    shapes: &[Shape],
    joints: &[Joint],
    contacts: &[Contact],
) {
    let (w, h) = (size.0 as f32, size.1 as f32);
    // A picture of another size than the frame (`frost run --size`) shows it that much larger.
    let fits = (w / frame.0.max(1) as f32).min(h / frame.1.max(1) as f32);
    let (size, eye) = ((size.0 as i32, size.1 as i32), (frame.0 as f32 / 2.0, frame.1 as f32 / 2.0));
    let mut canvas = Canvas { rgba, size, eye, zoom: fits };
    // The renderer's rule: the camera in the lowest slot that has a place.
    let camera = world.component("Camera").zip(world.component("Transform"));
    if let Some((camera, transform)) = camera {
        let seen = world.entities(camera).filter(|entity| world.has(*entity, transform));
        if let Some(entity) = seen.min_by_key(|entity| entity.index()) {
            let number = |component, field| match world.get(entity, component, field) {
                Ok(frost_core::Value::F32(number)) => number,
                _ => 0.0,
            };
            let zoom = number(camera, "zoom");
            // Where the renderer looks from: under a placed parent, where the parents put it.
            canvas.eye =
                world.place(entity).map_or((number(transform, "x"), number(transform, "y")), |place| {
                    (place.at[0] as f32, place.at[1] as f32)
                });
            canvas.zoom = fits * if zoom > 0.0 { zoom } else { 1.0 };
        }
    }
    for shape in shapes {
        canvas.shape(shape);
    }
    for joint in joints {
        let (a, b) = (canvas.at(joint.a), canvas.at(joint.b));
        canvas.line(a, b, JOINT);
        canvas.square(a, 1, JOINT);
        canvas.square(b, 1, JOINT);
    }
    for contact in contacts {
        let at = canvas.at((contact.x, contact.y));
        canvas.line(at, (at.0 + contact.nx * 6.0, at.1 - contact.ny * 6.0), CONTACT);
        canvas.square(at, 1, CONTACT);
    }
}
/// The part of the line from `a` to `b` that lies in a picture `w` by `h`, a little past
/// its edges; none when it passes the picture by.
#[cfg(feature = "physics3d")]
fn within(a: (f32, f32), b: (f32, f32), (w, h): (f32, f32)) -> Option<((f32, f32), (f32, f32))> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    // Liang and Barsky's rule: each edge cuts the stretch of the line that is inside it.
    for (step, room) in [(-dx, a.0 + 1.0), (dx, w - a.0), (-dy, a.1 + 1.0), (dy, h - a.1)] {
        if step == 0.0 {
            if room < 0.0 {
                return None;
            }
        } else if step < 0.0 {
            from = from.max(room / step);
        } else {
            to = to.min(room / step);
        }
    }
    (from <= to && from.is_finite() && to.is_finite())
        .then_some(((a.0 + dx * from, a.1 + dy * from), (a.0 + dx * to, a.1 + dy * to)))
}

/// Draws the lines of each of a 3D game's colliders over `rgba`, a picture of `size`
/// pixels whose meshes were drawn through `clip` (world to clip, column-major): a line
/// that goes behind the eye is cut where it does.
#[cfg(feature = "physics3d")]
pub(crate) fn draw3d(rgba: &mut [u8], size: (u32, u32), clip: &[f32; 16], wires: &[frost_physics::Wires3d]) {
    /// How far ahead of the eye a line is cut, in the clip's own depth.
    const AHEAD: f32 = 1e-4;
    let (w, h) = (size.0 as f32, size.1 as f32);
    let mut canvas = Canvas { rgba, size: (size.0 as i32, size.1 as i32), eye: (0.0, 0.0), zoom: 1.0 };
    // A point's x and y before the divide, and its depth.
    let seen = |p: [f32; 3]| {
        [0, 1, 3].map(|r| clip[r] * p[0] + clip[4 + r] * p[1] + clip[8 + r] * p[2] + clip[12 + r])
    };
    let cut = |p: [f32; 3], q: [f32; 3]| match p[2] >= AHEAD {
        true => p,
        false => [0, 1, 2].map(|n| p[n] + (q[n] - p[n]) * (AHEAD - p[2]) / (q[2] - p[2])),
    };
    let pixel = |p: [f32; 3]| ((p[0] / p[2] + 1.0) * 0.5 * w, (1.0 - p[1] / p[2]) * 0.5 * h);
    for wire in wires {
        let colour = colour(wire.sensor, false, wire.body);
        for [from, to] in &wire.lines {
            let (a, b) = (seen(*from), seen(*to));
            if a[2] < AHEAD && b[2] < AHEAD {
                continue;
            }
            if let Some((from, to)) = within(pixel(cut(a, b)), pixel(cut(b, a)), (w, h)) {
                canvas.line(from, to, colour);
            }
        }
    }
}
