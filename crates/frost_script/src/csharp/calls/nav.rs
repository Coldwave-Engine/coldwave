//! `Nav.Request`, `Nav.Path` and `Nav.Cancel` (calls 81 to 83), as Luau's `nav.request`,
//! `nav.path` and `nav.cancel`. An ask and its answer are kept in the world
//! (`frost_core::nav_ask`), and a change of the world is done when the step returns, as
//! every change of a C# call is: so an ask's number is worked out here from the number
//! the world would give next and the asks this step has made already.
use frost_core::{NavTaken, World};

use super::{Answer, Asked, Calls, Change};

/// Whether the game is 3D: its `Transform` has a `z`.
fn spatial(world: &World) -> bool {
    world.component("Transform").and_then(|part| world.field(part, "z")).is_some()
}

impl Calls {
    pub(super) fn nav(&mut self, world: &World, op: i32, numbers: &mut [f64], line: u32) -> Asked {
        let queued = |calls: &Calls, of: fn(&Change) -> Option<u32>| -> Vec<u32> {
            calls.changes.iter().filter_map(|(change, _, _)| of(change)).collect()
        };
        if op == 81 {
            let call = "Nav.Request";
            let three = spatial(world);
            if three && !self.queries.as_ref().is_some_and(|queries| queries.paths3d()) {
                return Err(format!("`{call}{}", crate::rules::NO_MESH));
            }
            if self.queries.is_none() {
                return Err(format!("`{call}` needs physics, which bakes the grid paths are found on from the colliders, and this game has none: no scene of it gives an entity a physics component and its project file has no `[physics]` table. Add `[physics]` to the project file (an empty table will do)"));
            }
            // Two ends, each two numbers, or three in a 3D game, where the call with
            // four is not the one to make.
            let sides = if three { 3 } else { 2 };
            if (numbers[6] != 0.0) != three {
                let takes = if three { "x1, y1, z1, x2, y2, z2" } else { "x1, y1, x2, y2" };
                return Err(format!("`{call}` takes `{call}({takes})` in this game: where the path starts and where it should end"));
            }
            if numbers[..2 * sides].iter().any(|number| !number.is_finite()) {
                return Err(format!("`{call}` needs its numbers to be numbers: one is not finite"));
            }
            let mut ends = [[0.0f32; 3]; 2];
            for at in 0..2 * sides {
                ends[at / sides][at % sides] = numbers[at] as f32;
            }
            let asks = queued(self, |change| matches!(change, Change::NavAsk(..)).then_some(0)).len() as u32;
            numbers[0] = f64::from(frost_core::nav_next(world) + asks);
            self.change(Change::NavAsk(ends[0], ends[1]), line);
            return Ok(Answer::Numbers);
        }
        let call = if op == 82 { "Nav.Path" } else { "Nav.Cancel" };
        let id = numbers[0];
        if id.fract() != 0.0 || !(1.0..=f64::from(u32::MAX)).contains(&id) {
            return Err(format!("`{call}` needs the number `Nav.Request` gave"));
        }
        let id = id as u32;
        // Forgotten earlier in this step, by a path read or a cancel: gone, as in Luau.
        let gone = queued(self, |change| match change {
            Change::NavForget(id) => Some(*id),
            _ => None,
        })
        .contains(&id);
        // Asked earlier in this step: waiting, though the world does not hold it yet.
        let first = frost_core::nav_next(world);
        let asks = queued(self, |change| matches!(change, Change::NavAsk(..)).then_some(0)).len() as u32;
        let known = match frost_core::nav_look(world, id) {
            _ if gone => NavTaken::Unknown,
            NavTaken::Unknown if id >= first && id < first + asks => NavTaken::Waiting,
            known => known,
        };
        if op == 83 {
            numbers[0] = f64::from(u8::from(known != NavTaken::Unknown));
            if known != NavTaken::Unknown {
                self.change(Change::NavForget(id), line);
            }
            return Ok(Answer::Numbers);
        }
        let from = numbers[1] as usize;
        match known {
            NavTaken::Waiting => numbers[0] = 0.0,
            NavTaken::Found(path) => {
                (numbers[0], numbers[1], numbers[2]) =
                    (1.0, f64::from(u8::from(path.partial)), path.points.len() as f64);
                // Five points a call, of two numbers; in a 3D game three, of three, which
                // number 13 says (the two after it are the call's own).
                let (sides, many) = if spatial(world) { (3, 3) } else { (2, 5) };
                numbers[13] = f64::from(u8::from(sides == 3));
                for (at, point) in path.points.iter().skip(from).take(many).enumerate() {
                    for side in 0..sides {
                        numbers[3 + at * sides + side] = f64::from(point[side]);
                    }
                }
                // Read to its end: handed over, and kept no longer.
                if from + many >= path.points.len() {
                    self.change(Change::NavForget(id), line);
                }
            }
            NavTaken::Unknown => {
                return Err(format!("`{call}` was given {id}, which is no path being waited for: its path was read already (it is handed over once: keep it), it was cancelled, or `Nav.Request` never gave that number"))
            }
        }
        Ok(Answer::Numbers)
    }
}
