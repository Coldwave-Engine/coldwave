//! Deterministic cell residency. Immutable scene rows are supplied by the loader;
//! all decisions, ownership, holds and dormant rows live in the world's saved state.
mod rows;
use crate::{Data, Entity, Value, World};
pub use rows::stream_row;
use rows::{enter, entity, entries, get, handle, number, table};
use std::collections::{BTreeMap, BTreeSet};

/// The name the world keeps streaming's state under. A moment kept under the old name is
/// read under this one (`world/bytes.rs`).
const STATE: &str = "frost_stream";

/// One parsed cell. Coordinates and rows are sorted by the project loader.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    /// Grid coordinate, x then z (y in a 2D game).
    pub at: [i32; 2],
    /// Scene names and component rows. Static things precede bodies.
    pub things: Vec<(String, Data)>,
}

/// The game's grid and its residency rules.
#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    /// Positive cell width in world units.
    pub size: f64,
    /// Square distance in cells at which cells enter.
    pub load: u32,
    /// Square distance beyond which cells leave; at least `load`.
    pub drop: u32,
    /// Names of persistent scene things. Empty means the lowest Camera.
    pub followers: Vec<String>,
    /// Maximum things entered in one step. Each cell must fit this budget.
    pub budget: usize,
    /// Parsed scene contents, ordered by coordinate.
    pub cells: Vec<Cell>,
}

/// Counters from one streaming boundary. `ready` gates physics until required ground exists.
#[derive(Default, Debug)]
pub struct StreamStep {
    /// Resident cells.
    pub cells: usize,
    /// Things entered this step.
    pub entered: usize,
    /// Every requested cell is resident.
    pub ready: bool,
}

fn key(at: [i32; 2]) -> String {
    format!("{},{}", at[0], at[1])
}
fn point(size: f64, x: f64, z: f64) -> Result<[i32; 2], String> {
    let a = libm::floor(x / size);
    let b = libm::floor(z / size);
    if !a.is_finite()
        || !b.is_finite()
        || a < i32::MIN as f64
        || a > i32::MAX as f64
        || b < i32::MIN as f64
        || b > i32::MAX as f64
    {
        return Err("E0577 streaming needs finite positions within the grid's i32 coordinates; move the follower inside that range".into());
    }
    Ok([a as i32, b as i32])
}
fn position(world: &World, e: Entity, size: f64) -> Result<[i32; 2], String> {
    let p = world.place(e).ok_or("E0577 a streaming follower needs a Transform; give it one")?;
    let three = world.component("Transform").is_some_and(|c| world.field(c, "z").is_some());
    point(size, p.at[0], p.at[if three { 2 } else { 1 }])
}
fn near(a: [i32; 2], b: [i32; 2], radius: u32) -> bool {
    a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])) <= radius
}
fn map(data: Option<&Data>) -> BTreeMap<String, Data> {
    data.into_iter().flat_map(entries).map(|(k, v)| (k.to_owned(), v.clone())).collect()
}
fn event(world: &mut World, name: &str, cell: &str) {
    let id = world.declare_event(name);
    world.send(id, None, Some(Value::Str(cell.to_owned())));
}

impl Stream {
    /// Checks that the current base scene supplies every follower, without entering cells.
    pub fn validate(&self, world: &World) -> Result<(), String> {
        self.centres(world).map(|_| ())
    }

    fn centres(&self, world: &World) -> Result<Vec<[i32; 2]>, String> {
        let mut followers = Vec::new();
        if self.followers.is_empty() {
            let e = world
                .component("Camera")
                .and_then(|c| world.entities(c).filter(|e| world.place(*e).is_some()).min())
                .ok_or("E0577 streaming has no camera; add one or name followers in [stream]")?;
            followers.push(position(world, e, self.size)?);
        } else {
            for name in &self.followers {
                let e = world.named(name).ok_or_else(|| {
                    format!("E0577 streaming follower `{name}` is absent; keep it in the base scene")
                })?;
                followers.push(position(world, e, self.size)?);
            }
        }
        Ok(followers)
    }

    /// Starts a fresh residency state. Scene changes reset cells and their deltas.
    pub fn reset(&self, world: &mut World) {
        world.set_state(
            STATE,
            table([
                ("size".into(), Data::Number(self.size)),
                ("known".into(), table(self.cells.iter().map(|c| (key(c.at), Data::Bool(true))))),
            ]),
        );
    }

    /// Runs after input and before physics. File readiness never selects a cell.
    pub fn step(&self, world: &mut World) -> Result<StreamStep, String> {
        let mut state = map(world.state(STATE));
        let mut active = map(state.get("active"));
        let mut saved = map(state.get("saved"));
        let holds = map(state.get("holds"));
        let mut escaped = map(state.get("escaped"));
        let owned: BTreeSet<_> =
            active.values().flat_map(entries).filter_map(|(_, h)| entity(h, world)).collect();
        for e in world.living() {
            let parent = world.named(world.parent_name(e));
            let connected = !world.parent_name(e).is_empty()
                && (owned.contains(&e) || parent.is_some_and(|p| owned.contains(&p)));
            let joint = world.component("Joint").filter(|c| world.has(e, *c));
            let attached = joint.is_some_and(|c| ["from", "to"].iter().any(|field| {
                matches!(world.get(e, c, field), Ok(Value::Str(name)) if world.named(&name).is_some_and(|e| owned.contains(&e)))
            }));
            let forbidden = owned.contains(&e)
                && ["Joint", "Node"]
                    .iter()
                    .any(|name| world.component(name).is_some_and(|c| world.has(e, c)));
            if connected || attached || forbidden {
                return Err("E0576 cell-owned things cannot be parented or jointed; keep connected things in the base scene".into());
            }
        }
        let followers = self.centres(world)?;
        // Ownership leaves a cell as soon as a thing crosses its boundary. It never
        // becomes another cell's property, and the original row becomes a tombstone.
        for cell in &self.cells {
            let k = key(cell.at);
            let Some(members) = active.get_mut(&k) else { continue };
            let mut kept = map(Some(members));
            let mut delta = map(saved.get(&k));
            for (name, h) in entries(members) {
                let Some(e) = entity(h, world) else { continue };
                if world.place(e).is_some() && position(world, e, self.size)? != cell.at {
                    escaped.insert(name.to_owned(), h.clone());
                    kept.remove(name);
                    delta.insert(name.to_owned(), Data::Bool(false));
                }
            }
            *members = table(kept);
            saved.insert(k, table(delta));
        }
        // Promoted bodies retain their destination and its immediate neighbours, even
        // away from the camera, so they cannot lose ground underneath them.
        escaped.retain(|_, h| entity(h, world).is_some());
        let mut guarded: Vec<_> = escaped
            .values()
            .filter_map(|h| entity(h, world))
            .map(|e| position(world, e, self.size))
            .collect::<Result<_, _>>()?;
        if let Some(body) = world.component("Body") {
            for e in world.entities(body).filter(|e| !owned.contains(e)) {
                if world.place(e).is_some() {
                    guarded.push(position(world, e, self.size)?);
                }
            }
        }
        let mut wanted = BTreeSet::new();
        for cell in &self.cells {
            let k = key(cell.at);
            let radius = if active.contains_key(&k) { self.drop } else { self.load };
            if holds.contains_key(&k)
                || followers.iter().any(|p| near(*p, cell.at, radius))
                || guarded.iter().any(|p| near(*p, cell.at, 1))
            {
                wanted.insert(k);
            }
        }
        for cell in &self.cells {
            let k = key(cell.at);
            if wanted.contains(&k) {
                continue;
            }
            let Some(members) = active.remove(&k) else { continue };
            let mut delta = map(saved.get(&k));
            for (name, h) in entries(&members) {
                let row = match entity(h, world) {
                    Some(e) => {
                        let row = stream_row(world, e);
                        world.despawn(e);
                        row
                    }
                    None => Data::Bool(false),
                };
                delta.insert(name.to_owned(), row);
            }
            saved.insert(k.clone(), table(delta));
            event(world, "cell.leave", &k);
        }
        let mut result = StreamStep { ready: true, ..Default::default() };
        for cell in &self.cells {
            let k = key(cell.at);
            if !wanted.contains(&k) || active.contains_key(&k) {
                continue;
            }
            let delta = saved.get(&k);
            let rows: Vec<_> = cell
                .things
                .iter()
                .filter_map(|(name, original)| {
                    let row = delta.and_then(|d| get(d, name)).unwrap_or(original);
                    (!matches!(row, Data::Bool(false))).then_some((name, row))
                })
                .collect();
            if result.entered + rows.len() > self.budget {
                result.ready = false;
                break;
            }
            // Check every name before entering anything from this cell.
            if let Some((name, _)) = rows.iter().find(|(name, _)| world.named(name).is_some()) {
                let problem =
                    format!("E0578 cell thing `{name}` already exists; use a unique name for spawned things");
                state.insert("active".into(), table(active));
                state.insert("saved".into(), table(saved));
                state.insert("escaped".into(), table(escaped));
                state.insert("ready".into(), Data::Bool(false));
                world.set_state(STATE, table(state));
                return Err(problem);
            }
            let mut members = BTreeMap::new();
            for (name, row) in rows {
                let e = enter(world, name, row)?;
                members.insert(name.clone(), handle(e));
                result.entered += 1;
            }
            active.insert(k.clone(), table(members));
            event(world, "cell.enter", &k);
        }
        result.cells = active.len();
        state.insert("active".into(), table(active));
        state.insert("saved".into(), table(saved));
        state.insert("escaped".into(), table(escaped));
        state.insert("ready".into(), Data::Bool(result.ready));
        world.set_state(STATE, table(state));
        Ok(result)
    }
}

/// Whether the cell at a world position is fully resident. False without a stream.
pub fn stream_loaded(world: &World, x: f64, z: f64) -> Result<bool, String> {
    if !x.is_finite() || !z.is_finite() {
        return Err("E0577 query a finite streaming position".into());
    }
    let Some(state) = world.state(STATE) else { return Ok(false) };
    let at = key(point(number(get(state, "size")), x, z)?);
    Ok(get(state, "active").and_then(|d| get(d, &at)).is_some())
}

/// Holds or releases the cell at a world position. Takes effect at the next boundary.
pub fn stream_hold(world: &mut World, x: f64, z: f64, on: bool) -> Result<(), String> {
    let mut state = map(world.state(STATE));
    if state.is_empty() {
        return Err("E0579 this game has no [stream]; declare a grid before holding cells".into());
    }
    let at = key(point(number(state.get("size")), x, z)?);
    if state.get("known").and_then(|d| get(d, &at)).is_none() {
        return Err(format!("E0579 no streaming cell at {at}; declare that cell before holding it"));
    }
    let mut holds = map(state.get("holds"));
    if on {
        holds.insert(at, Data::Bool(true));
    } else {
        holds.remove(&at);
    }
    state.insert("holds".into(), table(holds));
    world.set_state(STATE, table(state));
    Ok(())
}

/// The same saved state scripts and the protocol observe; includes dormant deltas.
pub fn stream_state(world: &World) -> Option<&Data> {
    world.state(STATE)
}
