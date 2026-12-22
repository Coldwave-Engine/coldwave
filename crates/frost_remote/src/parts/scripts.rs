//! The game's scripts, behind one type: a program carries the host of each language it
//! was built with (`luau`, `csharp`) and refuses a script in a language it has no host of;
//! built without the `script` feature it carries neither.

use frost_core::{InputFrame, InputMap, SoundRequest, World};

use super::Physics;
#[cfg(feature = "protocol")]
use super::Written;
use crate::error::RemoteError;

/// The game's scripts.
pub(crate) struct Scripts {
    #[cfg(feature = "luau")]
    host: frost_script::ScriptHost,
    /// The scripts whose names end in `.cs`: .NET's, and those Fusion compiled, which an
    /// export wrote a description in place of. They step after the others, in the
    /// project's order whichever compiled them.
    #[cfg(feature = "csharp")]
    csharp: frost_script::CsharpHost,
    /// Whether a script or a library loaded names the checksum
    /// ([`frost_script::names_checksum`]): the game then works out its checksum at the end
    /// of every step for them to read. Never false again once true.
    pub(crate) reads_checksum: bool,
    /// What the scripts were last told the game asks of the display.
    shown: frost_core::Display,
    /// The switch the hosts share, for a snapshot to keep and put back.
    #[cfg(feature = "net")]
    haptics_off: std::rc::Rc<std::cell::Cell<bool>>,
    /// The screens run by the engine, with no script machine, from their form
    /// (`.frost/ui/screens.form`).
    #[cfg(feature = "screens")]
    pub(crate) engine: Option<frost_ui::screens::Screens>,
    /// The scene the screens asked for, and the frame's size.
    #[cfg(feature = "screens")]
    asked: Option<String>,
    #[cfg(feature = "screens")]
    size: (u32, u32),
    /// The keys bound to each action, and the tuning values, as the scripts are told them.
    #[cfg(feature = "screens")]
    keys: Vec<frost_core::InputKey>,
    #[cfg(feature = "screens")]
    tuned: Vec<(String, f64)>,
}

/// What the screens ask of the engine besides the world, for one call.
#[cfg(feature = "screens")]
struct Around<'a> {
    before: &'a InputFrame,
    input: &'a InputFrame,
    map: &'a InputMap,
    size: (u32, u32),
    asked: &'a mut Option<String>,
    keys: &'a [frost_core::InputKey],
    tuned: &'a [(String, f64)],
}

#[cfg(feature = "screens")]
impl frost_ui::screens::Host for Around<'_> {
    fn just_pressed(&self, action: &str) -> bool {
        let Some(id) = self.map.action(action) else { return false };
        let player = frost_core::PlayerId(0);
        self.input.held(player, id) && !self.before.held(player, id)
    }
    fn action(&self, action: &str) -> f64 {
        self.map.action(action).map_or(0.0, |id| f64::from(self.input.get(frost_core::PlayerId(0), id)))
    }
    fn keys(&self, action: &str) -> Vec<String> {
        frost_core::input_keys(self.keys, self.input, frost_core::PlayerId(0), action)
    }
    /// As `input_keys` lists them (each once, in the order bound), compared in place.
    fn keys_are(&self, action: &str, kept: &str) -> bool {
        let player = frost_core::PlayerId(0);
        let pad = self.input.uses_pad(player);
        let kept = || kept.split('\n').filter(|key| !key.is_empty());
        let mut n = 0;
        for binding in self.keys.iter().filter(|b| b.player == player && b.action == action && b.pad == pad) {
            if kept().take(n).any(|key| key == binding.key) {
                continue;
            }
            if kept().nth(n) != Some(binding.key.as_str()) {
                return false;
            }
            n += 1;
        }
        n == kept().count()
    }
    fn frame(&self) -> (f64, f64) {
        (f64::from(self.size.0), f64::from(self.size.1))
    }
    fn tuning(&self, name: &str) -> Option<f64> {
        self.tuned.iter().find(|(n, _)| n == name).map(|(_, v)| *v)
    }
    fn load(&mut self, scene: &str) {
        *self.asked = Some(scene.to_owned());
    }
    /// A `Tween` entity, as a script's `tween` makes one (`frost_script/src/tween.rs`).
    fn tween(&mut self, world: &mut World, tween: frost_ui::screens::Tween<'_>) -> Result<(), String> {
        let frost_ui::screens::Tween { entity, component, field, to: value, seconds, ease } = tween;
        use frost_core::Value;
        const TWEEN: [&str; 10] =
            ["slot", "generation", "component", "field", "from", "to", "seconds", "ease", "loop", "done"];
        let kind = world.component("Tween").ok_or("this game was built without animation")?;
        let held = world.component(component).ok_or_else(|| said(&["no component `", component, "`"]))?;
        let now = match world.field(held, field).and_then(|known| world.value(entity, known)) {
            Some(Value::F32(now)) => now,
            Some(Value::I32(now)) => now as f32,
            Some(Value::F64(now)) => now as f32,
            Some(Value::U32(now)) => now as f32,
            _ => return Err(said(&["`", component, ".", field, "` is not a number to tween"])),
        };
        let values = [
            Value::I32(entity.index() as i32),
            Value::I32(entity.generation() as i32),
            Value::Str(component.to_owned()),
            Value::Str(field.to_owned()),
            Value::F32(now),
            Value::F32(value as f32),
            Value::F32(seconds as f32),
            Value::Str(ease.to_owned()),
            Value::Str(String::new()),
            Value::Str(String::new()),
        ];
        let mut handles = [None; 10];
        for (at, name) in TWEEN.into_iter().enumerate() {
            handles[at] = Some(world.field(kind, name).ok_or("a Tween field")?);
        }
        let mut values = values.into_iter();
        let fields =
            handles.map(|handle| (handle.expect("found above"), values.next().unwrap_or(Value::Bool(false))));
        let made = world.spawn();
        let _ = world.insert_holding(made, kind, fields);
        Ok(())
    }
}

#[cfg(feature = "screens")]
impl Scripts {
    /// Runs the screens in the engine from the compiler's form, in place of their script.
    pub(crate) fn run_screens(&mut self, form: &str, world: &mut World) -> Result<(), RemoteError> {
        let map = InputMap::default();
        let input = InputFrame::new(1, &map);
        let mut around = Around {
            before: &input,
            input: &input,
            map: &map,
            size: self.size,
            asked: &mut self.asked,
            keys: &self.keys,
            tuned: &self.tuned,
        };
        let screens = frost_ui::screens::Screens::new(form, crate::screens::SCRIPT, world, &mut around)
            .map_err(Self::screens_failed)?;
        #[cfg_attr(not(feature = "tsx"), allow(unused_mut))]
        let mut screens = screens;
        // `FROST_SCREENS_ALL=1` runs every component every step, none replayed: for
        // measuring the evaluator, and for the test that replaying is the same as running.
        // The tools' alone: a shipped player always replays.
        #[cfg(feature = "tsx")]
        screens.set_skip(std::env::var_os("FROST_SCREENS_ALL").is_none());
        // `FROST_SCREENS_TRAIL=FILE` writes what the screens do, in order, step by step:
        // for the test that running in part is running whole (`frost_cli`'s
        // `tests/screens_engine.rs`). The tools' alone.
        #[cfg(feature = "tsx")]
        if std::env::var_os("FROST_SCREENS_TRAIL").is_some() {
            screens.trail();
        }
        self.engine = Some(screens);
        Ok(())
    }

    /// A screen that failed as it ran: said as a script's failure is, where the player has a
    /// script machine, else as the screen's own (a player whose screens are its only logic).
    fn screens_failed(said: String) -> RemoteError {
        #[cfg(feature = "script")]
        return RemoteError::Script(frost_script::ScriptError::Runtime {
            script: crate::screens::SCRIPT.to_owned(),
            message: said,
            line: None,
            entity: None,
            fault: None,
            library: None,
        });
        #[cfg(not(feature = "script"))]
        RemoteError::Screen { path: crate::screens::FORM.into(), line: 1, column: 1, code: "E0493", said }
    }
}

impl Scripts {
    /// Scripts that read `size` as the frame's, and hear a 3D game's sounds as far as
    /// `hearing` says (`[sound]`).
    pub(crate) fn new(size: (u32, u32), hearing: (f32, f32)) -> Self {
        let haptics_off = std::rc::Rc::<std::cell::Cell<bool>>::default();
        #[cfg(feature = "luau")]
        let host = {
            let mut host = frost_script::ScriptHost::new();
            host.set_haptics(haptics_off.clone());
            host.set_frame(size.0 as f32, size.1 as f32);
            host.set_hearing(hearing.0, hearing.1);
            host
        };
        #[cfg(not(feature = "script"))]
        let _ = (size, hearing, &haptics_off);
        Self {
            #[cfg(feature = "luau")]
            host,
            #[cfg(feature = "screens")]
            engine: None,
            #[cfg(feature = "screens")]
            asked: None,
            #[cfg(feature = "screens")]
            size,
            #[cfg(feature = "screens")]
            keys: Vec::new(),
            #[cfg(feature = "screens")]
            tuned: Vec::new(),
            #[cfg(feature = "csharp")]
            csharp: {
                // Beside a web player the scripts are in the page's .NET runtime.
                #[cfg(feature = "csweb")]
                frost_script::csharp_door(frost_platform::csharp_page);
                let mut csharp = frost_script::CsharpHost::new();
                csharp.set_haptics(haptics_off.clone());
                // What Fusion compiled runs in the page beside a web player, and from the
                // game's own library on a desktop or a phone.
                #[cfg(all(feature = "fusion", not(feature = "fusion-native")))]
                csharp.fuse(frost_script::FusionHost::new(frost_platform::fusion_page));
                #[cfg(feature = "fusion-native")]
                csharp.fuse(frost_script::FusionHost::native());
                csharp.optimised(true);
                csharp.set_frame(size.0 as f32, size.1 as f32);
                csharp.set_hearing(hearing.0, hearing.1);
                csharp
            },
            reads_checksum: false,
            shown: frost_core::Display::default(),
            #[cfg(feature = "net")]
            haptics_off,
        }
    }

    /// The one switch of the game's haptics, which `haptic.on` turns in either language:
    /// true while they are off.
    #[cfg(feature = "net")]
    pub(crate) fn haptics_off(&self) -> &std::cell::Cell<bool> {
        &self.haptics_off
    }

    /// Says the project's quality tiers: what `frame.tier` asks among.
    pub(crate) fn set_tiers(&mut self, tiers: Vec<(String, frost_core::Display)>) {
        #[cfg(feature = "luau")]
        self.host.set_tiers(tiers.clone());
        #[cfg(feature = "csharp")]
        self.csharp.set_tiers(tiers.clone());
        #[cfg(not(any(feature = "script", feature = "csharp")))]
        let _ = tiers;
    }

    /// Says what the game asks of the display: what `frame.fps()`, `frame.scale()` and
    /// `frame.tier()` answer until a script asks for another.
    pub(crate) fn set_display(&mut self, display: frost_core::Display) {
        self.shown = display;
        #[cfg(feature = "luau")]
        self.host.set_display(display);
        #[cfg(feature = "csharp")]
        self.csharp.set_display(display);
    }

    /// What the game asks of the display now: what the scripts were told, or what one of
    /// them asked since (the last to run, of a game in both languages).
    pub(crate) fn displayed(&self) -> frost_core::Display {
        #[allow(unused_mut)]
        let mut asked = self.shown;
        #[cfg(feature = "luau")]
        if self.host.displayed() != self.shown {
            asked = self.host.displayed();
        }
        #[cfg(feature = "csharp")]
        if self.csharp.displayed() != self.shown {
            asked = self.csharp.displayed();
        }
        asked
    }

    /// Says how far in from the frame's left, right, top and bottom its safe part begins,
    /// in its units: what `frame.safe()` answers.
    pub(crate) fn set_safe(&mut self, safe: [f32; 4]) {
        #[cfg(feature = "luau")]
        self.host.set_safe(safe);
        #[cfg(feature = "csharp")]
        self.csharp.set_safe(safe);
        #[cfg(not(any(feature = "script", feature = "csharp")))]
        let _ = safe;
    }

    /// Says which folder the scripts' names are relative to, for a C# script's symbols.
    pub(crate) fn at(&mut self, folder: &std::path::Path) {
        #[cfg(feature = "csharp")]
        self.csharp.at(folder);
        #[cfg(feature = "fusion-native")]
        self.csharp.fused_at(folder);
        #[cfg(not(feature = "csharp"))]
        let _ = folder;
    }

    /// What a value the script `name` keeps is, where it is more than a plain value: its
    /// path with its kind, `thing`: a C# script's `Thing` fields, a Luau script's paths of
    /// `keeps_things`.
    #[cfg(feature = "protocol")]
    pub(crate) fn kinds(&self, name: &str) -> Vec<(&str, &'static str)> {
        #[allow(unused_mut)]
        let mut kinds = Vec::new();
        #[cfg(feature = "luau")]
        kinds.extend(self.host.kinds(name));
        #[cfg(feature = "csharp")]
        kinds.extend(self.csharp.kinds(name));
        let _ = name;
        kinds
    }

    /// Where a script writer wrote from, then the functions that called it: for each
    /// the chunk, the line, and the line its function starts on.
    #[cfg(feature = "protocol")]
    pub(crate) fn written_by(&self, writer: frost_core::Writer) -> Vec<Written> {
        #[cfg(feature = "csharp")]
        if writer.a & frost_script::CSHARP != 0 {
            return self.csharp.written_by(writer);
        }
        #[cfg(feature = "luau")]
        return self.host.written_by(writer);
        #[cfg(not(feature = "luau"))]
        {
            let _ = writer;
            Vec::new()
        }
    }

    /// C# is optimised for play, and rebuilt with portable Debug symbols for a debugger.
    #[cfg(feature = "debug")]
    pub(crate) fn debug_csharp(&mut self) -> Result<(), RemoteError> {
        #[cfg(feature = "dotnet")]
        self.csharp.debug().map_err(RemoteError::Script)?;
        Ok(())
    }

    /// The script host, for the debugger and for a pilot beside it (`playtest/play.rs`).
    #[cfg(all(feature = "protocol", feature = "luau"))]
    pub(crate) fn host(&self) -> &frost_script::ScriptHost {
        &self.host
    }

    /// The script host, for the debugger to change.
    #[cfg(feature = "debug")]
    pub(crate) fn host_mut(&mut self) -> &mut frost_script::ScriptHost {
        &mut self.host
    }

    /// Holds the C# scripts as text: see [`frost_script::CsharpHost::defer`].
    #[cfg(feature = "dotnet")]
    pub(crate) fn defer_csharp(&mut self) {
        self.csharp.defer();
    }

    /// The C# scripts' host, for a kept load (`session/recall.rs`).
    #[cfg(feature = "dotnet")]
    pub(crate) fn csharp_host(&mut self) -> &mut frost_script::CsharpHost {
        &mut self.csharp
    }

    /// Compiles the C# scripts ahead of time: see [`crate::Session::ship_csharp`].
    #[cfg(feature = "dotnet")]
    pub(crate) fn ship(
        &self,
        into: &std::path::Path,
        fetch: bool,
        phone: Option<&frost_script::CsharpPhone>,
        fused: &[String],
    ) -> Result<frost_script::CsharpShipped, RemoteError> {
        self.csharp.ship(into, fetch, phone, fused).map_err(RemoteError::Script)
    }

    /// Whether each C# compile has a page's beside it: see [`crate::Session::csharp_for_pages`].
    #[cfg(feature = "dotnet")]
    pub(crate) fn compile_for_page(&mut self, on: bool) {
        self.csharp.compile_for_page(on);
    }

    /// A saved C# script compiled for a page's .NET: see [`crate::Session::csharp_for_page`].
    #[cfg(feature = "dotnet")]
    pub(crate) fn web_compiled(&self, name: &str, source: &str) -> Result<(String, Vec<u8>), RemoteError> {
        self.csharp.web_compiled(name, source).map_err(RemoteError::Script)
    }

    /// Publishes the C# scripts for a web player: see [`crate::Session::ship_csharp_web`].
    #[cfg(feature = "dotnet")]
    pub(crate) fn ship_web(
        &self,
        into: &std::path::Path,
        web: &frost_script::CsharpWeb,
        fused: &[String],
    ) -> Result<frost_script::CsharpShipped, RemoteError> {
        self.csharp.ship_web(into, web, fused).map_err(RemoteError::Script)
    }

    /// Whether the game's C# goes to the web with a .NET runtime beside the player.
    #[cfg(feature = "dotnet")]
    pub(crate) fn web_beside(&self, fusion: bool) -> bool {
        self.csharp.web_beside(fusion)
    }

    /// Whether Fusion compiles each C# script whole: `None`, or why not.
    #[cfg(feature = "dotnet")]
    pub(crate) fn fusion_verdicts(&self) -> Result<Vec<(String, Option<String>)>, RemoteError> {
        let verdicts = self.csharp.fusion_verdicts().map_err(RemoteError::Script)?;
        Ok(verdicts.into_iter().map(|(name, why)| (name.to_owned(), why)).collect())
    }

    /// The C# scripts marked for Fusion, in the project's order.
    #[cfg(feature = "dotnet")]
    pub(crate) fn fusion_marked(&self) -> Vec<&str> {
        self.csharp.fusion_marked()
    }

    /// Compiles the marked scripts alone with the Fusion emitter, for a mixed game.
    #[cfg(feature = "dotnet")]
    pub(crate) fn fusion_mixed(&self) -> Result<frost_script::fusion::Game, RemoteError> {
        self.csharp.fusion_mixed().map_err(RemoteError::Script)
    }

    /// Compiles all the scripts or the `marked` alone for machine code
    /// (`CsharpHost::fusion_for`), whose loops may run on threads.
    #[cfg(feature = "dotnet")]
    pub(crate) fn fusion_native(&self, marked: bool) -> Result<frost_script::fusion::Game, RemoteError> {
        self.csharp.fusion_for(marked, true).map_err(RemoteError::Script)
    }

    /// Compiles the loaded scripts with the Fusion emitter.
    #[cfg(feature = "dotnet")]
    pub(crate) fn fusion(&self) -> Result<frost_script::fusion::Game, RemoteError> {
        self.csharp.fusion().map_err(RemoteError::Script)
    }

    /// The C# scripts that run compiled ahead of time.
    pub(crate) fn ahead(&self) -> Vec<&str> {
        #[cfg(feature = "csharp")]
        return self.csharp.ahead();
        #[cfg(not(feature = "csharp"))]
        Vec::new()
    }

    /// The C# scripts that run as Fusion compiled them: a game exported with them.
    pub(crate) fn fused(&self) -> Vec<&str> {
        #[cfg(feature = "fusion")]
        return self.csharp.fused();
        #[cfg(not(feature = "fusion"))]
        Vec::new()
    }

    /// Lets the scripts ask the physics what a ray meets and what a box touches.
    pub(crate) fn ask(&mut self, physics: &Physics) {
        #[cfg(feature = "script")]
        if let Some(queries) = physics.queries() {
            #[cfg(feature = "csharp")]
            self.csharp.set_queries(queries.clone());
            #[cfg(feature = "luau")]
            self.host.set_queries(queries);
        }
        #[cfg(not(feature = "script"))]
        let _ = physics;
    }

    /// Supplies both script languages with the project's binding labels.
    pub(crate) fn bindings(&mut self, keys: &[crate::project::KeyBinding]) {
        let bindings: Vec<_> = keys
            .iter()
            .flat_map(|binding| {
                binding.negative.iter().chain(std::iter::once(&binding.positive)).map(|key| {
                    frost_core::InputKey {
                        player: frost_core::PlayerId(binding.player),
                        action: binding.action.clone(),
                        key: key.clone(),
                        pad: key.starts_with("Pad"),
                    }
                })
            })
            .collect();
        #[cfg(feature = "csharp")]
        self.csharp.set_bindings(bindings.clone());
        #[cfg(feature = "luau")]
        self.host.set_bindings(bindings.clone());
        #[cfg(feature = "screens")]
        {
            self.keys = bindings.clone();
        }
        let _ = bindings;
    }

    /// Shares the renderer's text metrics with both script languages.
    #[cfg(feature = "render")]
    pub(crate) fn measure(&mut self, measure: std::rc::Rc<dyn frost_core::TextMeasure>) {
        #[cfg(feature = "csharp")]
        self.csharp.set_measure(measure.clone());
        #[cfg(feature = "luau")]
        self.host.set_measure(measure.clone());
        let _ = measure;
    }

    /// Lets the scripts ask which node has the interface's focus (`ui.focused()`).
    #[cfg(feature = "ui")]
    pub(crate) fn focused(&mut self) {
        #[cfg(feature = "luau")]
        self.host.set_focused(std::rc::Rc::new(frost_ui::FocusRead));
    }

    /// Lets the scripts ask the grounds the painter keeps (`ground.at`).
    pub(crate) fn grounds(&mut self, grounds: &super::grounds::Kept) {
        // Every host of C#, a shipped game's among them: with `dotnet` alone here, a game
        // compiled ahead of time was answered no ground everywhere.
        #[cfg(feature = "csharp")]
        self.csharp.set_grounds(std::rc::Rc::new(grounds.clone()));
        #[cfg(feature = "luau")]
        self.host.set_grounds(std::rc::Rc::new(grounds.clone()));
        #[cfg(not(feature = "script"))]
        let _ = grounds;
    }

    /// Gives the scripts what keeps the game's saves.
    pub(crate) fn keep(&mut self, saves: std::rc::Rc<dyn frost_core::Saves>) {
        #[cfg(feature = "csharp")]
        self.csharp.set_saves(saves.clone());
        #[cfg(feature = "luau")]
        self.host.set_saves(saves);
        #[cfg(not(feature = "script"))]
        let _ = saves;
    }

    /// Gives the scripts a library they can take in by its name.
    pub(crate) fn add_library(&mut self, name: &str, source: &str) -> Result<(), RemoteError> {
        self.reads_checksum |= names_checksum(name, source);
        #[cfg(feature = "csharp")]
        if frost_script::CsharpHost::is_csharp(name) {
            self.csharp.add_library(name, source);
            return Ok(());
        }
        #[cfg(not(feature = "csharp"))]
        if name.ends_with(".cs") {
            return Err(RemoteError::NoCsharp { script: name.to_owned(), export: false });
        }
        #[cfg(feature = "luau")]
        return self.host.add_library(name, source).map_err(RemoteError::Script);
        #[cfg(not(feature = "luau"))]
        {
            let _ = source;
            Err(RemoteError::NoScripts { script: name.to_owned() })
        }
    }

    /// Gives the scripts a data file's values, which they read by its name. A game with
    /// no scripts has nothing to read them: they are kept by nobody.
    pub(crate) fn add_data(&mut self, name: &str, values: frost_core::Data) {
        #[cfg(feature = "csharp")]
        self.csharp.add_data(name, values.clone());
        #[cfg(feature = "luau")]
        self.host.add_data(name, values);
        #[cfg(not(feature = "script"))]
        let _ = (name, values);
    }

    /// Loads a script under its name.
    pub(crate) fn load(&mut self, name: &str, source: &str) -> Result<(), RemoteError> {
        self.reads_checksum |= names_checksum(name, source);
        #[cfg(feature = "csharp")]
        if frost_script::CsharpHost::is_csharp(name) {
            return self.csharp.load(name, source).map_err(RemoteError::Script);
        }
        // Not taken for Luau that does not parse: it is C#, and there is no C# here.
        #[cfg(not(feature = "csharp"))]
        if name.ends_with(".cs") {
            let _ = source;
            return Err(RemoteError::NoCsharp { script: name.to_owned(), export: false });
        }
        #[cfg(feature = "luau")]
        return self.host.load(name, source).map_err(RemoteError::Script);
        #[cfg(not(feature = "luau"))]
        {
            let _ = source;
            Err(RemoteError::NoScripts { script: name.to_owned() })
        }
    }

    /// The work the scripts did since they were loaded: loop turns and calls, the same
    /// on every machine. 0 without Luau.
    pub(crate) fn work(&self) -> u64 {
        #[cfg(feature = "luau")]
        return self.host.work();
        #[cfg(not(feature = "luau"))]
        0
    }

    /// Collects the scripts' garbage now and answers the bytes that let go
    /// (`frost_script::ScriptHost::collect`). A game in C# has .NET's own collector, which
    /// hears the system itself: nothing is counted for it.
    pub(crate) fn collect(&mut self) -> usize {
        #[cfg(feature = "luau")]
        return self.host.collect();
        #[cfg(not(feature = "luau"))]
        0
    }

    /// How many bytes the scripts' machine holds.
    pub(crate) fn memory(&self) -> usize {
        #[cfg(feature = "luau")]
        return self.host.memory();
        #[cfg(not(feature = "luau"))]
        0
    }

    /// Writes what the scripts set up while loading into the world, so the world is
    /// whole before the first step.
    pub(crate) fn settle(&mut self, world: &mut World) -> Result<(), RemoteError> {
        #[cfg(feature = "csharp")]
        self.csharp.settle(world).map_err(RemoteError::Script)?;
        #[cfg(feature = "luau")]
        return self.host.keep(world).map_err(RemoteError::Script);
        #[cfg(not(feature = "luau"))]
        {
            let _ = world;
            Ok(())
        }
    }

    /// Keeps what scripts print from now on, with where each line was printed.
    #[cfg(all(feature = "protocol", feature = "script"))]
    pub(crate) fn keep_prints(&mut self) {
        #[cfg(feature = "luau")]
        self.host.keep_prints();
        #[cfg(feature = "csharp")]
        self.csharp.keep_prints();
    }

    /// What scripts printed since the last call.
    #[cfg(all(feature = "protocol", feature = "script"))]
    pub(crate) fn take_prints(&mut self) -> Vec<frost_script::Printed> {
        // Luau's scripts step before C#'s: their lines come first.
        #[allow(unused_mut)]
        let mut printed = Vec::new();
        #[cfg(feature = "luau")]
        printed.extend(self.host.take_prints());
        #[cfg(feature = "csharp")]
        printed.extend(self.csharp.take_prints());
        printed
    }

    /// Of each C# script, whether it runs compiled ahead of time or by the runtime.
    #[cfg(feature = "protocol")]
    pub(crate) fn compiled_ahead(&self) -> Vec<(&str, bool)> {
        #[cfg(feature = "csharp")]
        return self.csharp.compiled_ahead();
        #[cfg(not(feature = "csharp"))]
        Vec::new()
    }

    /// What the scripts are probably wrong about though nothing failed: one line each,
    /// starting with a code.
    pub(crate) fn warnings(&self) -> Vec<String> {
        #[allow(unused_mut)]
        let mut warnings = Vec::new();
        #[cfg(feature = "luau")]
        warnings.extend(self.host.warnings());
        #[cfg(feature = "csharp")]
        warnings.extend(self.csharp.warnings().iter().cloned());
        #[cfg(feature = "dotnet")]
        warnings.extend(self.csharp.web_warnings());
        warnings
    }

    /// Swaps a loaded script's code, keeping its state. The old code stays on an error.
    pub(crate) fn reload(&mut self, name: &str, source: &str) -> Result<(), RemoteError> {
        #[cfg(feature = "csharp")]
        if frost_script::CsharpHost::is_csharp(name) {
            return self.csharp.reload(name, source).map_err(RemoteError::Script);
        }
        #[cfg(feature = "luau")]
        return self.host.reload(name, source).map_err(RemoteError::Script);
        #[cfg(not(feature = "luau"))]
        self.load(name, source)
    }

    /// How long the compiler took on the C# script last loaded or reloaded: none for Luau,
    /// whose compile is part of its swap, or for C# compiled ahead of time.
    pub(crate) fn compile_took(&self, name: &str) -> Option<std::time::Duration> {
        #[cfg(feature = "csharp")]
        if frost_script::CsharpHost::is_csharp(name) {
            return self.csharp.compile_took();
        }
        let _ = name;
        None
    }

    /// How the `[State]` struct of the C# script `name` changed at its last reload, a
    /// sentence a field (`CsharpHost::reshaped`); nothing for Luau, whose `state` is a table
    /// the new code finds as it was.
    pub(crate) fn reshaped(&self, name: &str) -> Vec<String> {
        #[cfg(feature = "csharp")]
        if frost_script::CsharpHost::is_csharp(name) {
            return self.csharp.reshaped().to_vec();
        }
        let _ = name;
        Vec::new()
    }

    /// Takes the scene a script asked for with `scene.load` since the last call.
    pub(crate) fn take_scene(&mut self) -> Option<String> {
        // The screens run after the game's Luau, so their ask is the later one.
        #[cfg(feature = "screens")]
        if let Some(scene) = self.asked.take() {
            #[cfg(feature = "csharp")]
            if let Some(scene) = self.csharp.take_scene() {
                #[cfg(feature = "luau")]
                let _ = self.host.take_scene();
                return Some(scene);
            }
            #[cfg(feature = "luau")]
            let _ = self.host.take_scene();
            return Some(scene);
        }
        #[cfg(feature = "csharp")]
        if let Some(scene) = self.csharp.take_scene() {
            #[cfg(feature = "luau")]
            let _ = self.host.take_scene();
            return Some(scene);
        }
        #[cfg(feature = "luau")]
        return self.host.take_scene();
        #[cfg(not(feature = "luau"))]
        None
    }

    /// The line that asked for the scene [`Scripts::take_scene`] took, when writers are
    /// kept.
    pub(crate) fn take_scene_writer(&mut self) -> Option<frost_core::Writer> {
        #[cfg(feature = "luau")]
        return self.host.take_scene_writer();
        #[cfg(not(feature = "luau"))]
        None
    }

    /// The scene a script asked for and the end of a step has not taken yet.
    pub(crate) fn scene_asked(&self) -> Option<String> {
        #[cfg(feature = "csharp")]
        if let Some(scene) = self.csharp.scene_asked() {
            return Some(scene);
        }
        #[cfg(feature = "luau")]
        return self.host.scene_asked();
        #[cfg(not(feature = "luau"))]
        None
    }

    /// Puts back the scene asked for and not taken yet.
    #[cfg(feature = "net")]
    pub(crate) fn ask_scene(&mut self, scene: Option<String>) {
        #[cfg(feature = "luau")]
        self.host.ask_scene(scene);
        #[cfg(not(feature = "luau"))]
        let _ = scene;
    }

    /// Tells the scripts a scene has just started, so they fill it before it is drawn.
    pub(crate) fn scene_started(
        &mut self,
        world: &mut World,
        input: &InputFrame,
        map: &InputMap,
        name: &str,
    ) -> Result<(), RemoteError> {
        #[cfg(feature = "luau")]
        self.host.scene_started(world, input, map, name).map_err(RemoteError::Script)?;
        // A host that holds its scripts as text runs none of them (`session/recall.rs`).
        #[cfg(feature = "dotnet")]
        let held = self.csharp.deferred();
        #[cfg(all(feature = "csharp", not(feature = "dotnet")))]
        let held = false;
        #[cfg(feature = "csharp")]
        if !held {
            self.csharp.scene_started(world, input, map, name).map_err(RemoteError::Script)?;
        }
        #[cfg(feature = "screens")]
        if let Some(screens) = self.engine.as_mut() {
            let mut around = Around {
                before: input,
                input,
                map,
                size: self.size,
                asked: &mut self.asked,
                keys: &self.keys,
                tuned: &self.tuned,
            };
            screens.on_scene(world, &mut around).map_err(Self::screens_failed)?;
            #[cfg(feature = "tsx")]
            trail(screens);
        }
        let _ = (world, input, map, name);
        Ok(())
    }

    /// Says what `tuning.NAME` answers in a script from now on.
    pub(crate) fn tune(&mut self, tuning: &crate::tuning::Tuning) {
        #[cfg(feature = "csharp")]
        self.csharp.tune(tuning.values().map(|(entry, value)| (entry.name.clone(), value)));
        #[cfg(feature = "luau")]
        self.host.tune(tuning.values().map(|(entry, value)| (entry.name.clone(), value)));
        #[cfg(feature = "screens")]
        {
            self.tuned = tuning.values().map(|(entry, value)| (entry.name.clone(), value)).collect();
        }
        #[cfg(not(feature = "script"))]
        let _ = tuning;
    }

    /// Tells the scripts the world was put back to another moment, in the scene `name`:
    /// nothing is called, and what `state` holds of entities is good again.
    #[cfg(feature = "net")]
    pub(crate) fn put_back(&mut self, world: &World, name: &str) {
        #[cfg(feature = "csharp")]
        self.csharp.put_back(name);
        #[cfg(feature = "luau")]
        self.host.put_back(world, name);
        let _ = (world, name);
    }

    /// Loop identity counters, kept outside the world.
    pub(crate) fn sound_cursors(&self) -> [u64; 2] {
        #[allow(unused_mut)]
        let mut ids = [0; 2];
        #[cfg(feature = "luau")]
        {
            ids[0] = self.host.sound_cursor();
        }
        #[cfg(feature = "csharp")]
        {
            ids[1] = self.csharp.sound_cursor();
        }
        ids
    }
    #[cfg(feature = "net")]
    pub(crate) fn put_sound_cursors(&mut self, ids: [u64; 2]) {
        #[cfg(feature = "luau")]
        self.host.put_sound_cursor(ids[0]);
        #[cfg(feature = "csharp")]
        self.csharp.put_sound_cursor(ids[1]);
        let _ = ids;
    }
    /// Takes what the scripts asked to be heard since the last call.
    pub(crate) fn take_sounds(&mut self) -> Vec<SoundRequest> {
        #[allow(unused_mut)]
        let mut asked = Vec::new();
        #[cfg(feature = "luau")]
        asked.extend(self.host.take_sounds());
        #[cfg(feature = "csharp")]
        asked.extend(self.csharp.take_sounds());
        asked
    }

    /// Tells the scripts where this machine stands with the network (`net.state`).
    pub(crate) fn set_net(&mut self, state: &frost_core::NetState) {
        #[cfg(feature = "dotnet")]
        self.csharp.set_net(state.clone());
        #[cfg(feature = "luau")]
        self.host.set_net(state.clone());
        let _ = state;
    }

    /// Takes what the scripts asked of the network since the last call, Luau's first.
    pub(crate) fn take_net(&mut self) -> Vec<frost_core::NetRequest> {
        #[allow(unused_mut)]
        let mut asked = Vec::new();
        #[cfg(feature = "luau")]
        asked.extend(self.host.take_net());
        #[cfg(feature = "dotnet")]
        asked.extend(self.csharp.take_net());
        asked
    }

    /// Whether `source`, the script `name`'s new code, is the first to name the checksum,
    /// which the game then works out at every step.
    pub(crate) fn first_to_read_checksum(&mut self, name: &str, source: &str) -> bool {
        let first = !self.reads_checksum && names_checksum(name, source);
        self.reads_checksum |= first;
        first
    }

    /// Gives both languages the same completed whole-step checksum, none when it was not
    /// worked out (no script names it).
    pub(crate) fn checksum(&mut self, checksum: Option<u64>) {
        #[cfg(feature = "luau")]
        self.host.set_checksum(checksum);
        #[cfg(feature = "csharp")]
        self.csharp.set_checksum(checksum);
        let _ = checksum;
    }

    /// Runs every script's step, in load order.
    /// `input` is the step before's input and this step's: what `input.just_pressed` holds.
    pub(crate) fn step(
        &mut self,
        world: &mut World,
        [before, input]: [&InputFrame; 2],
        map: &InputMap,
        seconds: f32,
    ) -> Result<(), RemoteError> {
        #[cfg(feature = "luau")]
        {
            self.host.input_before(before);
            self.host.step(world, input, map, seconds).map_err(RemoteError::Script)?;
        }
        #[cfg(feature = "csharp")]
        {
            self.csharp.input_before(before);
            self.csharp.play(world, input, map, seconds).map_err(RemoteError::Script)?;
        }
        #[cfg(feature = "screens")]
        if let Some(screens) = self.engine.as_mut() {
            let mut around = Around {
                before,
                input,
                map,
                size: self.size,
                asked: &mut self.asked,
                keys: &self.keys,
                tuned: &self.tuned,
            };
            screens.step(world, &mut around).map_err(Self::screens_failed)?;
            #[cfg(feature = "tsx")]
            trail(screens);
        }
        let _ = before;
        let _ = (world, input, map, seconds);
        Ok(())
    }
}

/// A screen's error in words, where the tools have them: a shipped player says which
/// screen stopped and leaves the why to `frost` (as `frost_ui::screens` does).
#[cfg(feature = "screens")]
fn said(parts: &[&str]) -> String {
    #[cfg(feature = "tsx")]
    return parts.concat();
    #[cfg(not(feature = "tsx"))]
    {
        let _ = parts;
        String::new()
    }
}

/// The screens' trail since the last time, added to the file `FROST_SCREENS_TRAIL` names.
#[cfg(feature = "tsx")]
fn trail(screens: &mut frost_ui::screens::Screens) {
    use std::io::Write as _;
    let lines = screens.take_trail();
    let Some(path) = std::env::var_os("FROST_SCREENS_TRAIL") else { return };
    if lines.is_empty() {
        return;
    }
    let file = std::fs::OpenOptions::new().create(true).append(true).open(path);
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{}", lines.join("\n"));
    }
}

/// Whether `source` names the checksum, as [`Scripts::reads_checksum`] keeps it.
fn names_checksum(name: &str, source: &str) -> bool {
    #[cfg(feature = "script")]
    return frost_script::names_checksum(name, source);
    #[cfg(not(feature = "script"))]
    {
        let _ = (name, source);
        false
    }
}
