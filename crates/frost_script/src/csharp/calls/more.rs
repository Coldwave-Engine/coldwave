//! The calls named as a person guesses them first: an action's press and let-go
//! (`Input.JustPressed`, `Input.JustReleased`), a timer (`World.Timer`), a clip played
//! (`World.Play`) and the things of a tag (`World.Tagged`), as Luau's `helpers.rs` has them;
//! and a buzz in the player's hand (`Haptic`), as its `haptic.rs`.
use super::{numbers_of, real, writable, Answer, Asked, Calls, Change, Target};
use frost_core::{Entity, Haptic, SoundRequest, Value, World};

impl Calls {
    pub(super) fn more(
        &mut self,
        world: &World,
        op: i32,
        numbers: &mut [f64],
        texts: &[String],
        line: u32,
    ) -> Asked {
        let text = |at: usize| texts.get(at).map_or("", String::as_str);
        match op {
            67 | 68 => {
                let (player, action) = self.action(numbers[0], text(0))?;
                let frame = self.frame.as_ref().ok_or("input is read inside a step")?;
                let now = frame.held(player, action);
                let before = self.before.as_ref().is_some_and(|before| before.held(player, action));
                let down = op == 67;
                numbers[0] = f64::from(u8::from(now == down && before != down));
                Ok(Answer::Numbers)
            }
            69 => {
                if world.component("Tween").is_none() {
                    return Err("this game was built without animation, which counts timers down. Build the player with its `anim` feature".to_owned());
                }
                let seconds = numbers[2];
                if !(seconds.is_finite() && seconds > 0.0) {
                    return Err(format!("`World.Timer` was given {seconds} seconds: a timer waits a number of seconds above 0"));
                }
                if text(0).is_empty() {
                    return Err(
                        "`World.Timer` sends an event when it rings: name it, `World.Timer(2, \"spawn\")`"
                            .to_owned(),
                    );
                }
                let about = match numbers[0] == 0.0 && numbers[1] == 0.0 {
                    true => None,
                    false => Some(writable(world, numbers, "World.Timer")?),
                };
                let looped = if numbers[3] != 0.0 { "restart" } else { "" };
                let values = crate::rules::timer_values(None, seconds as f32, looped, text(0));
                self.change(Change::Timer { values: Box::new(values), about }, line);
                self.coming += 1;
                numbers[..2].copy_from_slice(&numbers_of(Some(Target::Coming(self.coming - 1))));
                Ok(Answer::Numbers)
            }
            70 => {
                let thing = real(world, numbers, "World.Play")?;
                let fade = (numbers[2] != 0.0).then_some(numbers[3] as f32);
                for (part, field, value) in crate::rules::play_writes(world, thing, text(0), fade)? {
                    let component = world.component(part).expect("found as the writes were made");
                    self.change(
                        Change::Set { thing: Target::Real(thing), component, field: field.to_owned(), value },
                        line,
                    );
                }
                Ok(Answer::Numbers)
            }
            71 => {
                self.listed = crate::rules::tagged_things(world, text(0));
                numbers[0] = self.listed.len() as f64;
                Ok(Answer::Numbers)
            }
            75 => match self.checksum {
                Some(sum) => Ok(Answer::Text(format!("{sum:016x}"))),
                None => Err(crate::checksum::UNKEPT.to_owned()),
            },
            72 => {
                self.said(text(0), text(1), line);
                Ok(Answer::Numbers)
            }
            93 => {
                let kind = Haptic::named("Haptic.Play", text(0))?;
                let player = self.hearer(numbers[0])?;
                match self.haptics_off.get() {
                    true => Ok(Answer::Numbers),
                    false => self.hear(SoundRequest::Haptic(kind, player)),
                }
            }
            // Haptic.On: turned first when the second number says so.
            94 => {
                if numbers[1] != 0.0 {
                    self.haptics_off.set(numbers[0] == 0.0);
                }
                numbers[0] = f64::from(u8::from(!self.haptics_off.get()));
                Ok(Answer::Numbers)
            }
            _ => {
                Err(format!("the engine has no call number {op}: the script was compiled for another engine"))
            }
        }
    }
}

/// Makes a timer when the step returns: a `Tween` of no field, about `about` or nothing.
pub(super) fn timer(
    world: &mut World,
    mut values: [Value; 10],
    about: Option<Entity>,
) -> Result<Entity, String> {
    if let Some(thing) = about {
        (values[0], values[1]) = (Value::I32(thing.index() as i32), Value::I32(thing.generation() as i32));
    }
    let kind = world.component("Tween").ok_or("this game has no animation")?;
    let made = world.spawn();
    let _ = world.insert(made, kind);
    for (field, value) in crate::rules::TWEEN.iter().zip(values) {
        let _ = world.set(made, kind, field, value);
    }
    Ok(made)
}

impl Calls {
    /// The event a name read stands for now: an old name (`contact`) is read as its new
    /// one (`contact_enter`), and said once as `W0314`.
    pub(super) fn event_named<'a>(&mut self, name: &'a str, line: u32) -> &'a str {
        match crate::rules::event(name) {
            Some(new) if line > 0 => {
                self.said(&format!("Events.Read(\"{name}\")"), &format!("Events.Read(\"{new}\")"), line);
                new
            }
            Some(new) => new,
            None => name,
        }
    }

    /// Says once, for the line that called, that `old` is now `new`.
    pub(super) fn said(&mut self, old: &str, new: &str, line: u32) {
        let place = if line > 0 { format!("line {line}") } else { "a line".to_owned() };
        let body = format!(
            "{place}: `{old}` is now `{new}`. The old name works for one more release; write `{new}`. See `frost reference csharp`."
        );
        // Stored as `W0314 SCRIPT: line N: ...` once the host names the script.
        if !self.renamed.iter().any(|said| said.ends_with(&body)) {
            self.renamed.push(format!("W0314 {body}"));
        }
    }
}
