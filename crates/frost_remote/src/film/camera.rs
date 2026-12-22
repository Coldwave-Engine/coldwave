//! A camera at a moment: where it is and how it looks, from its keys, its `follow` or its
//! `orbit`, as the `Eye` (3D) or the rectangle of the world (2D) a picture is drawn
//! through. A camera is a function of two clocks: `p`, the run's position in steps (where
//! the things are), and `c`, the camera's own (its keys' steps and an orbit's angle),
//! which goes on while a cut holds the run.

use std::collections::HashMap;

use frost_core::quat::{self, Quat};

use super::track::{Camera, Key, Point};

/// A thing's place and turn at each step of the run, None where it is not alive.
type Path = Vec<Option<([f64; 3], Quat)>>;

/// Where each thing a camera file names is at every step of the run: what the plan played
/// (`plan.rs`), so a camera can look ahead of the run and smooth over all of it.
#[derive(Clone, Debug, Default)]
pub struct Paths {
    pub(super) things: HashMap<String, Path>,
}

impl Paths {
    /// The thing `name`'s place and turn at the run's position `p`, between its steps; the
    /// nearest step it lives at when it is gone at one of the two.
    pub fn place(&self, name: &str, p: f64) -> Option<([f64; 3], Quat)> {
        let path = self.things.get(name)?;
        let last = path.len().checked_sub(1)?;
        let p = p.clamp(0.0, last as f64);
        let (below, t) = (p.floor() as usize, p - p.floor());
        let above = (below + 1).min(last);
        match (path[below], path[above]) {
            (Some((a, turn_a)), Some((b, turn_b))) => Some((lerp3(a, b, t), quat::slerp(turn_a, turn_b, t))),
            (Some(one), None) | (None, Some(one)) => Some(one),
            (None, None) => None,
        }
    }

    /// The steps the thing `name` lives at, first and last: None when it never does.
    pub fn alive(&self, name: &str) -> Option<(u64, u64)> {
        let path = self.things.get(name)?;
        let first = path.iter().position(Option::is_some)?;
        let last = path.iter().rposition(Option::is_some)?;
        Some((first as u64, last as u64))
    }
}

/// What a picture of the film is drawn through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shot {
    /// The game's own camera, and all the game draws over it.
    Game,
    /// A 3D eye, as `frost_render::Eye` takes it.
    #[allow(missing_docs)]
    Eye {
        at: [f64; 3],
        turn: Quat,
        fov: Option<f32>,
        ortho: Option<f32>,
        near: Option<f32>,
        far: Option<f32>,
    },
    /// A 2D game's rectangle of the world: `[left, bottom, right, top]`.
    View([f32; 4]),
}

/// What a 2D camera needs of the game: how tall the game's own view is, in world units.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    /// The picture's width over its height.
    pub aspect: f64,
    /// Some: the game is 2D, and its frame shows this many units from bottom to top.
    pub flat: Option<f64>,
}

/// The camera at run position `p` and camera clock `c`, both in steps.
pub fn shot(camera: &Camera, paths: &Paths, p: f64, c: f64, lens: Lens) -> Shot {
    if camera.game {
        return Shot::Game;
    }
    let point = |point: &Point| resolve(point, paths, p);
    let (mut at, mut look, mut turn, mut fov, mut ortho, mut roll) = (
        camera.at.as_ref().map(point),
        camera.look.as_ref().map(point),
        None,
        camera.fov,
        camera.ortho,
        camera.roll,
    );
    if let Some(follow) = &camera.follow {
        at = Some(followed(follow, paths, p, lens.flat.is_some()));
        if look.is_none() {
            look = paths.place(&follow.of, p).map(|(at, _)| [at[0], at[1] + follow.up * 0.5, at[2]]);
        }
    }
    if let Some(orbit) = &camera.orbit {
        let around = point(&orbit.around);
        let angle = (orbit.from + orbit.speed * c / 60.0).to_radians();
        at = Some([
            around[0] + frost_core::math::sin(angle) * orbit.radius,
            around[1] + orbit.height,
            around[2] + frost_core::math::cos(angle) * orbit.radius,
        ]);
        look = look.or(Some(around));
    }
    if !camera.keys.is_empty() {
        let keyed = keyed(camera, paths, p, c);
        at = keyed.at.or(at);
        (look, turn) = match (keyed.look, keyed.turn) {
            (Some(look), _) => (Some(look), None),
            (None, Some(turn)) => (None, Some(turn)),
            (None, None) => (look, None),
        };
        fov = keyed.fov.or(fov);
        ortho = keyed.ortho.or(ortho);
        roll = keyed.roll.unwrap_or(roll);
    }
    let at = at.unwrap_or([0.0; 3]);
    if let Some(tall) = lens.flat {
        let tall = ortho.unwrap_or(tall);
        let (half_w, half_h) = (tall * lens.aspect / 2.0, tall / 2.0);
        return Shot::View(
            [at[0] - half_w, at[1] - half_h, at[0] + half_w, at[1] + half_h].map(|n| n as f32),
        );
    }
    let turn = turn.unwrap_or_else(|| match look {
        Some(look) => quat::look(at[0] - look[0], at[1] - look[1], at[2] - look[2]),
        None => [0.0, 0.0, 0.0, 1.0],
    });
    let turn = if roll == 0.0 { turn } else { quat::mul(turn, quat::turn(0.0, 0.0, roll)) };
    let narrow = |n: Option<f64>| n.map(|n| n as f32);
    Shot::Eye {
        at,
        turn: quat::unit(turn),
        fov: narrow(fov),
        ortho: narrow(ortho),
        near: narrow(camera.near),
        far: narrow(camera.far),
    }
}

/// A point at run position `p`: a place, or a thing's plus its offset.
fn resolve(point: &Point, paths: &Paths, p: f64) -> [f64; 3] {
    let Some(name) = &point.of else { return point.at };
    let Some((at, turn)) = paths.place(name, p + point.lead * 60.0) else { return point.at };
    let offset = if point.own { quat::rotate(turn, point.at) } else { point.at };
    [at[0] + offset[0], at[1] + offset[1], at[2] + offset[2]]
}

/// Behind the thing's front (its +z along the ground), smoothed over `lag` seconds each
/// side of `p`: the plan knows the run's future, so the camera moves before the thing turns.
/// In 2D (`flat`), on the thing, `side` to its right and `up` above it.
fn followed(follow: &super::track::Follow, paths: &Paths, p: f64, flat: bool) -> [f64; 3] {
    let reach = follow.lag * 60.0;
    let samples = (reach.ceil() as i64).max(0);
    let (mut at, mut ahead, mut count) = ([0.0; 3], [0.0; 3], 0.0);
    for i in -samples..=samples {
        let q = if samples == 0 { p } else { p + reach * i as f64 / samples as f64 };
        if let Some((place, turn)) = paths.place(&follow.of, q) {
            let front = quat::rotate(turn, [0.0, 0.0, 1.0]);
            (0..3).for_each(|axis| {
                at[axis] += place[axis];
                ahead[axis] += front[axis];
            });
            count += 1.0;
        }
    }
    if count == 0.0 {
        return [follow.side, follow.up, -follow.back];
    }
    let at = at.map(|n| n / count);
    if flat {
        return [at[0] + follow.side, at[1] + follow.up, 0.0];
    }
    let long = (ahead[0] * ahead[0] + ahead[2] * ahead[2]).sqrt();
    let (fx, fz) = if long > 1e-9 { (ahead[0] / long, ahead[2] / long) } else { (0.0, 1.0) };
    // Its right, with +y up: the front crossed with up.
    let (rx, rz) = (-fz, fx);
    [
        at[0] - fx * follow.back + rx * follow.side,
        at[1] + follow.up,
        at[2] - fz * follow.back + rz * follow.side,
    ]
}

/// A key with every number it carries from the keys before it, its points resolved.
#[derive(Clone, Copy, Debug, Default)]
struct Held {
    at: Option<[f64; 3]>,
    look: Option<[f64; 3]>,
    turn: Option<Quat>,
    fov: Option<f64>,
    ortho: Option<f64>,
    roll: Option<f64>,
}

fn held(keys: &[Key], paths: &Paths, p: f64) -> Vec<Held> {
    let mut out: Vec<Held> = Vec::with_capacity(keys.len());
    for key in keys {
        let before = out.last().copied().unwrap_or_default();
        let point = |point: &Point| resolve(point, paths, p);
        let (look, turn) = match (&key.look, key.turn) {
            (Some(look), _) => (Some(point(look)), None),
            (None, Some(turn)) => (None, Some(turn)),
            (None, None) => (before.look, before.turn),
        };
        out.push(Held {
            at: key.at.as_ref().map(point).or(before.at),
            look,
            turn,
            fov: key.fov.or(before.fov),
            ortho: key.ortho.or(before.ortho),
            roll: key.roll.or(before.roll),
        });
    }
    out
}

/// The keys' camera at camera clock `c`: held before the first key and after the last.
fn keyed(camera: &Camera, paths: &Paths, p: f64, c: f64) -> Held {
    let keys = &camera.keys;
    let resolved = held(keys, paths, p);
    let next = keys.iter().position(|key| key.step > c);
    let i = match next {
        None => return resolved[keys.len() - 1],
        Some(0) => return resolved[0],
        Some(next) => next - 1,
    };
    let (a, b) = (&keys[i], &keys[i + 1]);
    let u = (c - a.step) / (b.step - a.step);
    let ease = b.ease;
    let e = eased(ease, u);
    let get = |at: isize| resolved[at.clamp(0, keys.len() as isize - 1) as usize];
    let i = i as isize;
    let (k0, k1, k2, k3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
    let point = |of: fn(&Held) -> Option<[f64; 3]>| -> Option<[f64; 3]> {
        let (p1, p2) = (of(&k1)?, of(&k2)?);
        Some(match ease {
            "smooth" => centripetal(of(&k0).unwrap_or(p1), p1, p2, of(&k3).unwrap_or(p2), u),
            _ => lerp3(p1, p2, e),
        })
    };
    let number = |of: fn(&Held) -> Option<f64>| -> Option<f64> {
        let (n1, n2) = (of(&k1)?, of(&k2)?);
        Some(match ease {
            "smooth" => {
                let (n0, n3) = (of(&k0).unwrap_or(n1), of(&k3).unwrap_or(n2));
                catmull(n0, n1, n2, n3, u)
            }
            _ => n1 + (n2 - n1) * e,
        })
    };
    let at = point(|h| h.at);
    let (look, turn) = match (k1.look, k2.look) {
        (Some(_), Some(_)) => (point(|h| h.look), None),
        _ => {
            // A turn from each key's own look or turn, the short way between.
            let turn_of = |h: &Held| {
                h.turn.or_else(|| {
                    let (at, look) = (h.at?, h.look?);
                    Some(quat::look(at[0] - look[0], at[1] - look[1], at[2] - look[2]))
                })
            };
            match (turn_of(&k1), turn_of(&k2)) {
                (Some(t1), Some(t2)) => {
                    (None, Some(quat::slerp(t1, t2, if ease == "smooth" { smoothstep(u) } else { e })))
                }
                (one, other) => (None, one.or(other)),
            }
        }
    };
    Held { at, look, turn, fov: number(|h| h.fov), ortho: number(|h| h.ortho), roll: number(|h| h.roll) }
}

/// How far between two keys a camera is, `u` of the way in time, by its `ease`.
fn eased(ease: &str, u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    match ease {
        "in" => u * u,
        "out" => 1.0 - (1.0 - u) * (1.0 - u),
        "inout" | "smooth" => smoothstep(u),
        "cut" => {
            if u < 1.0 {
                0.0
            } else {
                1.0
            }
        }
        _ => u,
    }
}

fn smoothstep(u: f64) -> f64 {
    u * u * (3.0 - 2.0 * u)
}

fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// A Catmull-Rom curve through four numbers, `u` of the way from the second to the third.
fn catmull(n0: f64, n1: f64, n2: f64, n3: f64, u: f64) -> f64 {
    let (u2, u3) = (u * u, u * u * u);
    0.5 * (2.0 * n1
        + (n2 - n0) * u
        + (2.0 * n0 - 5.0 * n1 + 4.0 * n2 - n3) * u2
        + (3.0 * n1 - n0 - 3.0 * n2 + n3) * u3)
}

/// The centripetal Catmull-Rom curve through four points (Barry and Goldman's form), `u`
/// of the way from the second to the third: it never loops or overshoots at a sharp key.
fn centripetal(p0: [f64; 3], p1: [f64; 3], p2: [f64; 3], p3: [f64; 3], u: f64) -> [f64; 3] {
    let gap = |a: [f64; 3], b: [f64; 3]| {
        let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        d.sqrt().max(1e-6)
    };
    let t1 = gap(p0, p1);
    let t2 = t1 + gap(p1, p2);
    let t3 = t2 + gap(p2, p3);
    let t = t1 + (t2 - t1) * u.clamp(0.0, 1.0);
    let mix = |a: [f64; 3], b: [f64; 3], from: f64, to: f64| lerp3(a, b, (t - from) / (to - from));
    let a1 = mix(p0, p1, 0.0, t1);
    let a2 = mix(p1, p2, t1, t2);
    let a3 = mix(p2, p3, t2, t3);
    let b1 = mix(a1, a2, 0.0, t2);
    let b2 = mix(a2, a3, t1, t3);
    mix(b1, b2, t1, t2)
}

#[cfg(test)]
mod tests;
