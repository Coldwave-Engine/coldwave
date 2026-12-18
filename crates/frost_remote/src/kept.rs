//! What `frost check` finds by playing the game's own run: a number a Luau script keeps in
//! `state` that is a living thing's number at every step it is kept, and is not declared
//! with `keeps_things` (`W0312`, advice: a test of a change holds such a number as a number,
//! so a thing added that moves the thing holds a landing); and a declared path that holds
//! a number that is no living thing's and not -1 (`W0313`). Nothing is written.
//!
//! A count can equal a thing's number by chance (`state.lives = 3`, slot 3 alive), so `W0312`
//! asks more: one of the numbers came there in the step its thing was made (`e = spawn(...)`
//! kept at once), or every number that came there was the number of the thing its key
//! names (`state.ball = find("ball")`). It is advice and never decides a
//! landing: a number not declared is compared as a number.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use frost_core::{Data, DataKey, World};

use crate::check::Problem;
use crate::session::Session;

/// What was seen at one path of one script's state, its list items as `*`.
#[derive(Default)]
struct Seen {
    /// Whether every number seen there was a living thing's.
    things: bool,
    /// A step and value seen there that is no thing's, for a declared path.
    stray: Option<(u64, f64)>,
    seen: bool,
    /// Whether one of them came there in the step its thing was made.
    made: bool,
    /// Whether each number that came there was the number of the thing its key names.
    own: Option<bool>,
}

/// Whether `number` is a living thing's number in `world` (`generation * 2^32 + slot`).
fn living(world: &World, number: f64) -> bool {
    if number < 0.0 || number.fract() != 0.0 || number >= 9_007_199_254_740_992.0 {
        return false;
    }
    let whole = number as u64;
    world
        .entity_at((whole & 0xFFFF_FFFF) as u32)
        .is_some_and(|entity| u64::from(entity.generation()) == whole >> 32)
}

/// Calls `each` with every number of `data`, its path (keys with dots between) and its
/// pattern (the path with each number key as `*`), both written into the two buffers
/// given, which are as they were when it returns.
fn walk(data: &Data, concrete: &mut String, pattern: &mut String, each: &mut impl FnMut(&str, &str, f64)) {
    match data {
        Data::Number(number) => each(concrete, pattern, *number),
        Data::Table(entries) => {
            let (was, pattern_was) = (concrete.len(), pattern.len());
            for (key, value) in entries {
                if was > 0 {
                    concrete.push('.');
                    pattern.push('.');
                }
                match key {
                    DataKey::Text(text) => {
                        concrete.push_str(text);
                        pattern.push_str(text);
                    }
                    DataKey::Number(number) => {
                        use std::fmt::Write;
                        let _ = write!(concrete, "{number}");
                        pattern.push('*');
                    }
                }
                walk(value, concrete, pattern, each);
                concrete.truncate(was);
                pattern.truncate(pattern_was);
            }
        }
        _ => {}
    }
}

fn matches(pattern: &str, path: &str) -> bool {
    let (pattern, path): (Vec<&str>, Vec<&str>) = (pattern.split('.').collect(), path.split('.').collect());
    pattern.len() == path.len() && pattern.iter().zip(&path).all(|(one, other)| *one == "*" || one == other)
}

/// `W0312` and `W0313` of the game at `game`, played on its recording; none for a game
/// with no recording or one that does not load.
pub fn kept_problems(game: &Path) -> Vec<Problem> {
    let Ok(mut session) = Session::load(game) else { return Vec::new() };
    let Some(steps) = session.replay().map(|replay| replay.steps) else { return Vec::new() };
    let folder = game.parent().unwrap_or(Path::new(""));
    let scripts: Vec<String> =
        session.scripts().iter().filter(|name| name.ends_with(".luau")).cloned().collect();
    // What is seen at each path pattern of each script, and whether a script declares it:
    // both by the pattern's place in `patterns`, worked out once (a run looks at every
    // number of every script's state at every step, so nothing is made again per step).
    let mut patterns: Vec<((String, String), Seen, bool)> = Vec::new();
    let mut pattern_at: HashMap<(usize, String), usize> = HashMap::new();
    // Each concrete path's pattern, and its number at the step before (`step` the step
    // it was last seen at): a number that was not there then came there now.
    let mut concrete_at: Vec<HashMap<String, (usize, f64, u64)>> = vec![HashMap::new(); scripts.len()];
    let mut alive: HashSet<frost_core::Entity> = session.world().living().collect();
    let mut walked = 0u64;
    loop {
        walked += 1;
        let steps_now = session.steps();
        let world = session.world();
        for (at, script) in scripts.iter().enumerate() {
            let Some(state) = world.state(script) else { continue };
            let (mut concrete, mut pattern) = (String::new(), String::new());
            let lookup = &mut concrete_at[at];
            walk(state, &mut concrete, &mut pattern, &mut |concrete: &str, path: &str, number: f64| {
                let known = lookup.get(concrete).copied();
                let pattern = match known {
                    Some((pattern, ..)) => pattern,
                    None => *pattern_at.entry((at, path.to_owned())).or_insert_with(|| {
                        let declared = session.game.scripts.kinds(script);
                        let is_declared = declared.iter().any(|(pattern, _)| matches(pattern, path));
                        let seen = Seen { things: true, ..Seen::default() };
                        patterns.push(((script.clone(), path.to_owned()), seen, is_declared));
                        patterns.len() - 1
                    }),
                };
                let came = known.is_none_or(|(_, was, step)| step + 1 != walked || was != number);
                let ((_, path), entry, is_declared) = &mut patterns[pattern];
                entry.seen = true;
                let thing = living(world, number);
                entry.things &= thing;
                if thing && came {
                    let entity = world.entity_at((number as u64 & 0xFFFF_FFFF) as u32).expect("living");
                    let own = world.name_of(entity).is_some_and(|name| path.rsplit('.').next() == Some(name));
                    entry.own = Some(entry.own.unwrap_or(true) && own);
                    entry.made |= !alive.contains(&entity);
                } else if came {
                    entry.own = Some(false);
                }
                if *is_declared && !thing && number != -1.0 && entry.stray.is_none() {
                    entry.stray = Some((steps_now, number));
                }
                match lookup.get_mut(concrete) {
                    Some(kept) => *kept = (pattern, number, walked),
                    None => {
                        lookup.insert(concrete.to_owned(), (pattern, number, walked));
                    }
                }
            });
        }
        alive = world.living().collect();
        if session.steps() >= steps || session.step_recorded().is_err() {
            break;
        }
    }
    let seen: BTreeMap<(String, String), Seen> =
        patterns.into_iter().map(|(key, seen, _)| (key, seen)).collect();
    let mut problems = Vec::new();
    for ((script, path), what) in seen {
        let declared = session.game.scripts.kinds(&script).iter().any(|(pattern, _)| matches(pattern, &path));
        let shown = path.replace(".*", "[...]");
        let message = match (declared, what.stray) {
            (true, Some((step, number))) => format!(
                "W0313 {script}: `state.{shown}` is declared a thing (keeps_things), and at step {step} of the game's run it holds {number}, which is no living thing's number and not -1: a landing would read it as a thing. Declare only paths that hold things, or -1 for none."
            ),
            (false, _) if what.seen && what.things && (what.made || what.own == Some(true)) => format!(
                "W0312 {script}: `state.{shown}` holds a living thing's number at every step the game's run keeps it. A test of a change holds a kept number as a number, so a thing added to a scene, which moves the things made after it to other numbers, holds the landing. If it is a thing's, add keeps_things {{ \"{path}\" }} at the top of {script}; or keep such data on the things themselves (a part of each, found with each). A number that only happens to equal one needs nothing."
            ),
            _ => continue,
        };
        let code = message[..5].to_owned();
        problems.push(Problem { error: false, code, file: Some(folder.join(&script)), line: None, message });
    }
    problems
}
