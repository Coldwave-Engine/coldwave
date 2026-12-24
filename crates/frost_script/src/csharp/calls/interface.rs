//! Text measurement, binding labels, the pointer's capture and the frame's insets and
//! background through the same services as Luau.
use super::{Answer, Asked, Calls, Change};

impl Calls {
    pub(super) fn interface(&mut self, op: i32, numbers: &mut [f64], texts: &[String], line: u32) -> Asked {
        let text = |at| texts.get(at).map_or("", String::as_str);
        // Frame.Safe: the insets the host was given. Frame.Background: a change.
        if op == 73 {
            for (at, inset) in self.safe.iter().enumerate() {
                numbers[at] = f64::from(*inset);
            }
            return Ok(Answer::Numbers);
        }
        if op == 74 {
            let colour = numbers[0];
            if colour.fract() != 0.0 || !(0.0..=f64::from(0xff_ffff)).contains(&colour) {
                return Err(
                    "Frame.Background needs a colour as a whole number 0xRRGGBB, like 0x101820.".into()
                );
            }
            self.change(Change::Background(colour), line);
            return Ok(Answer::Numbers);
        }
        // Frame.Fps and Frame.Scale: what the game asks of the display, asked anew when the
        // second number says so. Not the world's: it is so at once, as a sound's volume is.
        if op == 86 || op == 87 {
            let asks = numbers[1] != 0.0;
            if op == 86 {
                if asks {
                    self.display.fps = frost_core::Display::fps_of("Frame.Fps", numbers[0])?;
                }
                numbers[0] = f64::from(self.display.fps);
            } else {
                if asks {
                    self.display.scale = frost_core::Display::scale_of("Frame.Scale", numbers[0])?;
                }
                numbers[0] = f64::from(self.display.scale);
            }
            return Ok(Answer::Numbers);
        }
        // Frame.Tier: the tier named asked first, when a name is given; answers the tier's
        // name, empty for none.
        if op == 90 {
            if numbers[0] != 0.0 {
                self.display = frost_core::Display::tier_of("Frame.Tier", &self.tiers, text(0))?;
            }
            return Ok(Answer::Text(self.display.tier_in(&self.tiers).unwrap_or("").to_owned()));
        }
        // Input.Capture asks, a change to the world when the step returns; Input.Captured
        // reads what the device held, recorded input, and Input.Person whether one plays.
        if op == 65 || op == 66 || op == 95 {
            let player = self.player(numbers[0])?;
            match op {
                65 => self.change(Change::Capture(player, numbers[1] != 0.0), line),
                _ => {
                    let frame = self.frame.as_ref().ok_or("this call needs a running step")?;
                    let said = if op == 66 { frame.captured(player) } else { frame.person(player) };
                    numbers[0] = f64::from(u8::from(said));
                }
            }
            return Ok(Answer::Numbers);
        }
        if op == 63 {
            let style = text(1);
            let (w, h) = self.measure.as_ref().and_then(|metrics| metrics.measure(text(0), style))
                .ok_or_else(|| format!("Ui.Measure cannot measure style `{style}`. Declare it under [fonts], or use an empty style for the built-in font."))?;
            numbers[0] = f64::from(w);
            numbers[1] = f64::from(h);
            return Ok(Answer::Numbers);
        }
        let (player, action) = self.action(numbers[0], text(0))?;
        let frame = self.frame.as_ref().ok_or("Input.Keys needs a running step")?;
        let keys = frost_core::input_keys(&self.bindings, frame, player, self.map.name(action));
        Ok(Answer::Text(keys.join("\n")))
    }
}
