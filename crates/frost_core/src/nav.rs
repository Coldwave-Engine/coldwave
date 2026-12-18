//! Paths asked for and paths found, kept in the world between the script that asks and
//! the subsystem that answers. Neither knows the other: both know these functions.
//!
//! Everything is one state of the world, [`NAV`]: the number the next ask is given, the
//! asks not yet answered, oldest first, and the answers not yet taken. So a snapshot holds
//! every ask and answer, and the checksum covers them. A game that never asks keeps
//! nothing and has the checksum it had.

use crate::data::{Data, DataKey};
use crate::world::World;

/// The name the world keeps the asks and the answers under.
pub const NAV: &str = "nav";

/// A path asked for and not yet answered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavAsk {
    /// The number the ask was given: 1 for a game's first, one more for each after.
    pub id: u32,
    /// Where the path starts, in world units: x, y and, in a 3D game, z.
    pub from: [f32; 3],
    /// Where it should end.
    pub to: [f32; 3],
}

/// A path found.
#[derive(Clone, Debug, PartialEq)]
pub struct NavPath {
    /// Whether the path ends short of where it was asked to.
    pub partial: bool,
    /// The points to walk through in order, the first where the path starts. Empty when
    /// no step could be taken from there.
    pub points: Vec<[f32; 3]>,
}

/// What is known of an ask.
#[derive(Clone, Debug, PartialEq)]
pub enum NavTaken {
    /// Asked and not answered yet.
    Waiting,
    /// Answered: the answer is handed over and kept no longer.
    Found(NavPath),
    /// Never asked, taken already or cancelled.
    Unknown,
}

/// Everything kept under [`NAV`], read out of the world.
struct Kept {
    next: u32,
    asked: Vec<NavAsk>,
    found: Vec<(u32, NavPath)>,
}

fn key(at: usize) -> DataKey {
    DataKey::Number(at as f64)
}

fn numbers(table: &Data) -> Vec<f64> {
    let Data::Table(entries) = table else { return Vec::new() };
    entries
        .iter()
        .filter_map(|(_, value)| if let Data::Number(n) = value { Some(*n) } else { None })
        .collect()
}

fn part<'d>(kept: &'d Data, name: &str) -> Option<&'d Data> {
    let Data::Table(entries) = kept else { return None };
    entries.iter().find(|(key, _)| matches!(key, DataKey::Text(text) if text == name)).map(|(_, value)| value)
}

fn rows(kept: &Data, name: &str) -> Vec<(u32, Vec<f64>)> {
    let Some(Data::Table(entries)) = part(kept, name) else { return Vec::new() };
    entries
        .iter()
        .filter_map(|(key, value)| match key {
            DataKey::Number(id) => Some((*id as u32, numbers(value))),
            DataKey::Text(_) => None,
        })
        .collect()
}

fn read(world: &World) -> Kept {
    let Some(kept) = world.state(NAV) else { return Kept { next: 1, asked: Vec::new(), found: Vec::new() } };
    let next = match part(kept, "next") {
        Some(Data::Number(next)) => *next as u32,
        _ => 1,
    };
    let side =
        |row: &[f64], at: usize| [0, 1, 2].map(|axis| row.get(at + axis).copied().unwrap_or(0.0) as f32);
    let asked = rows(kept, "asked")
        .into_iter()
        .map(|(id, row)| NavAsk { id, from: side(&row, 0), to: side(&row, 3) })
        .collect();
    let found = rows(kept, "found")
        .into_iter()
        .map(|(id, row)| {
            let partial = row.first().is_some_and(|flag| *flag != 0.0);
            let points =
                row.get(1..).unwrap_or(&[]).as_chunks::<3>().0.iter().map(|point| side(point, 0)).collect();
            (id, NavPath { partial, points })
        })
        .collect();
    Kept { next, asked, found }
}

fn list(values: impl Iterator<Item = f64>) -> Data {
    Data::Table(values.enumerate().map(|(at, value)| (key(at + 1), Data::Number(value))).collect())
}

fn write(world: &mut World, kept: Kept) {
    let wide = |point: &[f32; 3]| point.map(f64::from);
    // Ids only grow, so each table is in key order as it is built.
    let asked = kept
        .asked
        .iter()
        .map(|ask| {
            (DataKey::Number(f64::from(ask.id)), list(wide(&ask.from).into_iter().chain(wide(&ask.to))))
        })
        .collect();
    let found = kept
        .found
        .iter()
        .map(|(id, path)| {
            let flag = std::iter::once(f64::from(u8::from(path.partial)));
            (DataKey::Number(f64::from(*id)), list(flag.chain(path.points.iter().flat_map(wide))))
        })
        .collect();
    let text = |name: &str| DataKey::Text(name.to_owned());
    world.set_state(
        NAV,
        Data::Table(vec![
            (text("asked"), Data::Table(asked)),
            (text("found"), Data::Table(found)),
            (text("next"), Data::Number(f64::from(kept.next))),
        ]),
    );
}

/// Asks for a path from `from` to `to` and answers the ask's number. Whoever finds paths
/// answers it at a later step by its own rule ([`nav_answer`]).
pub fn nav_ask(world: &mut World, from: [f32; 3], to: [f32; 3]) -> u32 {
    let mut kept = read(world);
    let id = kept.next;
    kept.next += 1;
    kept.asked.push(NavAsk { id, from, to });
    write(world, kept);
    id
}

/// The number the next [`nav_ask`] will be given.
pub fn nav_next(world: &World) -> u32 {
    read(world).next
}

/// The asks not yet answered, oldest first. Nothing is allocated for a world with none.
pub fn nav_waiting(world: &World) -> Vec<NavAsk> {
    match world.state(NAV) {
        Some(kept) if part(kept, "asked").is_some_and(|asked| !asked.is_empty()) => read(world).asked,
        _ => Vec::new(),
    }
}

/// Answers asks: each leaves the waiting ones and its path is kept until it is taken. An
/// answer to an ask that is not waiting (cancelled since) is dropped.
pub fn nav_answer(world: &mut World, answers: Vec<(u32, NavPath)>) {
    if answers.is_empty() {
        return;
    }
    let mut kept = read(world);
    for (id, path) in answers {
        let Some(at) = kept.asked.iter().position(|ask| ask.id == id) else { continue };
        kept.asked.remove(at);
        let place = kept.found.partition_point(|(found, _)| *found < id);
        kept.found.insert(place, (id, path));
    }
    write(world, kept);
}

/// What is known of ask `id`, read without changing the world: a found path stays kept.
pub fn nav_look(world: &World, id: u32) -> NavTaken {
    let kept = read(world);
    if kept.asked.iter().any(|ask| ask.id == id) {
        return NavTaken::Waiting;
    }
    match kept.found.into_iter().find(|(found, _)| *found == id) {
        Some((_, path)) => NavTaken::Found(path),
        None => NavTaken::Unknown,
    }
}

/// What is known of ask `id`. A found path is handed over and forgotten.
pub fn nav_take(world: &mut World, id: u32) -> NavTaken {
    let taken = nav_look(world, id);
    if matches!(taken, NavTaken::Found(_)) {
        nav_cancel(world, id);
    }
    taken
}

/// Forgets ask `id`, waiting or answered. False when there was no such ask.
pub fn nav_cancel(world: &mut World, id: u32) -> bool {
    let mut kept = read(world);
    let before = kept.asked.len() + kept.found.len();
    kept.asked.retain(|ask| ask.id != id);
    kept.found.retain(|(found, _)| *found != id);
    let gone = kept.asked.len() + kept.found.len() < before;
    if gone {
        write(world, kept);
    }
    gone
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ask_waits_is_answered_and_is_taken_once() {
        let mut world = World::new();
        assert!(world.state(NAV).is_none());
        assert!(nav_waiting(&world).is_empty());
        let first = nav_ask(&mut world, [1.0, 2.0, 0.0], [3.0, 4.0, 0.0]);
        let second = nav_ask(&mut world, [5.0, 6.0, 7.0], [8.0, 9.0, 10.0]);
        assert_eq!((first, second, nav_next(&world)), (1, 2, 3));
        assert_eq!(nav_take(&mut world, first), NavTaken::Waiting);
        assert_eq!(nav_waiting(&world)[1], NavAsk { id: 2, from: [5.0, 6.0, 7.0], to: [8.0, 9.0, 10.0] });
        let path = NavPath { partial: true, points: vec![[1.0, 2.0, 0.0], [2.5, 0.25, -1.0]] };
        let before = world.checksum();
        nav_answer(&mut world, vec![(first, path.clone()), (9, path.clone())]);
        assert_ne!(world.checksum(), before, "the answer is in the checksum");
        assert_eq!(nav_waiting(&world).len(), 1);
        let copy = world.clone();
        assert_eq!(nav_look(&world, first), NavTaken::Found(path.clone()));
        assert_eq!(nav_take(&mut world, first), NavTaken::Found(path.clone()));
        assert_eq!(nav_take(&mut world, first), NavTaken::Unknown);
        assert_eq!(nav_take(&mut copy.clone(), first), NavTaken::Found(path), "a snapshot holds it");
        assert!(nav_cancel(&mut world, second));
        assert!(!nav_cancel(&mut world, second));
        assert_eq!(nav_ask(&mut world, [0.0; 3], [0.0; 3]), 3, "a number is never given twice");
    }
}
