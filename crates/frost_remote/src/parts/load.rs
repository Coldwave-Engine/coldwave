//! How a game is built from its files: the project and its parts read in, and what a
//! check of them finds. The rest of the game is in `game.rs`.

use std::path::{Path, PathBuf};

use frost_core::{FixedTime, InputFrame, InputMap, World};

use super::included::parts;
use crate::error::RemoteError;
use crate::game::{load_parts, Carried, Game, Source, STEP_HZ};
use crate::parts::{has_key, has_node, physical, Animation, Interface, Painter, Physics, Scripts, Sounds};
use crate::project::{self, Project};
use crate::saves::Store;
use crate::tuning::Tuning;

/// The `Pass` parts of `world` giving numbers to a pass of `graph` that reads neither (`copy`,
/// `blur`, a pass that draws; a game's own effect reads what it reads), as warnings of `file`.
fn numberless(world: &World, graph: &frost_gfx::graph::Graph, file: &Path) -> Vec<(PathBuf, String)> {
    let Some(pass) = world.component("Pass") else { return Vec::new() };
    let Some(ofs) = world.column_str(pass, "of") else { return Vec::new() };
    let mut found = Vec::new();
    // A pass that draws may be given its rest alone (`on`), which it reads.
    let column = |field: &str| world.column_f32(pass, field);
    let Some((thresholds, strengths)) = column("threshold").zip(column("strength")) else { return found };
    let given = thresholds.iter().zip(strengths.iter()).map(|(a, b)| (a, b) != (0.6, 1.0));
    for ((entity, of), given) in world.entities(pass).zip(ofs).zip(given) {
        let Some(spec) = graph.passes.iter().find(|spec| spec.name == *of) else { continue };
        let reads = |name: &str| {
            matches!(name, "bright" | "add" | "panini" | "ao" | "ao_blur")
                || graph.effects.iter().any(|own| own.name == name)
        };
        let what = match &spec.work {
            frost_gfx::graph::Work::Effect { name, .. } if reads(name) => continue,
            frost_gfx::graph::Work::Outline { .. } => continue,
            frost_gfx::graph::Work::Effect { name, .. } => format!("runs `{name}`"),
            work if work.rests() && !given => continue,
            _ => "draws".to_owned(),
        };
        let who = world.name_of(entity).map_or_else(|| "an entity".to_owned(), |name| format!("`{name}`"));
        found.push((
            file.to_owned(),
            format!(
                "W0457 {}: {who} has a Pass that gives pass `{of}` its threshold and strength, and that pass {what}, which reads neither: they change nothing. `bright` reads the threshold, `add`, `panini` and an outline the strength.",
                frost_platform::slashed(file)
            ),
        ));
    }
    found
}

/// A `Sky` in a game whose own frame graph has passes and none that draws the sky, as a
/// warning about the scene in `file`: its sun lights the meshes, and the sky is not seen.
fn skyless(world: &World, graph: &frost_gfx::graph::Graph, file: &Path) -> Option<(PathBuf, String)> {
    let drawn =
        graph.passes.is_empty() || graph.passes.iter().any(|pass| pass.work == frost_gfx::graph::Work::Sky);
    let sky = world.component("Sky")?;
    let entity = world.entities(sky).next().filter(|_| !drawn)?;
    let who = world.name_of(entity).map_or_else(|| "an entity".to_owned(), |name| format!("`{name}`"));
    Some((
        file.to_owned(),
        format!(
            "W0458 {}: {who} has a Sky, and the project's [render] has no pass that draws it: its sun lights the meshes and the sky is not seen. Add `{{ name = \"sky\", draw = \"sky\" }}` to `passes`, before the meshes.",
            frost_platform::slashed(file)
        ),
    ))
}

/// The fields of `world` that say they name an entity and hold a name no entity has, as
/// warnings about the scene in `file`: one line each, starting with the code.
fn unnamed(world: &World, file: &Path) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for component in world.components() {
        let schema = world.schema(component);
        for field in schema.fields().iter().filter(|field| field.role == frost_core::Role::Entity) {
            for entity in world.entities(component) {
                let Ok(frost_core::Value::Str(named)) = world.get(entity, component, &field.name) else {
                    continue;
                };
                if named.is_empty() || world.named(&named).is_some() {
                    continue;
                }
                let who =
                    world.name_of(entity).map_or_else(|| "an entity".to_owned(), |name| format!("`{name}`"));
                found.push((
                    file.to_owned(),
                    format!(
                        "W0436 {}: {who} has {}.{} = \"{named}\", and no entity of the scene has that name. Write the name of one, or \"\" for none. A check reads the scene as its files say: an entity a script spawns later is not seen.",
                        frost_platform::slashed(file),
                        schema.name(),
                        field.name
                    ),
                ));
            }
        }
    }
    found
}

/// Every project file a game was loaded from, in this test program (`copies.rs` counts).
#[cfg(test)]
pub(crate) static LOADED: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

impl Game {
    /// Builds the game from the project file, or bare scene, at `path` in `source`.
    /// `seed` starts the random source in place of the project's own seed, and `size`
    /// is the frame's in place of the project's.
    /// It starts from the saves in `carried`, or with none given from the saves the
    /// project declares, and with the tuning values there in place of the project's.
    /// With `debugged` the script debugger is attached before any script is loaded, so
    /// every script is compiled with the names of its locals and no code runs twice.
    pub(crate) fn load_from(
        path: &Path,
        source: &Source,
        seed: Option<u64>,
        size: Option<(u32, u32)>,
        track: bool,
        carried: Carried,
        debugged: bool,
    ) -> Result<Self, RemoteError> {
        #[cfg(test)]
        LOADED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(path.to_owned());
        Self::build(path, source, (seed, size), track, carried, &mut None, debugged)
    }

    /// Loads the game at `path` only to find what is wrong with it: every error that
    /// loading would stop at, as far as loading can go on past each. A script or a
    /// picture that fails does not hide the next one; a scene that fails does not hide
    /// the scripts. The scripts' top level runs, and `on_scene` for the scene the game
    /// starts in when nothing before it failed, as a load runs them; nothing is stepped.
    /// Returns the errors and the files that were read.
    #[cfg(feature = "protocol")]
    pub(crate) fn problems(path: &Path, source: &Source) -> (Vec<RemoteError>, Option<Self>) {
        let mut found = Some(Vec::new());
        let game = Self::build(path, source, (None, None), false, Carried::default(), &mut found, false);
        let mut found = found.unwrap_or_default();
        match game {
            Ok(game) => (found, Some(game)),
            Err(error) => {
                found.push(error);
                (found, None)
            }
        }
    }

    /// The one way a game is built from its files. With a list in `found`, an error
    /// that leaves something else to look at is put on the list and the build goes on;
    /// the game it then returns is not whole and is only good for its list of files.
    fn build(
        path: &Path,
        source: &Source,
        (seed, size): (Option<u64>, Option<(u32, u32)>),
        track: bool,
        carried: Carried,
        found: &mut Option<Vec<RemoteError>>,
        debugged: bool,
    ) -> Result<Self, RemoteError> {
        // Notes an error and goes on, or stops at it.
        fn pass<T>(
            found: &mut Option<Vec<RemoteError>>,
            step: Result<T, RemoteError>,
        ) -> Result<Option<T>, RemoteError> {
            match (step, found) {
                (Ok(value), _) => Ok(Some(value)),
                (Err(error), Some(found)) => {
                    found.push(error);
                    Ok(None)
                }
                (Err(error), None) => Err(error),
            }
        }
        let text = source.read(path)?;
        let project = project::parse(&text)
            .map_err(|error| RemoteError::Project { path: path.to_owned(), error })?
            .map(|project| (project, path.parent().unwrap_or(Path::new("")).to_owned()));
        let read_as = project.as_ref().map(|(project, _)| Box::new(project.clone()));
        // A game with screens (UI 2) runs their script and has the actions that drive the
        // focus; in the tools its screens are compiled first, so every scene reads what
        // they make now.
        #[cfg(feature = "screens")]
        #[allow(unused_mut)]
        let mut screen_files: Vec<std::path::PathBuf> = Vec::new();
        #[cfg(feature = "screens")]
        let project = match project {
            Some((mut project, folder)) => {
                let screens = crate::screens::of(&project, &folder, source);
                if !screens.is_empty() {
                    crate::screens::furnish(&mut project);
                    #[cfg(feature = "tsx")]
                    {
                        let (read, faults) = crate::screens::compile(&project, &folder, source, &screens);
                        screen_files = read;
                        for fault in faults {
                            pass(found, Err::<(), _>(fault))?;
                        }
                    }
                }
                Some((project, folder))
            }
            None => None,
        };
        // Another frame than the project's: the same game tried at another shape, asked
        // for or the one its recording was made in.
        let written_size = project.as_ref().map_or(Project::default().size, |(project, _)| project.size);
        let sized = |mut project: Project| {
            let filled = carried
                .screen
                .filter(|_| project.fill && !project.netted)
                .map(|screen| crate::shipped::filled(written_size, project.under == Some(true), screen));
            project.size = filled.or(size).or(project.recorded_frame).unwrap_or(project.size);
            project.safe = carried.safe.or(project.recorded_safe).unwrap_or_default();
            project
        };
        let project = project.map(|(project, folder)| (sized(project), folder));
        // Another scene to start in: the one it names takes the project's place, which
        // becomes one of the others.
        let project = project.map(|(mut project, folder)| {
            if let Some(scene) = carried.scene.filter(|scene| *scene != project.scene) {
                project.scenes.retain(|other| other != scene);
                let was = std::mem::replace(&mut project.scene, scene.to_owned());
                project.scenes.insert(0, was);
            }
            (project, folder)
        });
        let settings = sized(project.as_ref().map(|(project, _)| project.clone()).unwrap_or_default());
        // Only a program without 3D can refuse a 3D game ([`frost_gfx::Three`]).
        #[cfg(not(feature = "3d"))]
        if super::three(&settings) {
            return Err(RemoteError::NoThree { path: path.to_owned() });
        }
        let seed = seed.unwrap_or(settings.seed);
        let mut world = World::new();
        world.seed(seed);
        world.track(track);
        let mut scene_files = Vec::new();
        let declare = |error| RemoteError::Declare { path: path.to_owned(), error };
        // Every scene of the game, read once to learn whether any gives an entity one of
        // the physics' components. One that cannot be read is reported below.
        // And the most scene text it loads at once (`Session::large_scenes`): a scene with
        // what it includes, or every streamed cell, which all load as the game starts.
        let mut named = Vec::new();
        #[cfg(feature = "protocol")]
        let mut largest = 0;
        #[cfg_attr(not(feature = "protocol"), allow(unused_variables, unused_mut))]
        let mut most = |named: &[String], from: usize| {
            #[cfg(feature = "protocol")]
            {
                largest = named[from..].iter().map(String::len).sum::<usize>().max(largest);
            }
        };
        match &project {
            Some((project, folder)) => {
                for scene in std::iter::once(&project.scene).chain(&project.scenes) {
                    let file = folder.join(scene);
                    let read = source.read(&file).and_then(|text| parts(source, folder, &file, text));
                    let from = named.len();
                    named.extend(read.into_iter().flatten().map(|(_, text)| text));
                    most(&named, from);
                }
            }
            None => named.push(text.clone()),
        }
        if let Some(spec) = &settings.stream {
            let (folder, from) = (path.parent().unwrap_or(Path::new("")), named.len());
            for name in &spec.names {
                named.push(source.read(&folder.join(&spec.folder).join(name))?);
            }
            most(&named, from);
        } else if project.is_none() {
            most(&named, 0);
        }
        let physical = physical(&settings, named.iter());
        // `Font` likewise: with the project's text styles, or where a scene asks for one.
        let fonts = !settings.fonts.is_empty() || named.iter().any(|scene| has_key(scene, "Font"));
        // A 3D game's one `Transform` (`space = "3d"`), which the renderer finds. A 2D
        // game's is declared by the renderer as it always was, so nothing of it moves.
        if settings.space == frost_core::Space::Three {
            world.declare(settings.space.transform()).map_err(declare)?;
        }
        // A 3D game with no frame graph of its own draws its sky when a scene gives a thing
        // a `Sky`: scripts are not read to decide it, as for the physics.
        let sky =
            settings.space == frost_core::Space::Three && named.iter().any(|scene| has_key(scene, "Sky"));
        let mut painter = Painter::new(&mut world, &settings, fonts, sky).map_err(declare)?;
        // Glass, where a scene gives a thing a `Backdrop`: what is under its lowest layer, blurred.
        if let Some(layer) = super::graph::Drawing::glass_layer(&named, &settings.layers) {
            painter.glass(layer);
        }
        #[cfg(feature = "lights2d")]
        painter.light(&mut world, &named, &settings).map_err(declare)?;
        // What its scenes say it can draw, which the device makes as it loads; scripts add theirs.
        #[cfg(feature = "render")]
        let three = settings.space == frost_core::Space::Three;
        #[cfg(feature = "render")]
        if three {
            painter.can_draw = named
                .iter()
                .fold(painter.can_draw, |can, scene| can.or(super::graph::drawn_with(scene, true)));
            // The cells of a streamed world are in it together.
            #[cfg(feature = "3d")]
            if settings.stream.is_some() {
                let lamps: usize = named.iter().map(|scene| super::said::lamps(scene).count()).sum();
                painter.can_draw.many |= lamps > frost_gfx::LIGHTS;
            }
        }
        // What is asked of these texts below, asked now: they are a copy of every scene, as
        // large as the scenes, let go before the scene is loaded beside them.
        let in_scene =
            |text: &String| ["Clip =", "Tween =", "Reach ="].iter().any(|part| text.contains(part));
        let streamed_animated = settings.stream.is_some() && named.iter().any(in_scene);
        let effects =
            super::animation::effects(named, &text, settings.space, project.as_ref(), source, path)?;
        #[cfg(all(feature = "render", feature = "basis"))]
        painter.kinds.chosen.clone_from(&settings.pictures);
        #[cfg_attr(not(feature = "anim"), allow(unused_mut))]
        let mut animation = Animation::new(&mut world, &settings, path, effects)?;
        let mut physics = Physics::new(&mut world, &settings, physical).map_err(declare)?;
        // What an entity is under: in every game (a part no entity has costs nothing).
        world.declare(frost_core::parent_schema()).map_err(declare)?;
        // Which player is shown it: in every game likewise.
        world.declare(frost_core::for_schema()).map_err(declare)?;
        // The words a thing is known by: in every game too (`world.query {tag}`).
        world.declare(tags_schema()).map_err(declare)?;
        // The names the project gives its drawing layers, on the fields that hold one.
        crate::project::layers::name(&mut world, &settings.layers);
        let mut map = InputMap::new();
        for name in &settings.actions {
            map.declare(name);
        }
        // Said here, by `frost check` and an export too, and not once a room is asked for.
        #[cfg(feature = "relayed")]
        if project.as_ref().is_some_and(|(project, _)| project.net_relay.is_some()) {
            let width = u16::try_from(map.len() + 1).unwrap_or(u16::MAX);
            if let Some(problem) = crate::net::relay::too_many_actions(width) {
                return Err(crate::net::refused("E0588", problem));
            }
        }
        let mut interface = Interface::new(&settings, &map, path)?;
        let mut files = vec![path.to_owned()];
        // The screens and their themes, so a saved one is taken in.
        #[cfg(feature = "screens")]
        files.extend(screen_files);
        // How many scenes the load reads, for whoever watches it (`crate::progress`).
        let scene_total = project.as_ref().map_or(1, |(project, _)| 1 + project.scenes.len());
        let (scene_path, scene_text) = match &project {
            Some((project, folder)) => {
                for (schema, line) in project.components.iter().zip(&project.declared) {
                    // A name the engine has already declared is its own: said so, with when.
                    if world.component(schema.name()).is_some() {
                        let (name, line) = (schema.name().to_owned(), *line);
                        let since = crate::owned::taken_in(&name);
                        return Err(RemoteError::EngineOwns { path: path.to_owned(), name, line, since });
                    }
                    world.declare(schema.clone()).map_err(declare)?;
                }
                let scene = folder.join(&project.scene);
                files.push(scene.clone());
                let text = pass(found, source.read(&scene))?;
                (scene, text)
            }
            None => (path.to_owned(), Some(text)),
        };
        // A file is named from the project file's folder; a bare scene's from its own.
        let beside = path.parent().unwrap_or(Path::new("")).to_owned();
        let (mut scenes, mut strays) = (Vec::new(), Vec::new());
        // The names in the scene the game starts in that name nothing: kept apart until
        // the interface and the physics have taken the scene.
        let mut unnamed = Vec::new();
        // What a check finds in a scene that a game loaded to be played meets as it starts:
        // a `Font` that asks for a text style the project does not have.
        let mut unstyled = Vec::new();
        // Where the scene the game starts in placed its things, for `world.entities`.
        #[cfg(feature = "protocol")]
        let mut written = None;
        let loaded = scene_text.map(|text| {
            let parts = parts(source, &beside, &scene_path, text)?;
            for (file, _) in &parts {
                if !files.contains(file) {
                    files.push(file.clone());
                }
            }
            interface.declare(&mut world, &settings, parts.iter().map(|(_, text)| text)).map_err(declare)?;
            let loaded = load_parts(&mut world, &parts, &mut scene_files)
                .and_then(|placed| animation.check(&world).map(|()| placed))
                .and_then(|placed| crate::parents::check(&world, &scene_path).map(|()| placed));
            if found.is_some() {
                strays.extend(crate::strays::warnings(&world, &scene_path));
                #[cfg(all(feature = "protocol", feature = "terrain"))]
                strays.extend(painter.terrain_warnings(&world, &scene_path));
                unnamed.extend(self::unnamed(&world, &scene_path));
                unstyled.extend(loaded.as_ref().ok().and_then(|_| painter.check_styles(&world).err()));
            }
            if let Some((project, _)) = &project {
                #[cfg(feature = "protocol")]
                if let Ok(placed) = &loaded {
                    let folder = path.parent().unwrap_or(Path::new(""));
                    written =
                        Some(crate::written::Written::placed(&project.scene, &parts, placed, &world, folder));
                }
                scenes.push((project.scene.clone(), parts));
            }
            let named = project.as_ref().map_or_else(
                || scene_path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                |(project, _)| project.scene.clone(),
            );
            crate::progress::tell("scene", 1, scene_total, &named);
            loaded.map(drop)
        });
        // With no scene there are no entities for the scripts to find.
        let mut whole = match loaded {
            Some(loaded) => pass(found, loaded)?.is_some(),
            None => false,
        };

        // A bare scene names its pictures from its own folder, as a project's scene does
        // from the project file's.
        let (project, folder) = project.unwrap_or_else(|| (Project::default(), beside.clone()));
        #[cfg(feature = "protocol")]
        let declared: Vec<(String, usize)> = {
            let names = project.components.iter().map(|schema| schema.name().to_owned());
            names.zip(project.declared.iter().copied()).collect()
        };
        // The other scenes: each is loaded once into a world of its own, to find what is
        // wrong with it now and to learn which pictures it names.
        let mut pictured = Vec::new();
        for (at, name) in project.scenes.iter().enumerate() {
            crate::progress::tell("scene", at + 2, scene_total, name);
            let file = folder.join(name);
            let read = source.read(&file).and_then(|text| parts(source, &folder, &file, text));
            let Some(parts) = pass(found, read)? else {
                files.push(file);
                continue;
            };
            for (file, _) in &parts {
                if !files.contains(file) {
                    files.push(file.clone());
                }
            }
            interface.declare(&mut world, &settings, parts.iter().map(|(_, text)| text)).map_err(declare)?;
            let mut trial = world.clone();
            trial.living().collect::<Vec<_>>().into_iter().for_each(|entity| {
                trial.despawn(entity);
            });
            if pass(
                found,
                load_parts(&mut trial, &parts, &mut scene_files)
                    .and_then(|_| animation.check(&trial))
                    .and_then(|()| crate::parents::check(&trial, &file)),
            )?
            .is_some()
            {
                if found.is_some() {
                    strays.extend(crate::strays::warnings(&trial, &file));
                    #[cfg(all(feature = "protocol", feature = "terrain"))]
                    strays.extend(painter.terrain_warnings(&trial, &file));
                    strays.extend(self::unnamed(&trial, &file));
                    unstyled.extend(painter.check_styles(&trial).err());
                }
                pictured.extend(painter.scanned_images(&trial));
                scenes.push((name.clone(), parts));
            }
        }
        let mut streamed = project
            .stream
            .as_ref()
            .map(|spec| crate::stream::load(spec, source, &folder, &world, &mut files))
            .transpose()?;
        if let Some((grid, trial)) = &mut streamed {
            pictured.extend(painter.scanned_images(trial));
            let names: std::collections::BTreeSet<_> =
                grid.cells.iter().flat_map(|c| c.things.iter().map(|(n, _)| n.as_str())).collect();
            for (_, parts) in &scenes {
                for (file, text) in parts {
                    for (name, _) in frost_scene::lines(text).unwrap_or_default() {
                        if names.contains(name.as_str()) {
                            return Err(crate::stream::error(file, format!("E0576 `{name}` is in a cell and a base scene; give each thing a unique name")));
                        }
                    }
                }
            }
        }
        if let Some(found) = found {
            found.extend(unstyled);
        }
        // Whether the game animates anything: it has clips, a scene gives an entity one of
        // the three components, or it has scripts, any of which may start a tween (by a
        // name of its own for `tween`, or from a library: nothing in the text says).
        // An exported player links animation only then.
        #[cfg(feature = "anim")]
        let clips = !project.clips.is_empty();
        #[cfg(not(feature = "anim"))]
        let clips = project.unread_clips;
        let animated = clips
            || !project.scripts.is_empty()
            || streamed_animated
            || scenes.iter().any(|(_, parts)| parts.iter().any(|(_, text)| in_scene(text)));
        let interfaced = project.ui.is_some()
            || scenes.iter().any(|(_, parts)| parts.iter().any(|(_, text)| has_node(text)));
        #[cfg(feature = "protocol")]
        let given = |key: &str| {
            scenes.iter().any(|(_, parts)| parts.iter().any(|(_, text)| super::has_key(text, key)))
        };
        #[cfg(feature = "protocol")]
        let masked = (given("Mask"), given("Order"));
        let mut scripts = Scripts::new(settings.size, project.hearing);
        // Compiled once where the files cannot change: a page loads its game again in play.
        #[cfg(feature = "luau")]
        if source.unchanging() {
            let kept = carried.before.and_then(|game| game.scripts.host().bytecode());
            scripts.host_mut().keep_bytecode(kept.unwrap_or_default());
        }
        scripts.set_safe(settings.safe);
        scripts.set_ear(carried.shown);
        #[cfg(feature = "render")]
        painter.renderer.show(carried.shown);
        scripts.set_tiers(project.tiers());
        scripts.set_display(project.display);
        painter.set_scale(project.display.scale);
        painter.set_rate(project.display.fps);
        scripts.at(&folder);
        #[cfg(feature = "dotnet")]
        if carried.deferred {
            scripts.defer_csharp();
        }
        scripts.bindings(&settings.keys);
        #[cfg(feature = "render")]
        scripts.measure(painter.renderer.text_measure());
        // What `net.state` says before the program tells it more: alone, for a game the
        // network can play here.
        let phase = match settings.netted && cfg!(feature = "net") {
            true => frost_core::NetPhase::Alone,
            false => frost_core::NetPhase::Off,
        };
        let window = if settings.netted { settings.net.window as u8 } else { 0 };
        scripts.set_net(&frost_core::NetState {
            phase,
            players: settings.players,
            window,
            #[cfg(feature = "net")]
            invited: crate::net::invited().filter(|_| settings.netted),
            ..Default::default()
        });
        #[cfg(all(feature = "protocol", feature = "script"))]
        scripts.keep_prints();
        #[cfg(feature = "debug")]
        if debugged {
            scripts.debug_csharp()?;
            scripts.host_mut().attach().map_err(RemoteError::Script)?;
        }
        #[cfg(not(feature = "debug"))]
        let _ = debugged;
        scripts.ask(&physics);
        // `ground.at`: the grounds the painter keeps, filled as the models are loaded below.
        scripts.grounds(&painter.grounds);
        #[cfg(feature = "ui")]
        scripts.focused();
        // Before any script is read: one may look at a save as it loads.
        let saves = carried.start.unwrap_or_else(|| Store::new(project.saves.clone(), false));
        scripts.keep(saves.clone());
        // Before any script runs: one may read a value as it loads.
        let tuning = Tuning::new(project.tuning.clone(), carried.tuned);
        scripts.tune(&tuning);
        // Libraries first: a script may take one in as it loads.
        let (mut libraries, mut shared) = (Vec::new(), true);
        let script_total = project.libraries.len() + project.scripts.len();
        for (at, library) in project.libraries.iter().enumerate() {
            let file = folder.join(library);
            let read = source.read(&file);
            let read = read.and_then(|text| {
                #[cfg(feature = "render")]
                if three {
                    painter.can_draw = painter.can_draw.or(super::graph::drawn_with(&text, false));
                }
                scripts.add_library(library, &text)
            });
            shared &= pass(found, read)?.is_some();
            libraries.push(file);
            crate::progress::tell("scripts", at + 1, script_total, library);
        }
        // Data files: values a script reads as it loads or as it runs.
        for name in &project.data {
            let file = folder.join(name);
            let read = source.read(&file).and_then(|text| {
                crate::data::read(&text).map_err(|error| RemoteError::Project { path: file.clone(), error })
            });
            match pass(found, read)? {
                Some(values) => scripts.add_data(name, values),
                None => shared = false,
            }
            libraries.push(file);
        }
        // A script that takes in a library that failed would only fail for that reason.
        whole &= shared;
        let scripts_at = files.len();
        for (at, script) in project.scripts.iter().enumerate() {
            files.push(folder.join(script));
            if !shared {
                continue;
            }
            // The screens, which the engine runs from their form.
            #[cfg(feature = "screens")]
            if script == crate::screens::SCRIPT {
                let form = folder.join(crate::screens::FORM);
                files.pop();
                files.push(form.clone());
                let ran = source.read(&form).and_then(|form| scripts.run_screens(&form, &mut world));
                whole &= pass(found, ran)?.is_some();
                continue;
            }
            let loaded = source.read(&folder.join(script)).and_then(|text| {
                #[cfg(feature = "render")]
                if three {
                    painter.can_draw = painter.can_draw.or(super::graph::drawn_with(&text, false));
                }
                scripts.load(script, &text)
            });
            whole &= pass(found, loaded)?.is_some();
            crate::progress::tell("scripts", project.libraries.len() + at + 1, script_total, script);
        }
        files.extend(libraries);
        // Every scene and script is read: the graph is made for what they say it can draw.
        #[cfg(feature = "render")]
        painter.as_it_can_draw();
        if whole {
            pass(found, scripts.settle(&mut world))?;
        }
        let later = source.later();
        let mut sounds = Sounds::new();
        #[cfg(feature = "audio")]
        {
            sounds.limit = project.limit;
        }
        for name in &project.sounds {
            let file = folder.join(name);
            pass(found, later.sound((&mut sounds, source), (name, &file), source.read_bytes(&file)))?;
            files.push(file);
        }
        if found.is_some() && project.for_web {
            let long = sounds.long_for_web().into_iter();
            strays.extend(long.map(|(at, warning)| (folder.join(&sounds.names[at]), warning)));
        }
        // One name written in two places, or in the place only a browser reads.
        if found.is_some() {
            strays.extend(project.doubled_title().map(|warning| (path.to_owned(), warning)));
            #[cfg(all(feature = "protocol", feature = "lights2d"))]
            strays.extend(super::lit2d::warnings(&world, &scene_path));
        }
        // A `Pass` that gives its numbers to a pass that reads neither.
        if let (Some(_), Some(graph)) = (&found, &project.render) {
            strays.extend(numberless(&world, graph, &scene_path));
            strays.extend(skyless(&world, graph, &scene_path));
        }
        // What scripts asked for as they loaded, checked only when everything is there to check it.
        let asked = scripts.take_sounds();
        if whole && found.as_ref().is_none_or(Vec::is_empty) {
            pass(found, sounds.ask(asked, 0))?;
        }
        // The text styles: every file of each, in the style's order.
        for font in &project.fonts {
            let mut read = Vec::new();
            for name in &font.files {
                let file = folder.join(name);
                if let Some(bytes) = pass(found, source.read_bytes(&file))? {
                    read.push(bytes.into_owned());
                }
                // A file two styles name is one file of the game.
                if !files.contains(&file) {
                    files.push(file);
                }
            }
            if read.len() == font.files.len() {
                pass(found, painter.load_font(font, read, path))?;
            }
        }
        // The interface is laid out once the text styles are there to measure its words.
        if whole {
            pass(found, interface.settle(&mut world, &mut painter))?;
        }
        // The pictures the project lists, then those the scene's sprites name, then the
        // materials' and effects' own.
        let mut images = Vec::new();
        let owned = project.render.iter().flat_map(frost_gfx::graph::Graph::own_pictures).cloned();
        for name in
            project.images.iter().cloned().chain(painter.scanned_images(&world)).chain(pictured).chain(owned)
        {
            if !images.contains(&name) {
                images.push(name);
            }
        }
        #[cfg(all(feature = "render", feature = "protocol"))]
        let mut ahead = painter.cook_ahead(&images, (&folder, source));
        #[cfg(not(all(feature = "render", feature = "protocol")))]
        let mut ahead = ();
        for (at, name) in images.iter().enumerate() {
            #[cfg(feature = "render")]
            if carried.before.is_some_and(|before| painter.picture_again(name, &before.painter)) {
                files.push(folder.join(name));
                #[cfg(feature = "normals2d")]
                files.extend(painter.normal_of(name, &folder, source));
                continue;
            }
            let (file, loaded) = painter.picture_from(name, &folder, source, &mut ahead);
            pass(found, later.picture((&mut painter, source), (name, &file), loaded))?;
            files.push(file);
            #[cfg(feature = "normals2d")]
            files.extend(painter.normal_of(name, &folder, source));
            crate::progress::tell("pictures", at + 1, images.len(), name);
        }
        // A clip of an atlas's frames names them now its atlas is loaded; an Aseprite file's
        // tags are clips of their own.
        #[cfg(feature = "anim")]
        pass(found, animation.name_frames(&project, &painter, path))?;
        #[cfg(all(feature = "anim", feature = "protocol", feature = "render"))]
        pass(found, animation.tag_clips(&painter, path, &world))?;
        #[cfg(all(feature = "anim", feature = "render"))]
        painter.hand_flipbooks(&animation);
        // A 3D game's materials and the models its meshes name.
        let checked = (path, found.is_some());
        let keep = &mut |step| pass(found, step).map(|_| ());
        let model_world = streamed.as_ref().map_or(&world, |(_, trial)| trial);
        // The models the project lists, and those a clip is borrowed from (`[poses]` `from`).
        let mut models = project.models.clone();
        for (_, file) in &project.acting.borrowed {
            if !models.contains(file) {
                models.push(file.clone());
            }
        }
        let read = (source, folder.as_path(), &models[..]);
        painter.load_models(
            model_world,
            checked,
            read,
            carried.before.map(|game| &game.painter),
            &mut files,
            keep,
        )?;
        // A model's clip goes round as the project's `[poses]` says, and lasts as long (E0486),
        // before the joints the world reads are posed from it.
        #[cfg(feature = "render")]
        pass(found, painter.arriving.fits(path))?;
        #[cfg(all(feature = "render", feature = "fur"))]
        painter.renderer.grow_ahead(source.later().coats.clone());
        #[cfg(feature = "render")]
        pass(found, painter.check_poses(&project.poses, path))?;
        // A model plays the clips it borrows from another's (E0604), bound once, now.
        #[cfg(feature = "render")]
        pass(found, painter.borrow_clips(&project.acting, path))?;
        #[cfg(feature = "render")]
        {
            painter.blends = std::sync::Arc::from(project.acting.blends.clone());
        }
        // A program without 3D has no skeletons ([`frost_gfx::Three`]): left out by the feature
        // itself, as a guard around the loop would change a 3D player's code.
        #[cfg(all(feature = "render", feature = "3d"))]
        for rigged in &painter.rigged {
            if let Some(rig) = &rigged.rig {
                let skeleton: std::sync::Arc<dyn frost_core::Skeleton> = std::sync::Arc::new(
                    crate::bones::Skeleton(rig.clone(), painter.blends.clone(), Default::default()),
                );
                world.set_skeleton(&rigged.name, skeleton.clone());
                if let Some((_, trial)) = &mut streamed {
                    trial.set_skeleton(&rigged.name, skeleton);
                }
            }
        }
        // The grounds the scene's `Ground` parts name, for a `Collider` of shape "ground".
        for (name, ground) in painter.grounds.0.borrow().iter() {
            physics.set_ground(name, ground);
        }
        #[cfg(feature = "render")]
        painter.give_models(&mut physics, (&world, &project.models), carried.before);
        // Alone, a person plays player 0 and whomever a key, a finger or the pointer is bound to.
        let mut input = InputFrame::new(project.players, &map);
        let bound = project.keys.iter().map(|key| key.player);
        let bound = bound.chain(project.fingers.iter().map(|finger| finger.player));
        for player in bound.chain(project.pointer.as_ref().map(|pointer| pointer.player)) {
            input.set_person(frost_core::PlayerId(player), true);
        }
        let recording_file = project.recording_file.as_ref().map(|name| folder.join(name));
        // A check reads the recording now, to say what is wrong with it; a game that is
        // loaded to be played may never need it.
        if let (Some(file), Some(_)) = (&recording_file, found.as_ref()) {
            let read = source.read(file).and_then(|text| {
                let free = project::unbounded(&project.actions, &project.keys);
                project::parse_recording(&text, &project.actions, project.players, &free)
                    .map(|_| ())
                    .map_err(|error| RemoteError::Project { path: file.clone(), error })
            });
            pass(found, read)?;
            files.push(file.clone());
        }
        if let Some((stream, trial)) = &streamed {
            animation.check(trial)?;
            painter.check_styles(trial)?;
            painter.check_images(trial, &images)?;
            crate::bones::checked(trial, path)?;
            physics.settle(trial)?;
            stream.reset(&mut world);
        }
        let mut game = Self {
            stream: streamed.map(|(grid, _)| grid),
            world,
            completed_checksum: None,
            painter,
            passing: false,
            bones: Default::default(),
            animation,
            physics,
            interface,
            scripts,
            script_names: project.scripts,
            libraries: project.libraries,
            map,
            players: project.players,
            seed,
            size: project.size,
            pace: crate::pace::Pace::new(project.display.fps),
            display: project.display,
            #[cfg(feature = "adapt")]
            adapted: 0,
            #[cfg(feature = "wgpu")]
            vsync: project.vsync,
            written_size,
            fill: project.fill,
            #[cfg(feature = "protocol")]
            background: project.background,
            #[cfg(feature = "protocol")]
            smooth: project.filter == frost_gfx::Filter::Linear,
            #[cfg(feature = "protocol")]
            pixel: project.pixel,
            edits: Vec::new(),
            code: Vec::new(),
            strayed: false,
            failed: None,
            web: project.web,
            credits_full: project.credits_full,
            csharp: project.csharp,
            net: project.net,
            icon: project.icon,
            stores: project.stores,
            landscape: project.landscape,
            safe: project.safe,
            // A phone game draws under the notch; its interface keeps clear by `frame.safe()`.
            under: project.under.unwrap_or(project.profile == crate::project::Profile::Phone),
            any_way: project.any_way,
            splash: (project.splash, None),
            fatal: project.fatal.clone(),
            profile: project.profile,
            netted: project.netted,
            net_start: project.net_start,
            net_address: project.net_address,
            net_relay: project.net_relay,
            made_from: project.made_from,
            net_begin_with: project.net_begin_with,
            net_asked: Vec::new(),
            #[cfg(feature = "page")]
            page_said: Vec::new(),
            title: project.title,
            played: input.clone(),
            before: input.clone(),
            input,
            recording: Vec::new(),
            recording_file,
            recorded_from: None,
            history: crate::runs::Runs::default(),
            activity: crate::activity::Activity::new(project.activity),
            keys: project.keys,
            pointer: project.pointer,
            fingers: project.fingers,
            controls: project.controls,
            shots: project.shots,
            replay: project.replay,
            read_as,
            reloaded: crate::reloaded::Reloaded { recorded: project.reloads, history: Vec::new() },
            taken: Vec::new(),
            #[cfg(feature = "protocol")]
            saved_code: Vec::new(),
            scenes_started: 0,
            #[cfg(feature = "protocol")]
            scene_read: frost_scene::Reading::default(),
            #[cfg(feature = "net")]
            scene_now: project.scene.clone(),
            tuning,
            #[cfg(feature = "protocol")]
            log: Default::default(),
            scene_files,
            #[cfg(feature = "protocol")]
            tracked_since: None,
            sounds,
            scenes,
            scripts_at,
            files,
            images,
            #[cfg(feature = "protocol")]
            declared,
            animated,
            physical,
            #[cfg(feature = "protocol")]
            three: super::three(&settings),
            styled: !project.fonts.is_empty(),
            #[cfg(all(feature = "protocol", feature = "terrain"))]
            terrained: !project.terrains.is_empty(),
            interfaced,
            #[cfg(feature = "protocol")]
            masked,
            #[cfg(feature = "protocol")]
            largest,
            #[cfg(feature = "protocol")]
            strays,
            time: FixedTime::new(STEP_HZ),
            #[cfg(feature = "debug")]
            held: None,
            #[cfg(all(feature = "protocol", feature = "script"))]
            printed: crate::printed::Log::default(),
            saves,
            id: project.id,
            #[cfg(feature = "protocol")]
            written: written.map(std::sync::Arc::new),
        };
        game.record(&project.recording);
        game.complete_checksum();
        // The scene a game starts in is filled like one a script loads. A check does it
        // too, when nothing before it failed: a game whose `on_scene` fails here does not
        // load, and "no problems" would be wrong for it. No step is ever run by a check.
        let sound = found.as_ref().is_none_or(Vec::is_empty);
        if let (true, Some(first)) = (whole && sound, game.scenes.first().map(|(name, _)| name.clone())) {
            let filled = game.scripts.scene_started(&mut game.world, &game.played, &game.map, &first);
            let asked = game.sounds.ask(game.scripts.take_sounds(), 0);
            pass(found, filled.and(asked))?;
            // What a game's screens (UI 2) showed and hid is laid out before the first
            // picture, as `Game::load_scene` lays out a later scene: step 0 is what they
            // say. Only for a game with screens, so no other game's step 0 moves.
            #[cfg(feature = "screens")]
            if game.script_names.iter().any(|script| script == crate::SCREENS_SCRIPT) {
                pass(found, game.interface.settle(&mut game.world, &mut game.painter))?;
            }
        }
        if let Some(stream) = &game.stream {
            pass(found, stream.validate(&game.world).map_err(|e| crate::stream::error(path, e)))?;
        }
        pass(found, crate::bones::checked(&game.world, path))?;
        pass(found, crate::looked::checked(&game.world, &game.map, &game.sounds.names, path))?;
        // A bare scene has no script to fill it: its pictures and text styles are held to now.
        if found.is_none() {
            game.painter.check_images(&game.world, &game.images)?;
        }
        // The bodies of the scene as it starts. A check does it too: a collider that
        // cannot be made is a mistake in the scene.
        if whole {
            pass(found, game.physics.settle(&game.world))?;
            // What follows a thing is put behind it, against those bodies: the first
            // picture is from there (as `Game::load_scene` does for a later scene).
            let frame = [f64::from(game.size.0), f64::from(game.size.1)];
            frost_core::hands(&mut game.world, 0.0);
            frost_core::gazes(&mut game.world, game.time.steps(), 0.0);
            frost_core::follow(&mut game.world, 0.0, game.physics.queries().as_deref(), frame);
        }
        // More lamps than the strongest that no text of its own says: one scene's many includes.
        #[cfg(all(feature = "render", feature = "3d"))]
        game.painter.count_lamps(&game.world);
        // The light bounced round the scene as it starts, baked now or taken from the cache;
        // a check does not bake.
        #[cfg(all(feature = "render", feature = "baked"))]
        if let (true, Some(baking)) = (whole && found.is_none(), &settings.baked) {
            game.painter.start_light(baking, source, &game.world, &scene_path)?;
        }
        // A name the interface or the physics refused the scene for is their error to
        // say, once: the warnings of that scene wait until they take it.
        #[cfg(feature = "protocol")]
        if !found.iter().flatten().any(RemoteError::of_a_subsystem) {
            let at = game.strays.iter().take_while(|(file, _)| *file == scene_path).count();
            game.strays.splice(at..at, unnamed);
        }
        game.complete_checksum();
        #[cfg(all(feature = "protocol", feature = "render"))]
        crate::cooking::hold_to_its_limit();
        Ok(game)
    }
}

/// The `Tags` part's name: the words a thing is known by (`world.query {tag}`).
pub(crate) const TAGS: &str = "Tags";

/// The `Tags` part, declared in every game.
pub(crate) fn tags_schema() -> frost_core::Schema {
    frost_core::Schema::new(TAGS).field("list", frost_core::Value::Str(String::new()))
}

/// What `read` gave, or `None` when it failed and `keep` kept the failure.
pub(super) fn keep_read<T>(
    keep: &mut dyn FnMut(Result<(), RemoteError>) -> Result<(), RemoteError>,
    read: Result<T, RemoteError>,
) -> Result<Option<T>, RemoteError> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(error) => keep(Err(error)).map(|()| None),
    }
}
