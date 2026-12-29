//! What hangs from a model swings (`Swing`, `frost_core`'s `swing.rs`, which is the sums):
//! which things swing, by which numbers, and when they are stepped.
//!
//! Kept beside the picture and never in the world. Each step of the game, once everything has
//! moved, the chains of every thing with a `Swing` go one step on; a picture lays their turns
//! over the pose it draws (`posing.rs`), part of the way between the last two steps where it
//! is drawn between them, so shadows, levels of detail and whatever else reads the pose's
//! joints have them too. The chains follow the game's steps and not its pictures: the same
//! steps from a scene's start give the same picture, however many were drawn on the way.
//!
//! A step played again (the net put the world right, and it was played back to where it was)
//! moves nothing: at the last step again, each thing's chains are carried to where the thing
//! now is. So they are where a clip gives way to another, the thing's own or that of what it
//! hangs from: a pose changed at once is no blow. A game put back (a snapshot, a seek) has them
//! as they hung then; one taken to a moment nothing was kept of, at rest in the first picture.
//!
//! A joint a `hold` names and the model has not is one of the body it hangs from, or of what
//! that one does: hair that is a model of its own keeps out of the shoulders it falls on.
//!
//! In a window a thing drawn small is stepped more coarsely, and one hardly seen, or not at
//! all for [`QUIET`] pictures, not until it is seen again; it holds how it hung meanwhile.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use frost_assets::rig::Rig;
use frost_core::{
    Entity, Grounds, Place, Queries, SwingFeel, SwingPart, SwingRod, SwingStep, Swings, Swung, World, SWING,
};

/// Steps back no more than this are the net playing some again.
const AGAIN: u64 = 60;

/// A thing drawn shorter than this many pixels, or not at all, for [`QUIET`] pictures in a
/// row rests until it is drawn taller than [`WOKEN`].
const HARDLY: f32 = 24.0;
const WOKEN: f32 = 32.0;
const QUIET: u32 = 30;

/// A thing's chains.
#[derive(Clone)]
struct Body {
    entity: Entity,
    /// What they were planned from: the model, and each `Swing`'s joints, holds and cloth.
    file: String,
    said: Vec<(String, String, bool)>,
    /// What each holds that its model has not: a joint of what it hangs from, and its radius.
    worn: Vec<Vec<(String, f32)>>,
    swings: Swings,
    swung: Swung,
    /// Which turns these are, of all there were in the game.
    turns: u64,
    /// Begun by a picture and not a step: the next step begins them again, so a picture
    /// changes nothing of what comes after it.
    pictured: bool,
    /// Which clips it, and what it hangs from, were set to at the last step.
    clips: u64,
    /// Drawn small in the last picture of the window, and for how many it was hardly seen.
    far: bool,
    quiet: u32,
}

/// Everything that swings.
#[derive(Clone, Default)]
pub(crate) struct Swinging {
    bodies: HashMap<u32, Body>,
    /// How many times any chains turned.
    turned: u64,
    /// The last step they were stepped at.
    last: Option<u64>,
    /// The step the next picture is of, and how far before it it is drawn.
    clock: (u64, f32),
    /// Nothing is drawn of this game: nothing swings.
    off: bool,
}

/// How a pose shows a thing's chains: the thing, which turns of its chains, and how far
/// before them (the bits; none for one that is still).
pub(super) type Shown = (u32, u64, u32);

/// The things that swing, each with the rows of its `Swing`s, in the order of their slots.
fn swinging(world: &World) -> Vec<(Entity, Vec<usize>)> {
    let Some(part) = world.component(SWING) else { return Vec::new() };
    let of = world.column_str(part, "of").unwrap_or_default();
    let mut all: Vec<(Entity, Vec<usize>)> = Vec::new();
    let mut parts: Vec<Entity> = world.entities(part).collect();
    parts.sort_unstable_by_key(|entity| entity.index());
    for entity in parts {
        let Some(row) = world.row(entity, part) else { continue };
        let owner = if of[row].is_empty() { Some(entity) } else { world.named(&of[row]) };
        let Some(owner) = owner else { continue };
        match all.iter_mut().find(|(known, _)| *known == owner) {
            Some((_, rows)) => rows.push(row),
            None => all.push((owner, vec![row])),
        }
    }
    all
}

/// The joints a `hold` names, each with its radius; one that is no joint is said by the check.
fn holds(hold: &str) -> impl Iterator<Item = (&str, f32)> {
    frost_core::swing_holds(hold).filter_map(Result::ok)
}

/// The plan of a thing's `Swing`s in its model, and what each holds that is not a joint of it.
/// A joint found nowhere is said by the joints' own check (`bones.rs`) and left out here.
fn planned(rig: &Rig, said: &[(String, String, bool)]) -> (Swings, Vec<Vec<(String, f32)>>) {
    let node = |name: &str| crate::bones::node(rig, name).ok();
    let part = |(joints, hold, cloth): &(String, String, bool)| SwingPart {
        roots: frost_core::swing_joints(joints).filter_map(node).collect(),
        cloth: *cloth,
        hold: holds(hold).filter_map(|(name, radius)| Some((node(name)?, radius))).collect(),
    };
    let parts: Vec<SwingPart> = said.iter().map(part).collect();
    let ups: Vec<Option<usize>> = rig.nodes.iter().map(|node| node.parent).collect();
    let bends = |node: usize| rig.skins.iter().any(|skin| skin.joints.contains(&node));
    let worn = said.iter().map(|(_, hold, _)| {
        let others = holds(hold).filter(|(name, _)| node(name).is_none());
        others.map(|(name, radius)| (name.to_owned(), radius)).collect()
    });
    (Swings::plan(&parts, &ups, &rig.pose(None, 0.0), bends), worn.collect())
}

/// A body something hangs from, where it stands and how it is posed.
type Wearer<'a> = (Entity, &'a Rig, Place, Vec<[f32; 16]>);

impl crate::parts::Painter {
    /// The rods of `names`, joints each part of the thing at `place` holds and its model has
    /// not: each of the first body on the way up from `entity` whose model has it. `wearers`
    /// are those posed since the step's start, once for all that hangs from them.
    fn worn<'a>(
        rigged: &'a [super::Rigged],
        (world, blends): (&World, &[frost_core::Blend]),
        (entity, place): (Entity, &Place),
        names: &[Vec<(String, f32)>],
        wearers: &mut Vec<Wearer<'a>>,
    ) -> Vec<Vec<SwingRod>> {
        let mut rods = vec![Vec::new(); names.len()];
        let holds = names.iter().zip(0..).flat_map(|(held, part)| held.iter().map(move |held| (part, held)));
        let mut left: Vec<(usize, &(String, f32))> = holds.collect();
        let ups = if left.is_empty() { Vec::new() } else { world.parents(entity).0 };
        for wearer in ups {
            if left.is_empty() {
                break;
            }
            if !wearers.iter().any(|(known, ..)| *known == wearer) {
                let Some(rig) = super::rig_of(rigged, world, wearer) else { continue };
                let Some(stands) = world.place(wearer) else { continue };
                let posed = crate::bones::nodes(rig, blends, world, wearer, &[]);
                wearers.push((wearer, rig, stands, posed.nodes));
            }
            let Some((_, rig, stands, nodes)) = wearers.iter().find(|(known, ..)| *known == wearer) else {
                continue;
            };
            left.retain(|(part, (name, radius))| {
                let Ok(node) = crate::bones::node(rig, name) else { return true };
                let ends = (node, rig.nodes[node].parent.unwrap_or(node));
                rods[*part].push(SwingRod::new((stands, nodes), ends, *radius, place.at));
                false
            });
        }
        rods
    }
}

/// The ground under `stands`, for what hangs from it. What walks (a `Mover`) is none: a hat a
/// script puts on a head stands inside its wearer's collider, or on top of it, and hangs down
/// past it.
fn ground(
    world: &World,
    stands: Entity,
    queries: Option<&dyn Queries>,
    grounds: Option<&dyn Grounds>,
) -> Option<(f32, [f32; 3])> {
    let [x, y, z] = world.place(stands)?.at.map(|n| n as f32);
    let (top, bottom) = (y + 0.3, y - 3.0);
    let mover = world.component("Mover");
    let walks = |entity: Entity| entity == stands || mover.is_some_and(|mover| world.has(entity, mover));
    let under = |ignore| queries?.ray3d([x, top, z], [x, bottom, z], u32::MAX, Some(ignore));
    // A ray passes over one thing, so past what it wears it on or stands beside, and no more.
    let hit = match under(stands) {
        Some(hit) if walks(hit.entity) => under(hit.entity).filter(|hit| !walks(hit.entity)),
        hit => hit,
    };
    match hit {
        Some(hit) => Some((hit.at[1], hit.normal)),
        None => frost_core::ground_under(world, (x, z), (top, bottom), stands, None, grounds),
    }
}

/// Which clips a thing and all it hangs from are set to, as one number.
fn clips(world: &World, entity: Entity) -> u64 {
    let mut names = DefaultHasher::new();
    let Some(pose) = world.component("Pose") else { return 0 };
    let Some(clips) = world.column_str(pose, "clip") else { return 0 };
    for thing in std::iter::once(entity).chain(world.parents(entity).0) {
        world.row(thing, pose).map(|row| &clips[row]).hash(&mut names);
    }
    names.finish()
}

/// Why a thing's chains are asked for.
#[derive(Clone, Copy, PartialEq)]
enum For {
    /// The next step.
    Step,
    /// The last step, played again.
    Again,
    /// A picture.
    Picture,
}

impl crate::parts::Painter {
    #[cfg(feature = "protocol")]
    /// Says nothing is ever drawn of this game (one of a batch): nothing swings in it.
    pub(crate) fn never_drawn(&mut self) {
        self.swinging.off = true;
    }

    #[cfg(feature = "net")]
    /// How everything hangs, to put back.
    pub(crate) fn swinging_kept(&self) -> Swinging {
        self.swinging.clone()
    }

    #[cfg(feature = "net")]
    /// Hangs everything as `kept`: turns of their own, since a pose drawn of the time left may
    /// still show a number given out since.
    pub(crate) fn swinging_put_back(&mut self, kept: &Swinging) {
        let Swinging { bodies, turned, last, .. } = &mut self.swinging;
        (*bodies, *last) = (kept.bodies.clone(), kept.last);
        for body in bodies.values_mut() {
            *turned += 1;
            body.turns = *turned;
        }
    }

    /// Says the next picture is of `step`, `back` of a step before it.
    pub(crate) fn swing_clock(&mut self, step: u64, back: f32) {
        self.swinging.clock = (step, back);
    }

    /// Steps what swings to where the game's `step` left everything, `seconds` after the one
    /// before; `queries` is what the ground is asked of.
    pub(crate) fn swing(
        &mut self,
        world: &World,
        (step, seconds): (u64, f32),
        queries: Option<&dyn frost_core::Queries>,
    ) {
        if self.swinging.off || !world.component(SWING).is_some_and(|part| world.len(part) > 0) {
            self.swinging.bodies.clear();
            return;
        }
        let _span = frost_profile::span("swing");
        let last = self.swinging.last;
        let why = match last {
            Some(last) if step == last => For::Again,
            Some(last) if step < last && last - step < AGAIN => return,
            _ => For::Step,
        };
        if why == For::Step && last.map(|last| last + 1) != Some(step) {
            self.swinging.bodies.clear();
        }
        self.swinging.last = Some(step);
        self.swing_all(world, (step, seconds), queries, why);
    }

    /// Has the chains of everything that swings ready for a picture of `world`.
    pub(super) fn swing_drawn(&mut self, world: &World) {
        if self.swinging.off || !world.component(SWING).is_some_and(|part| world.len(part) > 0) {
            return;
        }
        let step = self.swinging.clock.0;
        if self.swinging.last != Some(step) {
            self.swinging.bodies.clear();
            self.swinging.last = None;
        }
        self.swing_all(world, (step, 1.0 / 60.0), None, For::Picture);
    }

    fn swing_all(
        &mut self,
        world: &World,
        (step, seconds): (u64, f32),
        queries: Option<&dyn frost_core::Queries>,
        why: For,
    ) {
        let (Some(part), Some(mesh)) = (world.component(SWING), world.component("Mesh")) else { return };
        let all = swinging(world);
        let (bodies, turned) = (&mut self.swinging.bodies, &mut self.swinging.turned);
        bodies.retain(|_, body| all.iter().any(|(entity, _)| *entity == body.entity));
        const DECLARED: &str = "Swing and Mesh declared these fields";
        let words = |field| world.column_str(part, field).expect(DECLARED);
        let numbers = |field| world.column_f32(part, field).expect(DECLARED);
        let (joints, holds) = (words("joints"), words("hold"));
        let cloths = world.column_bool(part, "cloth").expect(DECLARED);
        let (stiff, damp, heavy) = (numbers("stiff"), numbers("damp"), numbers("heavy"));
        let files = world.column_str(mesh, "file").expect(DECLARED);
        // The wind player 0 sees: one hang for every eye.
        let wind = frost_render::wind(&world.eyes(frost_core::PlayerId(0)));
        let mut wearers = Vec::new();
        for (entity, rows) in all {
            let (Some(at), Some(place)) = (world.row(entity, mesh), world.place(entity)) else { continue };
            let file = files[at].as_str();
            let same = bodies.get(&entity.index()).is_some_and(|body| {
                body.file == file
                    && body.said.len() == rows.len()
                    && body.said.iter().zip(&rows).all(|((joint, hold, cloth), row)| {
                        *joint == joints[*row] && *hold == holds[*row] && *cloth == cloths.at(*row)
                    })
            });
            if same && (why == For::Picture || bodies[&entity.index()].quiet > QUIET) {
                continue;
            }
            let Some(rig) =
                self.rigged.iter().find(|model| model.name == file).and_then(|m| m.rig.as_deref())
            else {
                bodies.remove(&entity.index());
                continue;
            };
            let posed = crate::bones::nodes(rig, &self.blends, world, entity, &[]);
            let feel =
                |row: &usize| SwingFeel { stiff: stiff.at(*row), damp: damp.at(*row), heavy: heavy.at(*row) };
            let feel: Vec<SwingFeel> = rows.iter().map(feel).collect();
            // What hangs from another thing has the ground that thing stands on.
            let stands = world.parents(entity).0.last().copied().unwrap_or(entity);
            let far = same && bodies[&entity.index()].far;
            let ground = if far { None } else { ground(world, stands, queries, Some(&self.grounds)) };
            let clips = clips(world, entity);
            let new = (!same).then(|| {
                let said =
                    rows.iter().map(|row| (joints[*row].clone(), holds[*row].clone(), cloths.at(*row)));
                let said: Vec<(String, String, bool)> = said.collect();
                let (swings, worn) = planned(rig, &said);
                (said, swings, worn)
            });
            let names = new.as_ref().map_or_else(|| &bodies[&entity.index()].worn, |(.., worn)| worn);
            let seen = (world, &*self.blends);
            let worn = Self::worn(&self.rigged, seen, (entity, &place), names, &mut wearers);
            let by = SwingStep {
                place: &place,
                nodes: &posed.nodes,
                worn: &worn,
                feel: &feel,
                wind: (wind, step as f32 * seconds),
                ground,
                seconds,
                far,
                cut: same && bodies[&entity.index()].clips != clips,
            };
            *turned += 1;
            if let Some((said, swings, worn)) = new {
                let body = Body {
                    entity,
                    file: file.to_owned(),
                    said,
                    worn,
                    swung: Swung::begin(&swings, &by),
                    swings,
                    turns: *turned,
                    pictured: why == For::Picture,
                    clips,
                    far: false,
                    quiet: 0,
                };
                bodies.insert(entity.index(), body);
                continue;
            }
            let Some(body) = bodies.get_mut(&entity.index()) else { continue };
            body.clips = clips;
            match why {
                For::Step if body.pictured => {
                    (body.swung, body.pictured, body.turns) =
                        (Swung::begin(&body.swings, &by), false, *turned);
                }
                For::Step if body.swung.step(&body.swings, &by) => body.turns = *turned,
                For::Again => body.swung.put(&body.swings, &by),
                For::Step | For::Picture => {}
            }
        }
    }

    /// Says how the window's picture shows a thing that swings: `pixels` tall, 0 for unseen.
    pub(super) fn swing_seen(&mut self, entity: Entity, pixels: f32) {
        let Some(body) = self.swinging.bodies.get_mut(&entity.index()) else { return };
        body.far = pixels < super::FAR_PIXELS;
        let rested = body.quiet > QUIET;
        if pixels < if rested { WOKEN } else { HARDLY } {
            body.quiet = body.quiet.saturating_add(1);
        } else {
            body.quiet = 0;
            // Woken, it begins again where the thing is now.
            body.pictured |= rested;
        }
    }
}

impl Swinging {
    /// Whether the next picture is of a moment between two steps.
    pub(super) fn between(&self) -> bool {
        self.clock.1 != 0.0
    }

    /// The things that swing.
    pub(super) fn entities(&self) -> impl Iterator<Item = Entity> + '_ {
        self.bodies.values().map(|body| body.entity)
    }

    /// How the picture shows the chains of the thing in slot `index`; None where none swing.
    pub(super) fn shown(&self, index: u32) -> Option<Shown> {
        let body = self.bodies.get(&index)?;
        Some((index, body.turns, if body.swung.is_still() { 0 } else { self.clock.1.to_bits() }))
    }

    /// Lays the chains `shown` over a thing's `nodes`.
    pub(super) fn lay(&self, shown: Option<Shown>, nodes: &mut [[f32; 16]]) {
        let body = shown.and_then(|(index, _, back)| Some((self.bodies.get(&index)?, f32::from_bits(back))));
        if let Some((body, back)) = body {
            body.swings.lay(&body.swung, 1.0 - back, nodes);
        }
    }
}

#[cfg(all(test, feature = "protocol"))]
#[path = "swing_tests.rs"]
mod tests;
