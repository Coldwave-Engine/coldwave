//! What a C# script asks of the engine while its step runs: the script API Luau has,
//! through one function (`dotnet.rs` hands it to C#; `dotnet/lib/Calls.cs` calls it),
//! each question a number from [`Op`].
//!
//! A step is lent the world's own columns, so nothing may change the world's shape while
//! it runs: a column that grew would move under the spans C# holds. So a call reads the
//! world as it is and writes nothing of it. What changes the world (`spawn`, `despawn`,
//! `set`, `send`, `tween`, `ui.focus`, a scene) is written down here, in the order it was
//! asked, and done when the script's step returns, before the next script's step: the
//! world then goes through the very changes, in the very order, that the same calls in a
//! Luau script make, and so the same slots, the same checksum. What is only heard (sounds,
//! music) is kept for the host to hand on, as Luau's is. The random source is the world's:
//! the step is handed a copy, which goes back into the world when the step returns.
//!
//! A thing a step makes is not in the world until the step returns: what `Spawn` and
//! `Tween` give is a thing to come (a `Thing` whose `Place` is below 0), which `Set`,
//! `Despawn` and the other calls that write take, and which the struct the script keeps
//! holds as the thing it became. Columns do not have it yet (`Row` gives -1), and `Get`
//! and `Has` say what to do instead.
//!
//! ABI v2 writes: `{ u16 op, u16 kind, u32 handle, f64 place, f64 uses,
//! f64 a, f64 b, f64 c, u32 text, u32 line, u32 order, u32 column,
//! f64 d, f64 e, f64 f, f64 g }` (96 bytes, eight-byte aligned).
//! `d` through `g` complete Place's seven values. Text is an offset in a per-step
//! UTF-16 arena: u32 text count, then u32 length and units for each text; u32 values
//! occupy two units, low first. UINT_MAX means no text. Set's handle is a field key;
//! a creating call's is its future-entity ordinal. Other numbers follow Calls::run.
//! Runtime drains after Step/OnScene, including throws, while it still holds the
//! world and before lent.give_back. Only spatial reads drain early:
//! they promise to see queued writes. Legacy calls carry order and the coming count
//! in numbers[14..16], reserved from the 14 argument/result slots. Changes from both
//! paths are applied in stable sequence order. Despawn stays synchronous to preserve
//! its bool for stale and duplicate requests. Tween keeps its ten-value legacy path.

use super::values::{fitted, value};
use crate::lent::Lent;

mod apply;
pub(crate) use apply::apply;
mod interface;
mod kept;
mod loops;
mod mesh;
mod more;
mod nav;
mod pending;
pub(crate) mod queue;
#[cfg(feature = "fusion")]
mod sites;

use frost_core::{
    quat, ComponentId, Entity, InputFrame, InputMap, PlayerId, Rng, SoundRequest, Value, World,
};

/// How many calls there are: what a script compiled ahead of time was compiled against.
pub(crate) const COUNT: i32 = 93;

/// The typed entries and their routines-table layout; since 3, a script's static fields
/// cross as their numbers' bits (`Calls.Hand`, [`Calls::given`]), not as text.
pub(crate) const ABI: i32 = 3;

/// The call by which a script's generated code hands out what its static fields hold.
pub(crate) const STATICS: i32 = 84;

/// The counter of steps whose static fields the checking mode walked twice, the fast walk
/// held to the reflection walk (`lent::checking_kept`; `dotnet/Fusion.Kept.cs`, `Keep`).
pub(crate) const KEPT_CHECKED: &str = "csharp.kept.checked";

/// How many numbers go each way in one call: the most a call takes or gives.
pub(crate) const ROOM: usize = 16;

#[cfg(any(test, feature = "dotnet"))]
pub(crate) mod ops;
#[cfg(test)]
use ops::OPS;

/// A thing as a call names it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Target {
    /// A thing of the world.
    Real(Entity),
    /// The `n`th thing this step made, which the world gets when the step returns.
    Coming(u32),
}

/// A change to the world, done when the step returns.
#[derive(Clone, Debug)]
pub(crate) enum Change {
    StreamHold(f64, f64, bool),
    /// `Input.Capture`: a player's pointer asked to be captured, or let go.
    Capture(PlayerId, bool),
    Spawn {
        components: Vec<ComponentId>,
        name: Option<String>,
    },
    Despawn(Target),
    Set {
        thing: Target,
        component: ComponentId,
        field: String,
        value: Value,
    },
    SetKey {
        thing: Target,
        key: u32,
        value: Value,
    },
    Send {
        event: String,
        thing: Option<Target>,
        value: Option<Value>,
    },
    Tween {
        values: Vec<Value>,
        target: Target,
    },
    Focus(Target),
    /// `World.Timer`: a `Tween` of no field, about a thing or none.
    Timer {
        values: Box<[Value; 10]>,
        about: Option<Target>,
    },
    /// A push: `by` added to a `Body` field as it is when the step returns.
    Add {
        thing: Target,
        component: ComponentId,
        field: &'static str,
        by: f32,
    },
    /// `Physics.Pause`.
    Pause(bool),
    /// `Frame.Background`: the colour behind everything from now on.
    Background(f64),
    /// `World.Emit`: a burst of an emitter's specks (`frost_core::emit`).
    Emit {
        thing: Target,
        count: f64,
    },
    /// `Nav.Request`: a path asked for, from a point to a point.
    NavAsk([f32; 3], [f32; 3]),
    /// `Nav.Path` of a path found, and `Nav.Cancel`: the ask is forgotten.
    NavForget(u32),
    /// `Mesh.Make` and `Mesh.Rewrite`.
    Mesh(Box<mesh::Meshed>),
}

/// What one game's C# scripts are given and ask for, kept between steps so a step
/// allocates little.
#[derive(Default)]
pub(crate) struct Calls {
    /// What the script that just ran said its static fields hold (the run of numbers whose
    /// text the world keeps, `Data::Numbers`), and what the one about to run is to put back
    /// first (`fresh`: as they were before any step).
    pub(crate) statics: Option<Vec<f64>>,
    pub(crate) statics_back: Option<String>,
    /// Whether the world keeps the last run the script handed out, as it was handed; and what
    /// its generated code said of the run it hands out now (`statics.rs`, `Handed`).
    pub(crate) statics_held: bool,
    pub(crate) statics_how: f64,
    pub(crate) frame: Option<InputFrame>,
    pub(crate) checksum: Option<u64>,
    /// The step before's input, which `Input.JustPressed` holds this step's against.
    pub(crate) before: Option<InputFrame>,
    pub(crate) map: InputMap,
    pub(crate) bindings: Vec<frost_core::InputKey>,
    /// The world's random source while a step runs.
    pub(crate) rng: Option<Rng>,
    /// What a step Fusion compiled asked to change, written down as .NET's library writes
    /// it down (`calls/pending.rs`).
    pub(crate) pending: pending::Pending,
    /// The changes asked for, each with the line that asked: done when the step returns.
    pub(crate) changes: Vec<(Change, u32, u32)>,
    /// How many things this step made.
    pub(crate) coming: u32,
    /// Sequence shared by managed records and synchronous calls.
    pub(crate) order: u32,
    pub(crate) sounds: Vec<SoundRequest>,
    pub(crate) sound_id: u64,
    /// The lists the script that runs keeps, by its kept fields' places (none for a field
    /// that is no list): as the world has them before the step, and as the step left them.
    pub(crate) kept: Vec<Vec<f64>>,
    pub(crate) scene: Option<(String, u32)>,
    pub(crate) current: String,
    pub(crate) size: (f32, f32),
    /// The frame's safe insets: what `Frame.Safe()` answers.
    pub(crate) safe: [f32; 4],
    /// What the game asks of the display: `Frame.Fps` and `Frame.Scale`.
    pub(crate) display: frost_core::Display,
    /// The project's quality tiers: what `Frame.Tier` asks among.
    pub(crate) tiers: Vec<(String, frost_core::Display)>,
    pub(crate) measure: Option<std::rc::Rc<dyn frost_core::TextMeasure>>,
    /// How far a sound played at a thing is heard (`[sound]`); None is `frost_core::HEARING`.
    pub(crate) hearing: Option<(f32, f32)>,
    pub(crate) tuning: Vec<(String, f64)>,
    /// Why the last call failed.
    pub(crate) failure: String,
    /// Each old name a script used, once, as the `W0314` that names the new one.
    pub(crate) renamed: Vec<String>,
    /// What answers the physics' questions, when the game has physics.
    pub(crate) queries: Option<std::rc::Rc<dyn frost_core::Queries>>,
    /// How long the step that runs is, in seconds: what `Physics.Force` pushes for.
    pub(crate) seconds: f32,
    /// What the last question that answers many things found: `Physics.Overlap`'s.
    pub(crate) listed: Vec<Entity>,
    /// What scripts printed, with the file and line of each `World.Print`, while the host
    /// keeps that (`CsharpHost::keep_prints`).
    pub(crate) printed: Option<Vec<crate::Printed>>,
    /// The game's C# files, scripts and libraries, as the project names them: what a
    /// `World.Print`'s file is named as.
    pub(crate) files: Vec<String>,
    /// What keeps the game's saves, when the game was given somewhere to keep them.
    pub(crate) saves: Option<std::rc::Rc<dyn frost_core::Saves>>,
    /// While a step that may run again runs (`fusion_again.rs`), what each save slot it
    /// wrote held before it first did.
    pub(crate) saves_kept: Option<Vec<(String, Option<frost_core::Data>)>>,
    /// The project's data files, each by its name with its values.
    pub(crate) data: Vec<(String, frost_core::Data)>,
    /// What answers `Ground.At`, in a 3D game.
    pub(crate) grounds: Option<std::rc::Rc<dyn frost_core::Grounds>>,
    /// What the scripts asked of the network, for the host to hand on.
    pub(crate) net_asked: Vec<frost_core::NetRequest>,
    /// Where this machine stands with the network, as the host was last told.
    pub(crate) net: frost_core::NetState,
    /// The site of the call being answered (0 for none), and what each site's first call
    /// gave (`calls/sites.rs`): a step Fusion compiled's alone, so a game on .NET links none.
    #[cfg(feature = "fusion")]
    pub(crate) site: usize,
    #[cfg(feature = "fusion")]
    pub(crate) sites: Vec<Option<sites::Site>>,
    /// Room for the bytes of a page's call from a site, kept to be used again.
    #[cfg(feature = "fusion")]
    pub(crate) lent: Vec<u8>,
    /// The engine calls and queued writes the script made since the host last took it:
    /// its work, the same on every machine (`csharp_work`), as Luau's loop turns are.
    pub(crate) work: u64,
}

/// What a call gives back besides its numbers.
pub(crate) enum Answer {
    Numbers,
    Text(String),
}

pub(super) type Asked = Result<Answer, String>;

/// The most sounds kept between two collections, as for Luau.
const MOST_SOUNDS: usize = 256;

fn component(world: &World, name: &str) -> Result<ComponentId, String> {
    world.component(name).ok_or_else(|| {
        let mut declared: Vec<&str> = world.components().map(|c| world.schema(c).name()).collect();
        declared.sort_unstable();
        let meant = frost_core::meant::did_you_mean(name, declared.iter().copied());
        format!("no component is named \"{name}\".{meant} Declared components: {}.", declared.join(", "))
    })
}

/// Whether the path a call was compiled from (`[CallerFilePath]`: the game's own file, or
/// the copy that was compiled) is the game's file `name`: its whole name at the path's end,
/// or, failing that, its file's name.
fn named(path: &str, name: &str) -> bool {
    let path = path.replace('\\', "/");
    path.ends_with(&format!("/{name}")) || path == name
}

/// The thing two numbers name: `Place` and `Uses` of a `Thing`. `None` for no thing, and
/// for one that is gone.
pub(super) fn thing(world: &World, place: f64, uses: f64) -> Option<Target> {
    if place < 0.0 {
        return Some(Target::Coming((-place - 1.0) as u32));
    }
    if place < 1.0 {
        return None;
    }
    let entity = world.entity_at(place as u32 - 1)?;
    (f64::from(entity.generation()) == uses).then_some(Target::Real(entity))
}

/// A thing of the world, as two numbers; a thing to come is its place below 0.
pub(crate) fn numbers_of(target: Option<Target>) -> [f64; 2] {
    match target {
        None => [0.0, 0.0],
        Some(Target::Real(entity)) => [f64::from(entity.index()) + 1.0, f64::from(entity.generation())],
        Some(Target::Coming(n)) => [-(f64::from(n) + 1.0), 0.0],
    }
}

pub(super) fn real(world: &World, numbers: &[f64], call: &str) -> Result<Entity, String> {
    match thing(world, numbers[0], numbers[1]) {
        Some(Target::Real(entity)) => Ok(entity),
        Some(Target::Coming(_)) => Err(format!(
            "`{call}` was given a thing this step made, which is in the world only when the step returns: ask on the next step"
        )),
        None if numbers[0] == 0.0 => Err(format!("`{call}` was given no thing (`Thing.None`)")),
        None => Err(format!("`{call}` was given a thing that is gone")),
    }
}

pub(super) fn writable(world: &World, numbers: &[f64], call: &str) -> Result<Target, String> {
    match thing(world, numbers[0], numbers[1]) {
        Some(target) => Ok(target),
        None if numbers[0] == 0.0 => Err(format!("`{call}` was given no thing (`Thing.None`)")),
        None => Err(format!("`{call}` was given a thing that is gone")),
    }
}

/// The schema's default of a field: what the field holds on a thing that has not the
/// component yet, to check a value against.
fn default_of(world: &World, component: ComponentId, field: &str) -> Result<Value, String> {
    let schema = world.schema(component);
    let found = schema.fields().iter().find(|known| known.name == field);
    found.map(|known| known.default.clone()).ok_or_else(|| {
        let names: Vec<&str> = schema.fields().iter().map(|known| known.name.as_str()).collect();
        let meant = frost_core::meant::did_you_mean(field, names.iter().copied());
        format!("`{}` has no field \"{field}\".{meant} Its fields: {}.", schema.name(), names.join(", "))
    })
}

fn level(call: &str, what: &str, given: f64, (least, most): (f64, f64)) -> Result<f32, String> {
    if (least..=most).contains(&given) {
        return Ok(given as f32);
    }
    Err(format!("`{call}` was given a {what} of {given}, but a {what} is a number from {least} to {most}"))
}

impl Calls {
    fn hear(&mut self, request: SoundRequest) -> Asked {
        if self.sounds.len() >= MOST_SOUNDS {
            return Err(format!(
                "more than {MOST_SOUNDS} sounds were asked for in one step. Play a sound when something happens, not on every step"
            ));
        }
        self.sounds.push(request);
        Ok(Answer::Numbers)
    }

    pub(super) fn change(&mut self, change: Change, line: u32) {
        self.changes.push((change, line, self.order));
    }

    fn action(&self, player: f64, name: &str) -> Result<(PlayerId, frost_core::ActionId), String> {
        let player = self.player(player)?;
        let action = self.map.action(name).ok_or_else(|| {
            format!("no input action is named \"{name}\". Check the spelling against the game's input map")
        })?;
        Ok((player, action))
    }

    /// One of the game's players, counted from 0, or the error that says how many it has.
    fn player(&self, player: f64) -> Result<PlayerId, String> {
        let frame = self.frame.as_ref().ok_or("input is read inside a step")?;
        let players = frame.players();
        if player.fract() != 0.0 || !(0.0..f64::from(players)).contains(&player) {
            return Err(format!(
                "there is no player {player}. This game has {players}, counted from 0. The project file sets how many with `players` under `[input]`"
            ));
        }
        Ok(PlayerId(player as u8))
    }

    fn random(&mut self, numbers: &mut [f64]) -> Asked {
        let rng = self.rng.as_mut().ok_or("the random source is drawn from inside a step")?;
        let (low, high) = match numbers[0] as i32 {
            0 => {
                numbers[0] = f64::from(rng.next_f32());
                return Ok(Answer::Numbers);
            }
            1 => (1.0, numbers[1]),
            _ => (numbers[1], numbers[2]),
        };
        let span = high - low + 1.0;
        if low.fract() != 0.0 || high.fract() != 0.0 || !(1.0..=f64::from(u32::MAX)).contains(&span) {
            return Err("`World.Random(m, n)` needs whole numbers with m <= n. Call `World.Random()` for a number from 0 to 1".to_owned());
        }
        numbers[0] = low + f64::from(rng.below(span as u32));
        Ok(Answer::Numbers)
    }

    /// Answers one call. `numbers` holds what was given and takes what is given back;
    /// `line` is the script's line that called, for the changes it writes down.
    pub(crate) fn run(
        &mut self,
        world: &World,
        op: i32,
        numbers: &mut [f64],
        texts: &[String],
        line: u32,
    ) -> Asked {
        self.answer(world, None, op, numbers, texts, line)
    }

    /// The texts a call gives, `units` cut by `lengths`; but what a script's static fields
    /// hold (`STATICS`) is handed by its generated code (`Calls.Hand` in
    /// `dotnet/lib/Calls.cs`) as a run of numbers, one text of their bits, four units a
    /// number: read as bits into [`Calls::statics`], never written out or parsed as text.
    pub(crate) fn given(&mut self, op: i32, units: &[u16], lengths: &[i32]) -> Vec<String> {
        if op == STATICS {
            let number = |q: &[u16; 4]| {
                f64::from_bits(
                    u64::from(q[0]) | u64::from(q[1]) << 16 | u64::from(q[2]) << 32 | u64::from(q[3]) << 48,
                )
            };
            self.statics = Some(units.as_chunks::<4>().0.iter().map(number).collect());
            return Vec::new();
        }
        let mut at = 0;
        let cut = |length: &i32| {
            let length = (*length).max(0) as usize;
            at += length;
            String::from_utf16_lossy(&units[at - length..at])
        };
        lengths.iter().map(cut).collect()
    }

    /// [`Calls::run`] while a step runs: `lent` is the step's loan, where a true or false
    /// the step's span wrote is until the step returns.
    pub(crate) fn answer(
        &mut self,
        world: &World,
        lent: Option<&Lent>,
        op: i32,
        numbers: &mut [f64],
        texts: &[String],
        line: u32,
    ) -> Asked {
        #[cfg(feature = "fusion")]
        if let Some(asked) = self.pend(world, op, numbers, texts, line) {
            return asked;
        }
        self.work += 1;
        let text = |at: usize| texts.get(at).map_or("", String::as_str);
        let four = |numbers: &mut [f64], q: [f64; 4]| {
            numbers[..4].copy_from_slice(&q);
            Ok(Answer::Numbers)
        };
        match op {
            0 => Ok(Answer::Text(self.failure.clone())),
            // What the script's static fields hold, by value, handed out after a step for
            // the world to keep, and asked back before one (`lent.rs`, `Keeping`). The
            // engine's generated code asks these, not the script: they are no work of its.
            // The run came as its bits, which [`Calls::given`] read.
            STATICS => {
                self.work -= 1;
                // What the generated code did to give the run (`dotnet/Fusion.Kept.cs`, `Keep`).
                if numbers[0] == 1.0 {
                    frost_profile::count(KEPT_CHECKED, 1);
                }
                self.statics_how = numbers[2];
                Ok(Answer::Numbers)
            }
            85 => {
                self.work -= 1;
                // And whether the world keeps the last run as it was handed out, and whether
                // to check the walk (`lent::checking_kept`).
                numbers[0] = f64::from(u8::from(self.statics_held));
                numbers[1] = f64::from(u8::from(crate::lent::checking_kept()));
                Ok(Answer::Text(self.statics_back.clone().unwrap_or_default()))
            }
            76 => {
                let part = component(world, text(0))?;
                let key = if numbers[0] != 0.0 {
                    world.component_key(part)
                } else {
                    default_of(world, part, text(1))?;
                    world.field_key(part, text(1))
                };
                // A very large schema keeps the ordinary path, never a truncated key.
                numbers[0] = f64::from(key.unwrap_or(u32::MAX));
                Ok(Answer::Numbers)
            }
            1 => {
                let found = world.named(text(0)).map(Target::Real);
                numbers[..2].copy_from_slice(&numbers_of(found));
                Ok(Answer::Numbers)
            }
            2 => {
                // No component named: whether the thing is there at all (a job's owner, `lib/Job.cs`).
                let component = if text(0).is_empty() { None } else { Some(component(world, text(0))?) };
                numbers[0] = match thing(world, numbers[0], numbers[1]) {
                    Some(Target::Real(entity)) => {
                        f64::from(u8::from(component.is_none_or(|component| world.has(entity, component))))
                    }
                    Some(Target::Coming(_)) => {
                        return Err(real(world, &[-1.0, 0.0], "World.Has").unwrap_err());
                    }
                    None => 0.0,
                };
                Ok(Answer::Numbers)
            }
            3 => {
                let entity = real(world, numbers, "World.Get")?;
                if let Some(read) = self.site_number(world, entity, text(0), text(1)) {
                    numbers[0] = read;
                    return Ok(Answer::Numbers);
                }
                let component = component(world, text(0))?;
                default_of(world, component, text(1))?;
                let read = world
                    .get(entity, component, text(1))
                    .map_err(|_| format!("the thing has no `{}`: give it the component first", text(0)))?;
                Ok(match read {
                    Value::F32(x) => {
                        numbers[0] = f64::from(x);
                        Answer::Numbers
                    }
                    Value::I32(x) => {
                        numbers[0] = f64::from(x);
                        Answer::Numbers
                    }
                    Value::F64(x) => {
                        numbers[0] = x;
                        Answer::Numbers
                    }
                    Value::U32(x) => {
                        numbers[0] = f64::from(x);
                        Answer::Numbers
                    }
                    Value::Bool(on) => {
                        // One the step is lent is in the step's copy, not in the world's column.
                        let field = world.schema(component).field_index(text(1)).zip(lent);
                        let staged =
                            field.and_then(|(field, lent)| lent.truth(world, entity, component, field));
                        numbers[0] = f64::from(u8::from(staged.unwrap_or(on)));
                        Answer::Numbers
                    }
                    Value::Str(text) => Answer::Text(text),
                })
            }
            4 => {
                let target = writable(world, numbers, "World.Set")?;
                let component = component(world, text(0))?;
                let field = text(1).to_owned();
                let now = default_of(world, component, &field)?;
                if let Target::Real(entity) = target {
                    if !world.has(entity, component) {
                        return Err(format!("the thing has no `{}`: give it the component first", text(0)));
                    }
                }
                let given = value(numbers[2], numbers[3], texts.get(2))?;
                let value = fitted(given, numbers[3], &now, &field)?;
                self.change(Change::Set { thing: target, component, field, value }, line);
                Ok(Answer::Numbers)
            }
            5 => {
                // The first text is the name, or empty for none; the others are components.
                let components =
                    texts.iter().skip(1).map(|name| component(world, name)).collect::<Result<Vec<_>, _>>()?;
                let name = Some(text(0).to_owned()).filter(|name| !name.is_empty());
                if let Some(name) = &name {
                    let taken_now = world.named(name).is_some();
                    let taken_here = self.changes.iter().any(|(change, _, _)| {
                        matches!(change, Change::Spawn { name: Some(other), .. } if other == name)
                    });
                    if taken_now || taken_here {
                        return Err(format!(
                            "E0006 a living thing is already named \"{name}\": a name is one thing's"
                        ));
                    }
                }
                self.change(Change::Spawn { components, name }, line);
                self.coming += 1;
                numbers[..2].copy_from_slice(&numbers_of(Some(Target::Coming(self.coming - 1))));
                Ok(Answer::Numbers)
            }
            6 => {
                let target = thing(world, numbers[0], numbers[1]);
                let asked = self
                    .changes
                    .iter()
                    .any(|(change, _, _)| matches!(change, Change::Despawn(t) if Some(*t) == target));
                numbers[0] = match target {
                    Some(target) if !asked => {
                        self.change(Change::Despawn(target), line);
                        1.0
                    }
                    _ => 0.0,
                };
                Ok(Answer::Numbers)
            }
            7 => {
                let target =
                    if numbers[0] != 0.0 { Some(writable(world, numbers, "World.Send")?) } else { None };
                let value = match numbers[2] as i32 {
                    -1 => None,
                    kind => Some(value(f64::from(kind), numbers[3], texts.get(1))?),
                };
                self.change(Change::Send { event: text(0).to_owned(), thing: target, value }, line);
                Ok(Answer::Numbers)
            }
            8 | 9 => {
                let name = self.event_named(text(0), line);
                let mut queued = world.events().iter().filter(|event| world.event_name(event.id) == name);
                if op == 8 {
                    numbers[0] = queued.count() as f64;
                    return Ok(Answer::Numbers);
                }
                let at = numbers[0];
                let event = queued.nth(at as usize).filter(|_| at >= 0.0).ok_or_else(|| {
                    format!("there is no event \"{name}\" number {at} this step: `Events.Count` says how many there are")
                })?;
                numbers[..2].copy_from_slice(&numbers_of(event.entity.map(Target::Real)));
                numbers[2..4].copy_from_slice(&numbers_of(event.other.map(Target::Real)));
                let (kind, number, said) = match &event.value {
                    None => (-1.0, 0.0, None),
                    Some(Value::F32(x)) => (0.0, f64::from(*x), None),
                    Some(Value::I32(x)) => (0.0, f64::from(*x), None),
                    Some(Value::F64(x)) => (0.0, *x, None),
                    Some(Value::U32(x)) => (0.0, f64::from(*x), None),
                    Some(Value::Bool(on)) => (1.0, f64::from(u8::from(*on)), None),
                    Some(Value::Str(text)) => (2.0, 0.0, Some(text.clone())),
                };
                (numbers[4], numbers[5]) = (kind, number);
                Ok(said.map_or(Answer::Numbers, Answer::Text))
            }
            10 => self.random(numbers),
            11 | 12 => {
                let (player, action) = self.action(numbers[0], text(0))?;
                let frame = self.frame.as_ref().ok_or("input is read inside a step")?;
                numbers[0] = if op == 11 {
                    f64::from(frame.get(player, action))
                } else {
                    f64::from(u8::from(frame.held(player, action)))
                };
                Ok(Answer::Numbers)
            }
            77..=79 => self.loop_call(world, op, numbers, text(0)),
            80 => self.kept_asked(numbers),
            13 => {
                let volume = level("Sound.Play", "volume", numbers[0], (0.0, 1.0))?;
                let mut pitch = level("Sound.Play", "pitch", numbers[1], (0.25, 4.0))?;
                let vary = level("Sound.Play", "vary", numbers[2], (0.0, 1.0))?;
                if vary > 0.0 {
                    let drawn = self.rng.as_mut().ok_or("a sound is played inside a step")?.next_f32();
                    pitch = (pitch * (1.0 + vary * (2.0 * drawn - 1.0))).clamp(0.25, 4.0);
                }
                let at = match numbers[3] {
                    0.0 => None,
                    _ => Some(real(world, &numbers[3..5], "Sound.Play")?),
                };
                let x = (numbers[5] != 0.0).then_some(numbers[6] as f32);
                if at.is_some() && x.is_some() {
                    return Err("`Sound.Play` was given both `at` and `x`. Give one of them".to_owned());
                }
                let own = |at: usize, key: &str| match numbers[at] != 0.0 {
                    false => Ok(None),
                    true if numbers[at + 1].is_finite() && numbers[at + 1] >= 0.0 => {
                        Ok(Some(numbers[at + 1] as f32))
                    }
                    true => Err(format!(
                        "`Sound.Play` needs `{key}` to be a distance in metres: a number, 0 or more"
                    )),
                };
                let hearing = crate::rules::heard(self.hearing, (own(7, "near")?, own(9, "far")?))?;
                let (pan, gain) = crate::rules::placed_in(world, self.size.0, hearing, at, x)?;
                let volume = volume * gain;
                self.hear(SoundRequest::Play { name: text(0).to_owned(), volume, pitch, pan })
            }
            14 => self.hear(SoundRequest::Volume(level("Sound.Volume", "volume", numbers[0], (0.0, 1.0))?)),
            15 => self.hear(SoundRequest::EffectsVolume(level(
                "Sound.Effects",
                "volume",
                numbers[0],
                (0.0, 1.0),
            )?)),
            91 => self.hear(SoundRequest::Mono(numbers[0] != 0.0)),
            16 => {
                let volume = level("Music.Play", "volume", numbers[0], (0.0, 1.0))?;
                let seconds = level("Music.Play", "crossfade", numbers[1], (0.0, 60.0))?;
                let name = text(0).to_owned();
                self.hear(if seconds == 0.0 {
                    SoundRequest::Music { name, volume }
                } else {
                    SoundRequest::Crossfade { name, volume, seconds }
                })
            }
            17 => self.hear(SoundRequest::StopMusic {
                seconds: level("Music.Stop", "time in seconds", numbers[0], (0.0, 60.0))?,
            }),
            18 => self.hear(SoundRequest::PauseMusic),
            19 => self.hear(SoundRequest::ResumeMusic),
            20 => {
                let volume = level("Music.Volume", "volume", numbers[0], (0.0, 1.0))?;
                let seconds = level("Music.Volume", "time in seconds", numbers[1], (0.0, 60.0))?;
                self.hear(SoundRequest::MusicVolume { volume, seconds })
            }
            21 => {
                self.scene = Some((text(0).to_owned(), line));
                Ok(Answer::Numbers)
            }
            22 => Ok(Answer::Text(self.current.clone())),
            23 => self.tween(world, numbers, texts, line),
            24 => {
                (numbers[0], numbers[1]) = (f64::from(self.size.0), f64::from(self.size.1));
                Ok(Answer::Numbers)
            }
            25 => {
                let found = self.tuning.iter().find(|(name, _)| name == text(0));
                numbers[0] = found.map(|(_, value)| *value).ok_or_else(|| {
                    let names: Vec<&str> = self.tuning.iter().map(|(name, _)| name.as_str()).collect();
                    format!(
                        "the project has no tuning value \"{}\". Its `[tuning]` has: {}",
                        text(0),
                        if names.is_empty() { "nothing".to_owned() } else { names.join(", ") }
                    )
                })?;
                Ok(Answer::Numbers)
            }
            26 | 58..=60 => self.spatial(world, op, numbers, texts),
            27 => {
                crate::prints::print_line(text(0));
                if let Some(printed) = &mut self.printed {
                    let file = self.files.iter().find(|name| named(text(1), name)).or_else(|| {
                        let short = |path: &str| path.rsplit(['/', '\\']).next().map(str::to_owned);
                        self.files.iter().find(|name| short(name) == short(text(1)))
                    });
                    let file = file.cloned();
                    printed.push(crate::Printed {
                        file,
                        line: Some(line).filter(|line| *line > 0),
                        text: text(0).to_owned(),
                    });
                }
                Ok(Answer::Numbers)
            }
            28 => four(numbers, quat::turn(numbers[0], numbers[1], numbers[2])),
            29 => four(numbers, quat::look(numbers[0], numbers[1], numbers[2])),
            30 => {
                let (a, b) = (
                    [numbers[0], numbers[1], numbers[2], numbers[3]],
                    [numbers[4], numbers[5], numbers[6], numbers[7]],
                );
                four(numbers, quat::mul(a, b))
            }
            31 => {
                let (a, b) = (
                    [numbers[0], numbers[1], numbers[2], numbers[3]],
                    [numbers[4], numbers[5], numbers[6], numbers[7]],
                );
                four(numbers, quat::slerp(a, b, numbers[8]))
            }
            32 => {
                let turned = quat::rotate(
                    [numbers[0], numbers[1], numbers[2], numbers[3]],
                    [numbers[4], numbers[5], numbers[6]],
                );
                numbers[..3].copy_from_slice(&turned);
                Ok(Answer::Numbers)
            }
            33 => {
                let target = writable(world, numbers, "World.Place")?;
                let transform =
                    world.component("Transform").filter(|transform| world.field(*transform, "qw").is_some());
                let transform = transform.ok_or(
                    "`World.Place` is for a 3D game, whose `Transform` has `z` and a turn: write `space = \"3d\"` at the top of the project file, or set x and y in a 2D game",
                )?;
                for (field, number) in ["x", "y", "z", "qx", "qy", "qz", "qw"].iter().zip(&numbers[2..9]) {
                    let value = Value::F32(*number as f32);
                    self.change(
                        Change::Set {
                            thing: target,
                            component: transform,
                            field: (*field).to_owned(),
                            value,
                        },
                        line,
                    );
                }
                Ok(Answer::Numbers)
            }
            34 => {
                let target = writable(world, numbers, "Ui.Focus")?;
                self.change(Change::Focus(target), line);
                Ok(Answer::Numbers)
            }
            63..=66 | 73 | 74 | 86 | 87 | 90 => self.interface(op, numbers, texts, line),
            61 => {
                numbers[0] = f64::from(frost_core::stream_loaded(world, numbers[0], numbers[1])?);
                Ok(Answer::Numbers)
            }
            62 => {
                let mut trial = world.clone();
                frost_core::stream_hold(&mut trial, numbers[0], numbers[1], numbers[2] != 0.0)?;
                self.change(Change::StreamHold(numbers[0], numbers[1], numbers[2] != 0.0), line);
                Ok(Answer::Numbers)
            }
            35..=45 | 92 => self.physics(world, op, numbers, line),
            46..=50 => self.tables(op, numbers, texts),
            51 => {
                // The thing, its height, its normal and the weights of up to four layers; the
                // thing no thing where no ground is.
                let found =
                    self.grounds.as_ref().and_then(|grounds| grounds.at(world, numbers[0], numbers[1]));
                numbers[..9].fill(0.0);
                if let Some(found) = found {
                    numbers[..2].copy_from_slice(&numbers_of(Some(Target::Real(found.entity))));
                    numbers[2] = found.height;
                    for (at, n) in found.normal.iter().enumerate() {
                        numbers[3 + at] = f64::from(*n);
                    }
                    numbers[6] = found.layers.len().min(4) as f64;
                    for (at, weight) in found.layers.iter().take(4).enumerate() {
                        numbers[7 + at] = f64::from(*weight);
                    }
                }
                Ok(Answer::Numbers)
            }
            52 => {
                let target = writable(world, numbers, "World.Emit")?;
                if let Target::Real(entity) = target {
                    if !world.component(frost_core::EMITTER).is_some_and(|part| world.has(entity, part)) {
                        return Err("E0561: `World.Emit` was given a thing with no `Emitter`: give the thing an `Emitter` part, which says how its specks look, and emit from it".to_owned());
                    }
                }
                let count = numbers[2];
                if !(count.fract() == 0.0 && (1.0..=frost_core::MOST_SPECKS as f64).contains(&count)) {
                    return Err(format!(
                        "E0562: `World.Emit` was given {count} specks, but it lets go a whole number of them from 1 to {}",
                        frost_core::MOST_SPECKS
                    ));
                }
                self.change(Change::Emit { thing: target, count }, line);
                self.coming += 1;
                numbers[..2].copy_from_slice(&numbers_of(Some(Target::Coming(self.coming - 1))));
                Ok(Answer::Numbers)
            }
            53..=57 => self.net(op, numbers, text(0)),
            81..=83 => self.nav(world, op, numbers, line),
            67.. => self.more(world, op, numbers, texts, line),
            _ => {
                Err(format!("the engine has no call number {op}: the script was compiled for another engine"))
            }
        }
    }

    /// `Net.Host`, `Net.Join`, `Net.Cancel`, `Net.State` and `Net.Player`: as Luau's `net`.
    fn net(&mut self, op: i32, numbers: &mut [f64], address: &str) -> Asked {
        use frost_core::{NetPhase, NetRequest};
        let given = (numbers[0] != 0.0).then(|| address.to_owned());
        let (call, request) = match op {
            53 => ("Net.Host", Some(NetRequest::Host { address: given })),
            54 => ("Net.Join", Some(NetRequest::Join { address: given })),
            55 => ("Net.Cancel", Some(NetRequest::Cancel)),
            56 => ("Net.State", None),
            _ => ("Net.Player", None),
        };
        if let Some(request) = request {
            crate::rules::ask(&mut self.net_asked, &self.net, call, request)?;
            return Ok(Answer::Numbers);
        }
        let state = &self.net;
        if state.phase == NetPhase::Playing {
            return Err(crate::rules::playing(call));
        }
        numbers[0] = state.player.map_or(-1.0, f64::from);
        if op == 57 {
            return Ok(Answer::Numbers);
        }
        (numbers[1], numbers[2]) = (f64::from(state.players), f64::from(state.joined));
        let (code, refused) = state.refused.clone().unwrap_or_default();
        let parts = [
            state.phase.name().to_owned(),
            state.address.clone().unwrap_or_default(),
            state.words.clone().unwrap_or_default(),
            code,
            refused,
        ];
        Ok(Answer::Text(parts.join("\u{1f}")))
    }

    /// `World.Tween(thing, component, field, to, seconds, ease, loop, done, from)`: as
    /// Luau's `tween`, a `Tween` thing made when the step returns.
    fn tween(&mut self, world: &World, numbers: &mut [f64], texts: &[String], line: u32) -> Asked {
        let text = |at: usize| texts.get(at).cloned().unwrap_or_default();
        let target = writable(world, numbers, "World.Tween")?;
        if world.component("Tween").is_none() {
            return Err("this game was built without animation, so `World.Tween` does nothing here. Build the player with its `anim` feature".to_owned());
        }
        let component = frost_core::World::component(world, &text(0))
            .ok_or_else(|| format!("no component is named \"{}\", so there is nothing to tween", text(0)))?;
        // What it is now is read when the step returns, after what the step wrote before
        // it: what Luau's `tween` reads at once, with those writes already done.
        if let Target::Real(entity) = target {
            if !world.has(entity, component) {
                return Err(format!(
                    "the thing has no `{}.{}` to tween. Give it the component first, and check the field's name",
                    text(0),
                    text(1)
                ));
            }
        }
        match default_of(world, component, &text(1)) {
            Ok(Value::F32(_) | Value::I32(_) | Value::F64(_) | Value::U32(_)) => {}
            Ok(_) => {
                return Err(format!(
                    "`{}.{}` is not a number, and a tween changes numbers only",
                    text(0),
                    text(1)
                ));
            }
            Err(_) => {
                return Err(format!(
                    "the thing has no `{}.{}` to tween. Give it the component first, and check the field's name",
                    text(0),
                    text(1)
                ));
            }
        }
        let from = (numbers[5] != 0.0).then_some(numbers[6] as f32);
        let ease = Some(text(2)).filter(|ease| !ease.is_empty()).unwrap_or_else(|| "linear".to_owned());
        // In the order of `names::TWEEN`; the slot and generation are written when the
        // target is in the world.
        let values = vec![
            Value::I32(0),
            Value::I32(0),
            Value::Str(text(0)),
            Value::Str(text(1)),
            Value::F32(from.unwrap_or(f32::NAN)),
            Value::F32(numbers[2] as f32),
            Value::F32(numbers[3] as f32),
            Value::Str(ease),
            Value::Str(text(3)),
            Value::Str(text(4)),
        ];
        self.change(Change::Tween { values, target }, line);
        self.coming += 1;
        numbers[..2].copy_from_slice(&numbers_of(Some(Target::Coming(self.coming - 1))));
        Ok(Answer::Numbers)
    }
}

#[cfg(test)]
mod tests {
    use super::OPS;

    #[test]
    fn the_calls_are_numbered_as_the_csharp_side_numbers_them() {
        let text = include_str!("../../dotnet/lib/Calls.cs");
        let listed =
            text.split("internal const int Why").nth(1).and_then(|rest| rest.split(';').next()).unwrap();
        let csharp: Vec<(String, i32)> = format!("Why{listed}")
            .split(',')
            .map(|pair| {
                let (name, number) = pair.split_once('=').unwrap();
                (name.trim().to_owned(), number.trim().parse().unwrap())
            })
            .collect();
        let rust: Vec<(String, i32)> =
            OPS.iter().map(|(name, number)| ((*name).to_owned(), *number)).collect();
        assert_eq!(csharp, rust);
        assert!(
            OPS.iter().enumerate().all(|(at, (_, number))| at as i32 == *number),
            "numbered from 0 with no gap"
        );
        // A script compiled ahead of time is stamped with the count: one call more and the
        // count must say so, or an old library would pass for one of this engine.
        assert_eq!(OPS.len() as i32, super::COUNT, "COUNT in calls.rs is the number of calls");
    }

    #[test]
    fn emit_and_the_menu_calls_keep_their_distinct_numbers() {
        use super::{Answer, Calls, Change, Target};
        use frost_core::{NetPhase, NetRequest, NetState, World};
        let mut world = World::new();
        let part = world.declare(frost_core::emitter_schema()).unwrap();
        let emitter = world.spawn();
        world.insert(emitter, part).unwrap();
        let mut calls = Calls {
            net: NetState { phase: NetPhase::Alone, player: Some(1), ..Default::default() },
            ..Default::default()
        };
        let mut numbers = [0.0; super::ROOM];
        numbers[..2].copy_from_slice(&super::numbers_of(Some(Target::Real(emitter))));
        numbers[2] = 3.0;
        calls.run(&world, 52, &mut numbers, &[], 7).unwrap();
        assert!(matches!(calls.changes.as_slice(),
            [(Change::Emit { thing: Target::Real(e), count: 3.0 }, 7, 0)] if *e == emitter));
        let address = "127.0.0.1:7170".to_owned();
        for op in 53..=55 {
            numbers[0] = 1.0;
            calls.run(&world, op, &mut numbers, std::slice::from_ref(&address), 0).unwrap();
        }
        assert_eq!(
            calls.net_asked,
            vec![
                NetRequest::Host { address: Some(address.clone()) },
                NetRequest::Join { address: Some(address) },
                NetRequest::Cancel,
            ]
        );
        assert!(matches!(calls.run(&world, 56, &mut numbers, &[], 0).unwrap(),
            Answer::Text(state) if state.starts_with("alone\u{1f}")));
        assert!(matches!(calls.run(&world, 57, &mut numbers, &[], 0).unwrap(), Answer::Numbers));
        assert_eq!(numbers[0], 1.0);
        calls.net.phase = NetPhase::Playing;
        for op in 53..=57 {
            assert!(calls.run(&world, op, &mut numbers, &[], 0).err().unwrap().contains("E0544"));
        }
    }
}
