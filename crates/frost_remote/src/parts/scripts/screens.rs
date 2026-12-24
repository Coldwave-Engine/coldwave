//! The screens the engine runs itself, from the compiler's form: what they ask of it, how they
//! begin and what is said of one that fails.

use frost_core::{InputFrame, InputMap, World};

use super::Scripts;
use crate::error::RemoteError;

/// What the screens ask of the engine besides the world, for one call.
pub(super) struct Around<'a> {
    pub(super) before: &'a InputFrame,
    pub(super) input: &'a InputFrame,
    pub(super) map: &'a InputMap,
    pub(super) size: (u32, u32),
    pub(super) asked: &'a mut Option<String>,
    pub(super) keys: &'a [frost_core::InputKey],
    pub(super) tuned: &'a [(String, f64)],
}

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
    pub(super) fn screens_failed(said: String) -> RemoteError {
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

/// A screen's error in words, where the tools have them: a shipped player says which
/// screen stopped and leaves the why to `frost` (as `frost_ui::screens` does).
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
pub(super) fn trail(screens: &mut frost_ui::screens::Screens) {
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
