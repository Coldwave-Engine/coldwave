//! The same loop requests as Luau, through the C# call buffer.
use super::*;
impl Calls {
    pub(super) fn loop_call(
        &mut self,
        world: &World,
        op: i32,
        n: &mut [f64],
        name: &str,
    ) -> Result<Answer, String> {
        if op == 79 {
            return self.hear(SoundRequest::StopLoop(n[0] as u64));
        }
        let setting = |at: usize, bit: u8, key: &str, range| {
            if n[7] as u8 & bit == 0 {
                Ok(None)
            } else {
                level("Sound.Loop", key, n[at], range).map(Some)
            }
        };
        let base = usize::from(op == 78);
        let mut volume = setting(base, 1, "volume", (0.0, 1.0))?;
        let pitch = setting(base + 1, 2, "pitch", (0.25, 4.0))?;
        let mut pan = setting(base + 2, 4, "pan", (-1.0, 1.0))?;
        let cutoff = setting(6, 16, "cutoff", crate::rules::CUTOFF)?;
        if n[base + 3] != 0.0 {
            if pan.is_some() {
                return Err("Sound.Loop needs either pan or at, not both".to_owned());
            }
            let at = real(world, &n[base + 3..base + 5], "Sound.Loop")?;
            let hearing = crate::rules::heard(self.hearing, (None, None))?;
            let (place, gain) =
                crate::rules::placed_in(world, self.ear, self.size.0, hearing, Some(at), None)?;
            pan = Some(place);
            if let Some(v) = &mut volume {
                *v *= gain;
            }
        }
        if op == 78 {
            return self.hear(SoundRequest::SetLoop { id: n[0] as u64, volume, pitch, pan, cutoff });
        }
        // Odd identities belong to C#, even ones to Luau, including mixed games.
        let next = self
            .sound_id
            .checked_add(2)
            .filter(|id| *id < (1 << 53) - 1)
            .ok_or("sound loop identities are exhausted; restart the game")?;
        let id = next + 1;
        // Left out, 0: a loop that goes on until it is stopped.
        let times = match n[7] as u8 & 8 {
            0 => 0,
            _ => crate::rules::times_of("Sound.Loop", Some(n[5]))?,
        };
        let player = self.hearer(n[8])?;
        self.hear(SoundRequest::Loop {
            id,
            name: name.to_owned(),
            state: frost_core::LoopState {
                times,
                cutoff: cutoff.unwrap_or(0.0),
                player,
                ..frost_core::LoopState::new(volume.unwrap_or(1.0), pitch.unwrap_or(1.0), pan.unwrap_or(0.0))
            },
        })?;
        self.sound_id = next;
        n[0] = id as f64;
        Ok(Answer::Numbers)
    }
}
