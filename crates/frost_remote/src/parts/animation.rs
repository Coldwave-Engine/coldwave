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
}

/// Whether a game has specks, decided from its texts before anything is declared: a game
/// has them when its project file (`text`), any scene with what it includes and any streamed
/// cell (`named`, let go here), or any script or library, Luau or C#, names `Emitter` or
/// `Burst`. Every way a thing gets an `Emitter` names it so (a scene's key, `spawn` and
/// `set` with the name, C#'s `World.Add` and `[State]`), and a speck is only ever one of a
/// `Burst` an `Emitter` let go. A name a script builds as it runs is not seen: the game then
/// has no `Emitter`, and the script's ask is refused as any undeclared component's is, the
/// same in `frost` and in a player. A program built without specks refuses a game that has
/// them (`E0607`), as one without 3D refuses a 3D game.
pub(crate) fn speckled(
    named: Vec<String>,
    text: &str,
    project: Option<&(Project, std::path::PathBuf)>,
    source: &crate::game::Source,
    path: &Path,
) -> Result<bool, RemoteError> {
    let names = |text: &str| text.contains(frost_core::EMITTER) || text.contains(frost_core::BURST);
    let scripts = |(project, folder): &(Project, std::path::PathBuf)| {
        project
            .libraries
            .iter()
            .chain(&project.scripts)
            .any(|script| source.read(&folder.join(script)).is_ok_and(|script| names(&script)))
    };
    let speckled = names(text) || named.iter().any(|scene| names(scene)) || project.is_some_and(scripts);
    #[cfg(not(feature = "specks"))]
    if speckled {
        return Err(RemoteError::NoSpecks { path: path.to_owned() });
    }
    #[cfg(feature = "specks")]
    let _ = path;
    Ok(speckled)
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
    /// has specks ([`speckled`]), in the place they always had, so its components keep
    /// their ids; a game with none has two fewer, whose empty stores no checksum read.
    pub(crate) fn new(
        world: &mut World,
        project: &Project,
        path: &Path,
        speckled: bool,
    ) -> Result<Self, RemoteError> {
        let declare = |error| RemoteError::Declare { path: path.to_owned(), error };
        world.declare(frost_core::spin_schema()).map_err(declare)?;
        #[cfg(feature = "specks")]
        if speckled {
            world.declare(frost_core::emitter_schema()).map_err(declare)?;
            world.declare(frost_core::burst_schema()).map_err(declare)?;
        }
        #[cfg(not(feature = "specks"))]
        let _ = speckled;
        if project.space != frost_core::Space::Three {
            world.declare(frost_core::follow_schema_2d()).map_err(declare)?;
            world.declare(frost_core::shake_schema()).map_err(declare)?;
        }
        if project.space == frost_core::Space::Three {
            world.declare(frost_core::follow_schema()).map_err(declare)?;
            world.declare(frost_core::pose_schema()).map_err(declare)?;
            world.declare(frost_core::bone_schema()).map_err(declare)?;
            world.declare(frost_core::gait_schema()).map_err(declare)?;
            world.declare(frost_core::acts_schema()).map_err(declare)?;
            world.declare(frost_core::layer_schema()).map_err(declare)?;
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
            });
            Ok(Self {
                animator: frost_anim::Animator::new(world, clips.collect()).map_err(declare)?,
                poses: project.poses.clone(),
                acting: project.acting.clone(),
                early: Vec::new(),
            })
        }
        #[cfg(not(feature = "anim"))]
        {
            let _ = world;
            match project.unread_clips {
                false => Ok(Self {
                    poses: project.poses.clone(),
                    acting: project.acting.clone(),
                    early: Vec::new(),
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
        self.early = world
            .component(frost_core::POSE)
            .into_iter()
            .flat_map(|p| world.entities(p))
            .filter(|e| {
                crate::bones::exact(world, *e)
                    || crate::bones::over(world, *e).is_some_and(|o| crate::bones::exact(world, o))
            })
            .collect();
        frost_core::pose_entities(world, dt, &self.poses, &self.acting.blends, &self.early);
    }

    /// The animation stage of a step, right after the scripts': what spins turns (`Spin`,
    /// in every build), acts choose their poses and poses go on (`Acts` and `Pose`, in every
    /// 3D build), then clips and tweens play.
    pub(crate) fn step(&mut self, world: &mut World, dt: f32) -> Result<(), RemoteError> {
        frost_core::spin(world, dt);
        // Acts and poses are a 3D world's: a program without 3D has none. Each statement is
        // left out by the feature itself ([`frost_gfx::Three`]): in a block, `later` would
        // be let go sooner, and a 3D player's code would not be what it was.
        // What acts send as a state is entered is read by scripts next step, as a clip's is.
        #[cfg(feature = "3d")]
        if world.component(frost_core::ACTS).is_some_and(|acts| world.len(acts) > 0) {
            world.keep_events();
        }
        #[cfg(feature = "3d")]
        frost_core::act(world, dt, &self.acting.acts, &self.poses, &self.acting.blends).map_err(
            |reason| RemoteError::Material {
                code: "E0606",
                path: "the running game".into(),
                reason: reason.trim_start_matches("E0606: ").to_owned(),
            },
        )?;
        #[cfg(feature = "3d")]
        let later: Vec<_> = world
            .component(frost_core::POSE)
            .into_iter()
            .flat_map(|p| world.entities(p))
            .filter(|e| !self.early.contains(e) && !crate::bones::exact(world, *e))
            .collect();
        #[cfg(feature = "3d")]
        if !later.is_empty() && !self.poses.is_empty() {
            world.keep_events();
        }
        #[cfg(feature = "3d")]
        frost_core::pose_entities(world, dt, &self.poses, &self.acting.blends, &later);
        frost_core::age(world, dt).map_err(RemoteError::Emit)?;
        frost_core::shake(world, dt);
        #[cfg(feature = "anim")]
        return self.animator.step(world, dt).map_err(RemoteError::Anim);
        #[cfg(not(feature = "anim"))]
        {
            let _ = (world, dt);
            Ok(())
        }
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
