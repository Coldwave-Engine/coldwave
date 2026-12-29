//! The game's clips and tweens, and what steps with them: one small type, so the rest of
//! the crate is written once whether or not a program is built with animation.

use std::path::Path;

use frost_core::World;

use crate::error::RemoteError;
use crate::project::Project;

/// The game's clips and tweens.
pub(crate) struct Animation {
    #[cfg(feature = "anim")]
    pub(super) animator: frost_anim::Animator,
    /// What a model's clips send as they play: the project's `[poses]`.
    pub(super) poses: Vec<frost_core::PoseEvents>,
    /// The blends of `[poses]` and the acts of `[acts]`.
    acting: crate::project::Acting,
    early: Vec<frost_core::Entity>,
    /// Those of `early` whose clip a script changed after: it begins next step, and a
    /// picture shows it begun (`World::drawn_begun`).
    pub(crate) begun: Vec<frost_core::Entity>,
    /// The effects the engine declared: a component of a 2D game's own named `Ribbon` or
    /// `Decal` is the game's to move.
    pub(crate) effects: Effects,
    /// How long each sprite clip plays, for a state's `done` (`frost_core::act`): made at
    /// the first step that asks, and again when the clips change ([`Animation::clips_changed`]).
    #[cfg(feature = "anim")]
    timed: Option<Vec<frost_core::PoseEvents>>,
}

/// Which of the engine's effects a game has, decided from its texts before anything is
/// declared: specks when its project file (`text`), any scene with what it includes and any
/// streamed cell (`named`, let go here), or any script or library, Luau or C#, names
/// `Emitter` or `Burst`; in a 3D game (`space`), ribbons when one names `Ribbon` and decals
/// when one names `Decal`, fur when one has the word `Fur`, what swings when one has the word
/// `Swing`, hands that hold on when one has the word `Hand`, and heads that look when one has
/// the word `Gaze`: a 2D game has none of them, and may have the word in a text of its own or a
/// component of the name. Every way a thing gets such a part names it so (a scene's key,
/// `spawn` and `set` with the name, C#'s `World.Add` and `[State]`), and a speck is only ever
/// one of a `Burst` an `Emitter` let go. A name a script builds as it runs is not seen: the
/// game then has no such part, and the script's ask is refused as any undeclared component's
/// is, the same in `frost` and in a player. A program built without specks refuses a game that
/// has any (`E0607`), and one without fur a game that has it (`E0615`), as one without 3D
/// refuses a 3D game.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Effects {
    pub(crate) specks: bool,
    pub(crate) ribbons: bool,
    pub(crate) decals: bool,
    pub(crate) fur: bool,
    pub(crate) swings: bool,
    pub(crate) looks: bool,
    pub(crate) hands: bool,
    pub(crate) gazes: bool,
    pub(crate) at_once: bool,
}

/// Whether `text` has `word` standing alone: `Fur` and not `Further`.
fn worded(text: &str, word: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(word)
        .any(|(at, _)| !text[..at].ends_with(part) && !text[at + word.len()..].starts_with(part))
}

pub(crate) fn effects(
    named: Vec<String>,
    text: &str,
    space: frost_core::Space,
    project: Option<&(Project, std::path::PathBuf)>,
    source: &crate::game::Source,
    path: &Path,
) -> Result<Effects, RemoteError> {
    let mut has = Effects::default();
    let three = space == frost_core::Space::Three;
    let mut read = |text: &str| {
        has.specks |= text.contains(frost_core::EMITTER) || text.contains(frost_core::BURST);
        has.ribbons |= three && text.contains(frost_core::RIBBON);
        has.decals |= three && text.contains(frost_core::DECAL);
        has.fur |= three && worded(text, frost_core::FUR);
        has.swings |= three && worded(text, frost_core::SWING);
        has.looks |= three && worded(text, frost_core::MOUSE_LOOK);
        has.hands |= three && worded(text, frost_core::HAND);
        has.gazes |= three && worded(text, frost_core::GAZE);
        has.at_once |= worded(text, frost_core::AT_ONCE);
    };
    read(text);
    named.iter().for_each(|scene| read(scene));
    if let Some((project, folder)) = project {
        for script in project.libraries.iter().chain(&project.scripts) {
            if let Ok(script) = source.read(&folder.join(script)) {
                read(&script);
            }
        }
    }
    #[cfg(not(feature = "specks"))]
    if has.specks || has.ribbons || has.decals {
        return Err(RemoteError::NoSpecks { path: path.to_owned() });
    }
    #[cfg(not(feature = "fur"))]
    if has.fur {
        return Err(RemoteError::NoFur { path: path.to_owned() });
    }
    #[cfg(all(feature = "specks", feature = "fur"))]
    let _ = path;
    Ok(has)
}

impl Animation {
    /// What the project's `[poses]` says each model clip sends as it plays (`game.info`).
    #[cfg(feature = "protocol")]
    pub(crate) fn poses(&self) -> &[frost_core::PoseEvents] {
        &self.poses
    }

    /// Declares the animation components in `world` and keeps the project's clips. A
    /// program built without animation takes a project that has none. `Spin` is declared
    /// in every build, `Follow` in every game (2D's own fields) and `Shake` in every 2D game:
    /// they are the engine's own, not a clip's. `Emitter` and `Burst` only in a game that
    /// has specks ([`effects`]), in the place they always had, so its components keep
    /// their ids; a game with none has two fewer, whose empty stores no checksum read.
    /// `Ribbon`, `Decal`, `Fur`, `Swing`, `MouseLook`, `Hand` and `Gaze` each only in a 3D game
    /// that names it, and `AtOnce` in any game that does, last of all.
    pub(crate) fn new(
        world: &mut World,
        project: &Project,
        path: &Path,
        effects: Effects,
    ) -> Result<Self, RemoteError> {
        let declare = |error| RemoteError::Declare { path: path.to_owned(), error };
        world.declare(frost_core::spin_schema()).map_err(declare)?;
        #[cfg(feature = "specks")]
        if effects.specks {
            world.declare(frost_core::emitter_schema()).map_err(declare)?;
            world.declare(frost_core::burst_schema()).map_err(declare)?;
        }
        if project.space != frost_core::Space::Three {
            world.declare(frost_core::follow_schema_2d()).map_err(declare)?;
            world.declare(frost_core::shake_schema()).map_err(declare)?;
            // A 2D game's acts play its sprites' clips: declared only in a game that has
            // some, so every other game's parts keep their ids.
            if !project.acting.acts.is_empty() {
                world.declare(frost_core::acts_schema()).map_err(declare)?;
            }
        }
        if project.space == frost_core::Space::Three {
            world.declare(frost_core::follow_schema()).map_err(declare)?;
            world.declare(frost_core::pose_schema()).map_err(declare)?;
            world.declare(frost_core::bone_schema()).map_err(declare)?;
            world.declare(frost_core::gait_schema()).map_err(declare)?;
            world.declare(frost_core::acts_schema()).map_err(declare)?;
            world.declare(frost_core::layer_schema()).map_err(declare)?;
            // Last, so every part declared before it keeps its place.
            world.declare(frost_core::shake_schema()).map_err(declare)?;
            // The effects added since, each only in a game that names it.
            if effects.ribbons {
                world.declare(frost_core::ribbon_schema()).map_err(declare)?;
            }
            if effects.decals {
                world.declare(frost_core::decal_schema()).map_err(declare)?;
            }
            if effects.fur {
                world.declare(frost_core::fur_schema()).map_err(declare)?;
            }
            if effects.swings {
                world.declare(frost_core::swing_schema()).map_err(declare)?;
            }
            if effects.looks {
                world.declare(frost_core::mouse_look_schema()).map_err(declare)?;
            }
            if effects.hands {
                world.declare(frost_core::hand_schema()).map_err(declare)?;
            }
            if effects.gazes {
                world.declare(frost_core::gaze_schema()).map_err(declare)?;
            }
        }
        if effects.at_once {
            world.declare(frost_core::at_once_schema()).map_err(declare)?;
        }
        #[cfg(feature = "anim")]
        {
            let clips = project.clips.iter().map(|clip| frost_anim::Clip {
                name: clip.name.clone(),
                image: clip.image.clone(),
                frame: clip.frame,
                at: clip.at,
                count: clip.count,
                fps: clip.fps,
                looped: clip.looped,
                events: clip.events.clone(),
                end: clip.end.clone(),
                // Named once the atlas is loaded ([`Animation::name_frames`]).
                frames: Vec::new(),
                order: match clip.order {
                    1 => frost_anim::Order::Reverse,
                    2 => frost_anim::Order::PingPong,
                    _ => frost_anim::Order::Forward,
                },
                keys: clip
                    .keys
                    .iter()
                    .map(|keys| frost_anim::Keys {
                        bone: keys.bone.clone(),
                        component: keys.component.clone(),
                        field: keys.field.clone(),
                        keys: keys.keys.clone(),
                    })
                    .collect(),
            });
            let made = Self {
                animator: frost_anim::Animator::new(world, clips.collect()).map_err(declare)?,
                poses: project.poses.clone(),
                acting: project.acting.clone(),
                early: Vec::new(),
                begun: Vec::new(),
                effects,
                timed: None,
            };
            // After the animator's parts, so theirs keep their ids.
            if project.space == frost_core::Space::Three {
                world.declare(frost_core::foot_schema()).map_err(declare)?;
            }
            Ok(made)
        }
        #[cfg(not(feature = "anim"))]
        {
            if project.space == frost_core::Space::Three {
                world.declare(frost_core::foot_schema()).map_err(declare)?;
            }
            match project.unread_clips {
                false => Ok(Self {
                    poses: project.poses.clone(),
                    acting: project.acting.clone(),
                    early: Vec::new(),
                    begun: Vec::new(),
                    effects,
                }),
                true => Err(RemoteError::NoAnim { path: path.to_owned() }),
            }
        }
    }

    /// A scripted joint or attachment reads this step's clip, before code overrides it.
    /// A layer over such a thing goes on with it.
    pub(crate) fn before_scripts(&mut self, world: &mut World, dt: f32) {
        // Poses are a 3D world's: a program without 3D has none ([`frost_gfx::Three`]).
        if frost_gfx::Three::new().is_none() {
            return;
        }
        let exact = crate::bones::Exact::of(world);
        self.early = world
            .component(frost_core::POSE)
            .filter(|_| !exact.is_empty())
            .into_iter()
            .flat_map(|p| world.entities(p))
            .filter(|e| {
                exact.has(world, *e)
                    || crate::bones::over(world, *e).is_some_and(|under| exact.has(world, under))
            })
            .collect();
        frost_core::pose_entities(world, dt, &self.poses, &self.acting.blends, &self.early);
    }

    /// The animation stage of a step, right after the scripts': what spins turns (`Spin`,
    /// in every build), acts choose their poses and poses go on (`Acts` and `Pose`, in every
    /// 3D build), then clips and tweens play.
    pub(crate) fn step(&mut self, world: &mut World, dt: f32) -> Result<(), RemoteError> {
        frost_core::spin(world, dt);
        // Poses are a 3D world's, acts a 3D one's or a 2D one's with clips: a program
        // without either has none. Each statement is left out by the feature itself
        // ([`frost_gfx::Three`]): in a block, `later` would be let go sooner, and a 3D
        // player's code would not be what it was.
        // What acts send as a state is entered is read by scripts next step, as a clip's is.
        #[cfg(any(feature = "3d", feature = "anim"))]
        let acting = world.component(frost_core::ACTS).is_some_and(|acts| world.len(acts) > 0);
        #[cfg(any(feature = "3d", feature = "anim"))]
        if acting {
            world.keep_events();
        }
        #[cfg(feature = "anim")]
        if acting && self.timed.is_none() {
            self.timed = Some(self.animator.clips().iter().map(timed).collect());
        }
        #[cfg(feature = "anim")]
        let clips = self.timed.as_deref().unwrap_or_default();
        #[cfg(all(feature = "3d", not(feature = "anim")))]
        let clips: &[frost_core::PoseEvents] = &[];
        #[cfg(any(feature = "3d", feature = "anim"))]
        frost_core::act(world, dt, &self.acting.acts, (&self.poses, clips), &self.acting.blends).map_err(
            |reason| RemoteError::Material {
                code: "E0606",
                path: "the running game".into(),
                reason: reason.trim_start_matches("E0606: ").to_owned(),
            },
        )?;
        #[cfg(feature = "3d")]
        let exact = crate::bones::Exact::of(world);
        #[cfg(feature = "3d")]
        let early: std::collections::HashSet<_> = self.early.iter().collect();
        #[cfg(feature = "3d")]
        let later: Vec<_> = world
            .component(frost_core::POSE)
            .into_iter()
            .flat_map(|p| world.entities(p))
            .filter(|e| !early.contains(e) && !exact.has(world, *e))
            .collect();
        #[cfg(feature = "3d")]
        if !later.is_empty() && !self.poses.is_empty() {
            world.keep_events();
        }
        #[cfg(feature = "3d")]
        frost_core::pose_entities(world, dt, &self.poses, &self.acting.blends, &later);
        #[cfg(feature = "3d")]
        {
            self.begun = frost_core::unbegun(world, &self.early);
        }
        frost_core::age(world, dt).map_err(RemoteError::Emit)?;
        #[cfg(feature = "specks")]
        if self.effects.ribbons {
            frost_core::ribbons(world, dt);
        }
        #[cfg(feature = "specks")]
        if self.effects.decals {
            frost_core::decals(world, dt);
        }
        frost_core::shake(world, dt);
        #[cfg(feature = "anim")]
        return self.animator.step(world, dt).map_err(RemoteError::Anim);
        #[cfg(not(feature = "anim"))]
        {
            let _ = (world, dt);
            Ok(())
        }
    }

    /// Says the game's clips changed (an atlas named their frames, an Aseprite file's tags
    /// became clips): how long each plays is made again at the next step.
    #[cfg(feature = "anim")]
    pub(crate) fn clips_changed(&mut self) {
        self.timed = None;
    }

    /// Refuses a world in which an entity plays a clip the game does not have, or a
    /// tween names no number field or no easing: found as a scene starts, not a step later.
    pub(crate) fn check(&self, world: &World) -> Result<(), RemoteError> {
        // In a tool a thing that plays a clip `STEM/TAG` the game has not yet waits: an
        // Aseprite file's tags are clips once its pictures load, and the clips are checked
        // again then (`atlases.rs`'s `Animation::tag_clips`).
        #[cfg(all(feature = "anim", feature = "protocol", feature = "render"))]
        if let Err(frost_anim::AnimError::NoClip { clip, .. }) = self.animator.check(world) {
            if clip.contains('/') {
                return Ok(());
            }
        }
        #[cfg(feature = "anim")]
        return self.animator.check(world).map_err(RemoteError::Anim);
        #[cfg(not(feature = "anim"))]
        {
            let _ = world;
            Ok(())
        }
    }
}

/// How long a sprite clip plays, as a state's `done` reads it ([`frost_anim::Clip::seconds`]).
#[cfg(feature = "anim")]
fn timed(clip: &frost_anim::Clip) -> frost_core::PoseEvents {
    frost_core::PoseEvents {
        clip: clip.name.clone(),
        seconds: clip.seconds(),
        looped: clip.looped,
        events: Vec::new(),
        // A sprite's clip covers no ground and carries nothing by a root.
        speed: 0.0,
        root: String::new(),
    }
}

#[cfg(all(test, feature = "3d", feature = "ui", feature = "luau", feature = "protocol"))]
mod tests {
    /// The interface's `Look` is a control's colours: a 3D game may have them and a head that
    /// looks (`Gaze`), and each is written by its own name.
    #[test]
    fn a_control_s_look_and_a_head_s_gaze_are_two_things_in_one_game() {
        let files = [
            ("game.toml", "space = '3d'\nscene = 'menu.toml'\nscripts = ['menu.luau']\n"),
            (
                "menu.toml",
                "[play]\nTransform = {}\nScreen = {}\nNode = {}\nAnchor = {}\nLook = { normal = 1 }\n\
                 [guard]\nTransform = {}\nMesh = { file = 'mia.glb' }\nGaze = { to = 'play' }\n",
            ),
            ("menu.luau", "function step() set(find('play'), 'Look', 'normal', 2) end"),
        ];
        let mut files = files.map(|(name, text)| (name.to_owned(), text.as_bytes().to_vec())).to_vec();
        let mia = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/smiles/art/mia.glb");
        files.push(("mia.glb".to_owned(), std::fs::read(mia).unwrap()));
        let mut session = crate::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
        session.step().unwrap();
        let world = session.world();
        let read = |thing: &str, part: &str, field: &str| {
            world.get(world.named(thing).unwrap(), world.component(part).unwrap(), field).unwrap()
        };
        assert_eq!(read("play", "Look", "normal"), frost_core::Value::I32(2));
        assert_eq!(read("guard", "Gaze", "seen"), frost_core::Value::Bool(true));
        assert!(session.warnings().iter().all(|said| !said.starts_with("W0474")));
    }
}
