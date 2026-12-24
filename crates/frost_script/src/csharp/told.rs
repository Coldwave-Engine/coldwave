//! What a session tells the C# host and takes from it between steps: the input, the frame,
//! what answers the scripts' questions (saves, data, physics, text metrics, grounds,
//! tuning, the network), and what they asked for since (prints, sounds, a scene).

use frost_core::{InputFrame, InputMap, SoundRequest};

use super::CsharpHost;

impl CsharpHost {
    /// Hands the scripts the step before's input, which `Input.JustPressed` and
    /// `Input.JustReleased` hold this step's against, as [`crate::ScriptHost::input_before`].
    pub fn input_before(&mut self, before: &InputFrame) {
        match &mut self.calls.before {
            Some(frame) => frame.clone_from(before),
            none => *none = Some(before.clone()),
        }
    }

    pub(super) fn given(&mut self, input: &InputFrame, map: &InputMap) {
        match &mut self.calls.frame {
            Some(frame) => frame.clone_from(input),
            none => *none = Some(input.clone()),
        }
        if self.calls.map != *map {
            self.calls.map.clone_from(map);
        }
    }

    /// Supplies the last completed whole step, as [`crate::ScriptHost::set_checksum`].
    pub fn set_checksum(&mut self, checksum: Option<u64>) {
        self.calls.checksum = checksum;
    }

    /// Says how big the frame is, in frame units: what `Frame.Size()` answers, and how
    /// wide a sound's left and right are.
    pub fn set_frame(&mut self, width: f32, height: f32) {
        self.calls.size = (width, height);
    }

    /// Says how far in from the frame's left, right, top and bottom its safe part begins,
    /// in its units: what `Frame.Safe()` answers.
    pub fn set_safe(&mut self, safe: [f32; 4]) {
        self.calls.safe = safe;
    }

    /// Says what the game asks of the display now, as [`crate::ScriptHost::set_display`].
    pub fn set_display(&mut self, display: frost_core::Display) {
        self.calls.display = display;
    }

    /// Tells the scripts the project's quality tiers, as [`crate::ScriptHost::set_tiers`].
    pub fn set_tiers(&mut self, tiers: Vec<(String, frost_core::Display)>) {
        self.calls.tiers = tiers;
    }

    /// What the game asks of the display: what the host was told, or a script asked since.
    pub fn displayed(&self) -> frost_core::Display {
        self.calls.display
    }

    /// Keeps what scripts print from now on, with the file and line of each `World.Print`.
    pub fn keep_prints(&mut self) {
        self.calls.printed.get_or_insert_with(Vec::new);
    }

    /// What scripts printed since the last call, while that is kept.
    pub fn take_prints(&mut self) -> Vec<crate::Printed> {
        self.calls.printed.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// Of each C# script, whether it runs compiled ahead of time (true) or by the .NET
    /// runtime, compiled as the game loaded.
    pub fn compiled_ahead(&self) -> Vec<(&str, bool)> {
        self.scripts.iter().map(|script| (script.name.as_str(), script.ahead)).collect()
    }

    /// Says how far a sound played at a thing in a 3D game is heard, as Luau's host is told.
    pub fn set_hearing(&mut self, near: f32, far: f32) {
        self.calls.hearing = Some((near, far));
    }

    /// Says whose camera those sounds are heard from, as Luau's host is told.
    pub fn set_ear(&mut self, player: frost_core::PlayerId) {
        self.calls.ear = player;
    }

    /// Gives the scripts a C# library of the project's (a name in its `libraries` that ends
    /// in `.cs`): compiled into every C# script loaded after this, beside it, so its classes
    /// are the script's to use, as a Luau script's `library` gives it a library's functions.
    pub fn add_library(&mut self, name: &str, source: &str) {
        self.libraries.retain(|(known, _)| known != name);
        self.libraries.push((name.to_owned(), source.to_owned()));
    }

    /// Tells the scripts the world was put back to another moment, in the scene `name`:
    /// each script's `OnRestore()` is called before it next steps, as Luau's `on_restore`.
    pub fn put_back(&mut self, name: &str) {
        name.clone_into(&mut self.calls.current);
        self.restored = true;
    }

    /// Gives the scripts what keeps the game's saves: what `Save` reads and writes.
    pub fn set_saves(&mut self, saves: std::rc::Rc<dyn frost_core::Saves>) {
        self.calls.saves = Some(saves);
    }

    /// Gives the scripts a data file's values, which `Data.Get` reads by its name.
    pub fn add_data(&mut self, name: &str, values: frost_core::Data) {
        self.calls.data.retain(|(known, _)| known != name);
        self.calls.data.push((name.to_owned(), values));
    }

    /// Lets the scripts ask the physics what a ray meets and what a box touches.
    pub fn set_queries(&mut self, queries: std::rc::Rc<dyn frost_core::Queries>) {
        self.calls.queries = Some(queries);
    }

    /// Supplies the project's key labels for input hints.
    pub fn set_bindings(&mut self, bindings: Vec<frost_core::InputKey>) {
        self.calls.bindings = bindings;
    }

    /// Supplies the renderer's text metrics for interface queries.
    pub fn set_measure(&mut self, measure: std::rc::Rc<dyn frost_core::TextMeasure>) {
        self.calls.measure = Some(measure);
    }

    /// Lets the scripts ask the world's grounds with `Ground.At`: with none given, it
    /// answers no ground everywhere.
    pub fn set_grounds(&mut self, grounds: std::rc::Rc<dyn frost_core::Grounds>) {
        self.calls.grounds = Some(grounds);
    }

    /// Says what `Tuning.Get` answers from now on.
    pub fn tune(&mut self, values: impl IntoIterator<Item = (String, f64)>) {
        self.calls.tuning = values.into_iter().collect();
    }

    /// Next loop identity counter, kept with an output snapshot, never the world.
    pub fn sound_cursor(&self) -> u64 {
        self.calls.sound_id
    }
    /// Restores the loop identity counter alongside the game.
    pub fn put_sound_cursor(&mut self, id: u64) {
        self.calls.sound_id = id;
    }

    /// Gives the scripts the switch `Haptic.On` turns, as [`crate::ScriptHost::set_haptics`].
    pub fn set_haptics(&mut self, off: std::rc::Rc<std::cell::Cell<bool>>) {
        self.calls.haptics_off = off;
    }

    /// Takes what the scripts asked to be heard since the last call.
    pub fn take_sounds(&mut self) -> Vec<SoundRequest> {
        std::mem::take(&mut self.calls.sounds)
    }

    /// Tells the scripts where this machine stands with the network: what `Net.State` and
    /// `Net.Player` answer.
    pub fn set_net(&mut self, state: frost_core::NetState) {
        self.calls.net = state;
    }

    /// Takes what the scripts asked of the network since the last call.
    pub fn take_net(&mut self) -> Vec<frost_core::NetRequest> {
        std::mem::take(&mut self.calls.net_asked)
    }

    /// Takes the scene a script asked for with `Scene.Load` since the last call.
    pub fn take_scene(&mut self) -> Option<String> {
        self.calls.scene.take().map(|(name, _)| name)
    }

    /// The scene a script asked for and has not been taken.
    pub fn scene_asked(&self) -> Option<String> {
        self.calls.scene.as_ref().map(|(name, _)| name.clone())
    }
}
