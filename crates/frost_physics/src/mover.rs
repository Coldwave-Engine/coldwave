//! The mover: a character that is moved by hand, not by forces. A script says how fast
//! it wants to go (`Mover.vx`, `Mover.vy`); this file takes it as far as the world
//! allows, sliding along what is in the way, and says whether it stands on something.
//!
//! The capsule is not a body. It asks Box2D what it touches (planes) and how far it can
//! be swept, and solves its own position from those, after the way of Box2D's
//! `geometric_mover` sample. Four things are added to that:
//!
//! - **Slopes.** A surface no steeper than `Mover.slope` is ground: the mover walks
//!   along it at its full sideways speed, up or down, and does not creep down it while
//!   standing. A steeper one is a wall to walk into and a slide to fall onto.
//! - **Ledges.** A mover on the ground that walks into something no higher than
//!   `Mover.step` goes up onto it instead of stopping at it, and one that walks off a
//!   drop no deeper stays on the ground down it.
//! - **One-way platforms.** A one-way shape is ground to a mover that comes down onto
//!   it from above and is not there for one that comes from below or from the side, or
//!   that asks to drop (`Mover.drop`).
//! - **Being held.** A mover that wants to fall and cannot, because what is under it
//!   holds it from two sides (a gap between two boxes, a notch), counts as standing, so
//!   that it can always jump out of where it is.
//!
//! - **Being carried.** A mover that stands on a body that moves goes with it, across
//!   and up and down, and round with it when it turns, on top of its own move; and it
//!   presses on a dynamic one with its weight.
//!
//! - **Being pressed.** What is static has the last word over where the mover is,
//!   whatever pushes it. A dynamic body pushes a mover that can go, and is stopped by
//!   one that cannot, as by a wall: it lies on the head of a mover that stands.
//!
//! All lengths here are metres.

use crate::ffi::{Body, Filter, Space, Touch};

/// How far inside a surface Box2D lets shapes rest: its `B2_LINEAR_SLOP`.
const SLOP: f32 = 0.005;

/// A move shorter than this ends the search for a place.
const STILL: f32 = 0.001;

/// How upright a one-way platform's surface must be under the mover to hold it: the
/// cosine of about 45 degrees.
const PLATFORM_UP: f32 = 0.7;

/// The tag bit of a one-way shape.
pub(crate) const ONE_WAY: u32 = 1 << 31;

/// The mover's shape and settings for one step.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mover {
    /// The two centres of the upright capsule are this far above and below its middle.
    pub(crate) half: f32,
    pub(crate) radius: f32,
    /// What the mover is, and what stops it: solid shapes, then solid and one-way.
    pub(crate) solid: Filter,
    pub(crate) with_one_way: Filter,
    /// One-way shapes only, for the ray under its feet.
    pub(crate) one_way: Filter,
    /// The cosine of the steepest slope that is ground.
    pub(crate) ground: f32,
    /// The highest ledge it walks up onto without a jump. 0: none.
    pub(crate) step: f32,
    /// Whether it stood on something when the last step ended.
    pub(crate) stood: bool,
    /// How heavy the mover is to the bodies it walks into, in kilograms. 0 pushes nothing.
    pub(crate) mass: f32,
    /// Whether it lets itself fall through one-way platforms.
    pub(crate) drop: bool,
    /// How hard it presses on a dynamic body it stands on, each second: its weight, as
    /// a force. (0, 0) presses on nothing.
    pub(crate) weight: (f32, f32),
}

/// Where a step left the mover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Moved {
    pub(crate) at: (f32, f32),
    /// The velocity it keeps: what it asked for, less what a wall, a ceiling or the
    /// ground took.
    pub(crate) velocity: (f32, f32),
    pub(crate) grounded: bool,
    /// Whether two things that face each other are both pressed into it.
    pub(crate) crushed: bool,
    /// The tag of the shape it stands on, when it stands on ground.
    pub(crate) ground: Option<u32>,
}

/// How far across a mover goes to stand past a corner: on the corner itself the ground
/// is as steep as its foot is round there.
fn clear(mover: &Mover) -> f32 {
    mover.radius * (1.0 - (1.0 - mover.ground * mover.ground).max(0.0).sqrt()) + 4.0 * SLOP
}

/// Where a mover that walked from `from` and was stopped at `stopped` stands when it
/// steps up: raised by as much of `Mover.step` as there is room for, taken across, and
/// let down again. None when that gets it no further, or not onto ground above where
/// it stood.
fn ledge(
    space: &Space,
    mover: &Mover,
    from: (f32, f32),
    stopped: (f32, f32),
    across: f32,
    gives: &dyn Fn(u32) -> u8,
) -> Option<(f32, f32)> {
    let sweep = |at, by| space.sweep(at, mover.half, mover.radius, by, mover.solid);
    let rise = mover.step * sweep(from, (0.0, mover.step));
    let top = (from.0, from.1 + rise);
    // A capsule stands on a corner only once enough of its round foot is over it: on
    // the corner of a ledge the ground is as steep as the foot is round there. So it
    // goes at least that far across, which is under a quarter of its radius at the
    // slope a mover has unless it says otherwise.
    for reach in [across.abs(), across.abs().max(clear(mover))] {
        let reach = reach.copysign(across);
        let gone = reach * sweep(top, (reach, 0.0));
        if gone.abs() <= (stopped.0 - from.0).abs() + STILL {
            continue;
        }
        let above = (top.0 + gone, top.1);
        let fraction = sweep(above, (0.0, -rise));
        let down = (above.0, above.1 - rise * fraction);
        let stands = planes(space, mover, (down.0, down.1 - 2.0 * SLOP), true, Phase::Fall, gives)
            .iter()
            .any(|plane| plane.ground);
        if fraction < 1.0 && down.1 > from.1 + 2.0 * SLOP && stands {
            return Some(down);
        }
    }
    None
}

/// One surface in the mover's way.
#[derive(Clone, Copy, Debug)]
struct Plane {
    nx: f32,
    ny: f32,
    depth: f32,
    /// How far the solver has pushed the mover out of it.
    push: f32,
    /// Whether it is ground the mover can stand on.
    ground: bool,
    touch: Touch,
}

/// Which of the two moves of a step is being made.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Sideways, and along the ground.
    Across,
    /// Up or down.
    Fall,
}

/// Moves a mover for one step of `dt` seconds. `dynamic` says, for a shape's tag,
/// which body it is on when that body is a dynamic one, and `carrier` how far the
/// body takes a point of itself in this step when it is one that moves, which carries
/// what stands on it. `belt` is how fast a shape's surface runs, clockwise round it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn step(
    space: &Space,
    mover: &Mover,
    at: (f32, f32),
    velocity: (f32, f32),
    dt: f32,
    dynamic: &dyn Fn(u32) -> Option<Body>,
    carrier: &dyn Fn(u32, (f32, f32)) -> Option<(f32, f32)>,
    belt: &dyn Fn(u32) -> f32,
) -> Moved {
    let mut at = at;
    let falling = velocity.1 <= 0.0;
    // What rests on the mover is kept awake: nothing else tells it when the mover
    // goes out from under it.
    for touch in space.touches(at, mover.half, mover.radius, mover.solid) {
        if let (true, Some(body)) = (touch.ny < -0.3 && touch.depth > -2.0 * SLOP, dynamic(touch.tag)) {
            space.push(body, (0.0, 0.0), at);
        }
    }
    // How much a thing gives way to the mover: a dynamic body altogether (2), a
    // kinematic one not at all though it moves (1), and what is static never (0).
    let gives =
        &|tag: u32| if dynamic(tag).is_some() { 2 } else { u8::from(carrier(tag, (0.0, 0.0)).is_some()) };

    // Across. On ground, the sideways move follows the ground, so the mover keeps its
    // sideways speed up a slope and stays on one going down.
    let under = planes(space, mover, (at.0, at.1 - 2.0 * SLOP), falling, Phase::Fall, gives);
    let floor = under.iter().filter(|plane| plane.ground).fold(None::<&Plane>, |best, plane| match best {
        Some(best) if best.touch.ny >= plane.touch.ny => Some(best),
        _ => Some(plane),
    });
    let across = match floor {
        Some(floor) if falling => (velocity.0 * dt, -velocity.0 * dt * floor.touch.nx / floor.touch.ny),
        _ => (velocity.0 * dt, 0.0),
    };
    let from = at;
    let walls = slide(space, mover, &mut at, across, falling, Phase::Across, gives);
    // A ledge. On the ground, stopped short of where it was going by something that
    // does not give way: it is tried from as high as it steps, and if it gets further
    // there and comes down onto ground that is higher than it stood, that is its move.
    let stopped = (at.0 - from.0).abs() < across.0.abs() - STILL
        && walls.iter().any(|plane| !plane.ground && plane.nx * across.0 < 0.0 && gives(plane.touch.tag) < 2);
    let up = (mover.step > 0.0 && floor.is_some() && falling && stopped)
        .then(|| ledge(space, mover, from, at, across.0, gives))
        .flatten();
    let mut kept = match up {
        Some(up) => {
            at = up;
            velocity
        }
        None => {
            shove(space, mover, at, (velocity.0, 0.0), &walls, dynamic);
            (clip((velocity.0, 0.0), &walls).0, velocity.1)
        }
    };

    // Staying down. The move followed the ground as it was under the mover's feet; over
    // a corner, a seam between two boxes or the top of a slope that leaves it a hair in
    // the air. A mover that stood, and is not rising, is put back onto ground that is
    // no further below than the steepest ground it walks would be after this move.
    // With a step, that holds for a mover that stood before this step too: over the
    // corner of a kerb its round foot is on ground too steep to stand on.
    if (floor.is_some() || (mover.step > 0.0 && mover.stood)) && falling {
        let standing = |at: (f32, f32)| {
            planes(space, mover, (at.0, at.1 - 2.0 * SLOP), falling, Phase::Fall, gives)
                .iter()
                .any(|plane| plane.ground)
        };
        let steepest = (1.0 - mover.ground * mover.ground).max(0.0).sqrt() / mover.ground.max(0.1);
        // A dynamic body gives under the mover's weight, and goes further in a step
        // than ground that is only uneven: the mover stays on it a quarter of its
        // radius down.
        let gave =
            floor.filter(|floor| dynamic(floor.touch.tag).is_some()).map_or(0.0, |_| 0.25 * mover.radius);
        // And down a kerb no higher than it steps up: walked off, not fallen off.
        let reach = (across.0.abs() * steepest + 4.0 * SLOP + gave).max(mover.step);
        if !standing(at) {
            let sweep = |at, by| space.sweep(at, mover.half, mover.radius, by, mover.solid);
            // Straight down; and for a kerb, from as far on as takes its foot clear of
            // the corner it is leaving (see `ledge`).
            let on = match mover.step > 0.0 && across.0 != 0.0 {
                true => clear(mover).copysign(across.0),
                false => 0.0,
            };
            for on in [0.0, on] {
                let from = (at.0 + on * sweep(at, (on, 0.0)), at.1);
                let fraction = sweep(from, (0.0, -reach));
                let lower = (from.0, from.1 - reach * fraction);
                if fraction < 1.0 && standing(lower) {
                    at = lower;
                    break;
                }
            }
        }
    }

    // Fall (or rise). A one-way platform under the feet stops a fall that would
    // otherwise pass it in one step.
    let mut fall = velocity.1 * dt;
    if fall < 0.0 && !mover.drop {
        let feet = (at.0, at.1 - mover.half - mover.radius + 2.0 * SLOP);
        if let Some(met) = space.ray(feet, (0.0, fall - 2.0 * SLOP), mover.one_way, None) {
            if met.ny >= PLATFORM_UP {
                fall = fall.max(met.y - feet.1 + SLOP);
            }
        }
    }
    let held = slide(space, mover, &mut at, (0.0, fall), falling, Phase::Fall, gives);
    shove(space, mover, at, (0.0, velocity.1), &held, dynamic);
    kept.1 = clip((0.0, velocity.1), &held).1;

    // Standing: on ground, or held from below with nowhere to fall. Both are asked from
    // a hair lower than the mover is, so one at rest does not flicker between standing
    // and not as it settles; and neither depends on how fast it wants to fall, so a
    // script may zero its speed while it stands.
    let mut under = planes(space, mover, (at.0, at.1 - 2.0 * SLOP), falling, Phase::Fall, gives);
    let on_ground = under.iter().any(|plane| plane.ground);
    let held_up = !on_ground
        && under.iter().any(|plane| plane.ny > 0.0)
        && solve((0.0, -4.0 * SLOP), &mut under).1 >= -SLOP;
    let grounded = falling && (on_ground || held_up);
    if grounded {
        kept.1 = kept.1.max(0.0);
    }
    // Standing is standing on it: the mover is put with its feet exactly on the highest
    // ground under them. Left where the move ended it would rest anywhere from a hair
    // inside the ground (the solver lets it in that far) to a hair above it (it counts
    // as standing from there), depending on how it arrived and on whether the script
    // goes on pulling it down, and a character drawn a third of a pixel off its floor
    // shows. The planes were asked from two hairs lower, which is taken off again.
    if grounded && on_ground {
        let inside =
            under.iter().filter(|plane| plane.ground).map(|plane| plane.depth).fold(f32::MIN, f32::max);
        let rise = inside - 2.0 * SLOP;
        // Up only as far as there is room: under a ceiling, what lifts the mover goes
        // on into it instead (see `crushed`).
        let room = if rise > 0.0 {
            space.sweep(at, mover.half, mover.radius, (0.0, rise), mover.solid)
        } else {
            1.0
        };
        at.1 += rise * room;
    }
    // What it stands on at the end of its own move may be moving: a lift, a platform.
    // Its bodies move after the movers do, so the mover is taken along by where the body
    // is about to go. That holds for the step it lands in too: left where it landed, a
    // lift going down would be gone from under it by the next step, and it would fall
    // after it in hops.
    let stood = (grounded && on_ground)
        .then(|| {
            let ground = under.iter().filter(|plane| plane.ground);
            ground.fold(None::<&Plane>, |best, plane| match best {
                Some(best) if best.touch.ny >= plane.touch.ny => Some(best),
                _ => Some(plane),
            })
        })
        .flatten()
        // Where its foot is on that ground: the lowest of the capsule's two centres, and
        // its radius from there against the ground's own direction.
        .map(|floor| {
            let foot =
                (at.0 - floor.touch.nx * mover.radius, at.1 - mover.half - floor.touch.ny * mover.radius);
            // A belt under it takes it along the ground: to the right on a belt's top.
            let run = belt(floor.touch.tag) * dt;
            (floor.touch.tag, foot, (floor.touch.ny * run, -floor.touch.nx * run))
        });
    let carried = match stood {
        Some((tag, foot, (0.0, 0.0))) => carrier(tag, foot),
        Some((tag, foot, run)) => {
            let along = carrier(tag, foot).unwrap_or((0.0, 0.0));
            Some((along.0 + run.0, along.1 + run.1))
        }
        None => None,
    };
    let stood = stood.map(|(tag, foot, _)| (tag, foot));
    // Its weight is on what it stands on: a seesaw goes down under it, a rope bridge sags.
    if let Some((body, foot)) = stood.and_then(|(tag, foot)| Some((dynamic(tag)?, foot))) {
        if mover.weight != (0.0, 0.0) {
            space.press(body, mover.weight, foot);
        }
    }
    if let Some(along) = carried {
        // Across and up, as far as nothing is in the way. Down needs no asking: what is
        // under the mover is the carrier, and that is where the carrier is going.
        let risen = (along.0, along.1.max(0.0));
        let fraction = space.sweep(at, mover.half, mover.radius, risen, mover.solid);
        at = (at.0 + risen.0 * fraction, at.1 + risen.1 * fraction + along.1.min(0.0));
    }
    // What carries it, what closes on it and what falls on it goes where it likes; a
    // wall, a floor or a ceiling does not give. So a mover that anything took into
    // something static is put back outside it, and is left inside the thing that moved
    // it: nothing drives a mover through what does not move.
    let mut pressed = space.touches(at, mover.half, mover.radius, mover.solid);
    let before = at;
    for touch in pressed.iter().filter(|touch| gives(touch.tag) == 0 && touch.depth > SLOP) {
        let out = touch.depth - SLOP;
        at = (at.0 + touch.nx * out, at.1 + touch.ny * out);
    }
    if at != before {
        pressed = space.touches(at, mover.half, mover.radius, mover.solid);
    }
    // A dynamic body gives way to the mover and pushes it, but not into what holds the
    // mover from the other side: a crate that lands on the head of a mover on the
    // ground stays on its head. Against such a mover a body is as against a thing that
    // cannot be moved: it is put back outside it, and it keeps no more speed towards it
    // than takes it up to it in this step, so it lies exactly on it. That is asked from further out than the
    // mover reaches, so that a body is stopped before it arrives; one that is deeper
    // in the capsule than its radius has no side to be put back on.
    let reach = 4.0 * mover.radius;
    for touch in space.touches(at, mover.half, mover.radius + reach, mover.solid) {
        let Some(body) = dynamic(touch.tag) else { continue };
        let backed = pressed.iter().any(|other| {
            let facing = touch.nx * other.nx + touch.ny * other.ny < -0.3;
            let stands = other.ny >= mover.ground && touch.ny < 0.0;
            other.tag != touch.tag && facing && other.depth > -SLOP && (gives(other.tag) < 2 || stands)
        });
        if !backed {
            continue;
        }
        let mut depth = touch.depth - reach;
        if depth > 0.0 {
            space.shift(body, (-touch.nx * depth, -touch.ny * depth));
            depth = 0.0;
        }
        let (moving, point) = (space.motion(body), (at.0 + touch.px, at.1 + touch.py));
        let (rx, ry) = (point.0 - moving.x, point.1 - moving.y);
        let into = (moving.vx - moving.spin * ry) * touch.nx + (moving.vy + moving.spin * rx) * touch.ny;
        // Gravity is added to its speed before it moves, so that much less is left it.
        let pull = space.pull(body);
        let most = -depth / dt - (pull.0 * touch.nx + pull.1 * touch.ny).max(0.0) * dt;
        if into > most {
            let stop = (most - into) * space.mass(body);
            space.push(body, (stop * touch.nx, stop * touch.ny), point);
        }
    }
    // Crushed: after all that, two things that do not give way (a lift and a ceiling,
    // a ram and a wall) face each other and are both pressed on it, one of them inside
    // it by more than a resting contact is. The mover cannot get out of that. Soon the
    // thing that came on is so far in that it has no side left to press from (Box2D
    // gives no surface once the capsule's middle line is inside a shape); the mover is
    // then buried in it, which is the same to the script: it is told in every step
    // from the first squeeze until the mover is free. A dynamic body never does it: it
    // is held off the mover, above.
    let hard = |touch: &&Touch| gives(touch.tag) < 2;
    let squeezed = pressed.iter().enumerate().filter(|(_, a)| hard(a)).any(|(first, a)| {
        pressed[first + 1..].iter().filter(hard).any(|b| {
            a.nx * b.nx + a.ny * b.ny < -0.7 && a.depth.min(b.depth) > -SLOP && a.depth + b.depth > 4.0 * SLOP
        })
    });
    let buried = || space.overlap(at, (SLOP, mover.half), mover.solid).into_iter().any(|tag| gives(tag) < 2);
    let crushed = squeezed || buried();
    Moved { at, velocity: kept, grounded, crushed, ground: stood.map(|(tag, _)| tag) }
}

/// What the mover touches at `at`, as the planes one phase of the move is solved against.
fn planes(
    space: &Space,
    mover: &Mover,
    at: (f32, f32),
    falling: bool,
    phase: Phase,
    gives: &dyn Fn(u32) -> u8,
) -> Vec<Plane> {
    let mut planes = Vec::new();
    for touch in space.touches(at, mover.half, mover.radius, mover.with_one_way) {
        let mut plane =
            Plane { nx: touch.nx, ny: touch.ny, depth: touch.depth, push: 0.0, ground: false, touch };
        if touch.tag & ONE_WAY != 0 {
            // Only for a mover coming down onto it, with its feet still above it.
            let above = touch.py <= -mover.half && touch.depth <= 0.5 * mover.radius;
            if mover.drop || !falling || touch.ny < PLATFORM_UP || !above {
                continue;
            }
        }
        plane.ground = touch.ny >= mover.ground;
        match phase {
            // Ground holds the mover straight up, so that standing on a slope is standing
            // still: pushed along the slope's own normal it would creep sideways.
            Phase::Fall if plane.ground => {
                (plane.nx, plane.ny, plane.depth) = (0.0, 1.0, touch.depth / touch.ny)
            }
            // A slope too steep to stand on is a wall to walk into.
            Phase::Across if !plane.ground && touch.ny > 0.0 && touch.nx != 0.0 => {
                (plane.nx, plane.ny, plane.depth) = (touch.nx.signum(), 0.0, touch.depth / touch.nx.abs());
            }
            _ => {}
        }
        planes.push(plane);
    }
    // What gives way is solved first and what does not is solved last, so that where
    // two of them cannot both be satisfied (a crate on the mover's head and the floor
    // under its feet) the one that does not move has the last word in every pass. Of
    // two that give way, the one the mover stands on has it.
    planes.sort_by_key(|plane| match gives(plane.touch.tag) {
        2 => u8::from(plane.ground),
        1 => 2,
        _ => 3,
    });
    planes
}

/// Takes the mover from `at` towards `at + want` as far as the world allows, and
/// returns the planes that were in the way at the end.
fn slide(
    space: &Space,
    mover: &Mover,
    at: &mut (f32, f32),
    want: (f32, f32),
    falling: bool,
    phase: Phase,
    gives: &dyn Fn(u32) -> u8,
) -> Vec<Plane> {
    let target = (at.0 + want.0, at.1 + want.1);
    let mut found = Vec::new();
    for _ in 0..5 {
        found = planes(space, mover, *at, falling, phase, gives);
        let delta = solve((target.0 - at.0, target.1 - at.1), &mut found);
        // One-way shapes are never swept against: the planes and the ray under the feet
        // hold a mover on them, and a mover beside or under one must pass.
        let fraction = space.sweep(*at, mover.half, mover.radius, delta, mover.solid);
        let moved = (delta.0 * fraction, delta.1 * fraction);
        *at = (at.0 + moved.0, at.1 + moved.1);
        if moved.0 * moved.0 + moved.1 * moved.1 < STILL * STILL {
            break;
        }
    }
    found
}

/// Finds the move nearest to `want` that leaves the mover outside every plane: Box2D's
/// `b2SolvePlanes`, with every plane rigid.
fn solve(want: (f32, f32), planes: &mut [Plane]) -> (f32, f32) {
    let mut delta = want;
    for _ in 0..20 {
        let mut total = 0.0;
        for plane in planes.iter_mut() {
            let separation = plane.nx * delta.0 + plane.ny * delta.1 - plane.depth + SLOP;
            let pushed = (plane.push - separation).max(0.0);
            let push = pushed - plane.push;
            plane.push = pushed;
            delta = (delta.0 + push * plane.nx, delta.1 + push * plane.ny);
            total += push.abs();
        }
        if total < SLOP {
            break;
        }
    }
    delta
}

/// Takes out of a velocity what goes into the planes that pushed the mover back:
/// Box2D's `b2ClipVector`.
fn clip(velocity: (f32, f32), planes: &[Plane]) -> (f32, f32) {
    let mut kept = velocity;
    for plane in planes.iter().filter(|plane| plane.push > 0.0) {
        let into = (kept.0 * plane.nx + kept.1 * plane.ny).min(0.0);
        kept = (kept.0 - into * plane.nx, kept.1 - into * plane.ny);
    }
    kept
}

/// Pushes the dynamic bodies in the mover's way, as a body of the mover's mass moving
/// at `velocity` would in a collision with no bounce.
fn shove(
    space: &Space,
    mover: &Mover,
    at: (f32, f32),
    velocity: (f32, f32),
    planes: &[Plane],
    dynamic: &dyn Fn(u32) -> Option<Body>,
) {
    if mover.mass <= 0.0 {
        return;
    }
    for plane in planes {
        let Some(body) = dynamic(plane.touch.tag) else { continue };
        // The surface's normal points at the mover; the push goes the other way.
        let (nx, ny) = (-plane.touch.nx, -plane.touch.ny);
        let moving = space.motion(body);
        let closing = (velocity.0 - moving.vx) * nx + (velocity.1 - moving.vy) * ny;
        let mass = space.mass(body);
        // What it stands on is hit only by a mover that comes down on it: ground that
        // comes up under a standing mover lifts it, and has the mover's weight on it,
        // and a blow back on top of that would set a bridge swinging for ever.
        let going = velocity.0 * nx + velocity.1 * ny;
        if (plane.ground && going <= 0.0) || closing <= 0.0 || mass <= 0.0 {
            continue;
        }
        let impulse = closing / (1.0 / mover.mass + 1.0 / mass);
        space.push(body, (impulse * nx, impulse * ny), (at.0 + plane.touch.px, at.1 + plane.touch.py));
    }
}
