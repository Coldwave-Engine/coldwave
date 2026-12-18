//! How a game is shown: how often a picture is drawn, how large its 3D scene is drawn, and
//! which of its quality tiers it is drawn in.
//!
//! None is the world's. A step is a sixtieth of a second whatever the cap, and the
//! same steps run whatever the scale; no checksum and no snapshot of the world holds
//! them. What a script reads back ([`Display`]) is what the game asked for, by its
//! project file or by a script's own call: never what a screen made of it. So it is a
//! function of the game's files and the calls its recorded run makes, and a script may
//! read it in a step.

/// The most pictures a second a cap can ask for.
pub const FPS_MOST: u16 = 240;
/// The smallest scale a 3D scene is drawn at: half the frame each way.
pub const SCALE_LEAST: f32 = 0.5;

/// What a game asks of the display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    /// The most pictures drawn a second, 1 to [`FPS_MOST`]; 0: as many as the display
    /// shows.
    pub fps: u16,
    /// How large a 3D game's scene is drawn, [`SCALE_LEAST`] to 1 of the frame each way.
    pub scale: f32,
    /// Which of the project's quality tiers the game is drawn in: 0 for none (the project
    /// file as written), else the place of one among them in the order of their names, from 1.
    pub tier: u8,
}

/// The most quality tiers a project names.
pub const TIERS_MOST: usize = 16;

/// A project's quality tiers in the order of their names: each one's name and what
/// the game asks of the display once a script asks for it.
pub type Tiers = [(String, Display)];

impl Default for Display {
    fn default() -> Self {
        Self { fps: 0, scale: 1.0, tier: 0 }
    }
}

impl Display {
    /// `fps` as a cap, or a sentence for whoever wrote it as `what` (`` `frame.fps` ``).
    pub fn fps_of(what: &str, fps: f64) -> Result<u16, String> {
        match fps.fract() == 0.0 && (0.0..=f64::from(FPS_MOST)).contains(&fps) {
            true => Ok(fps as u16),
            false => Err(format!(
                "{what} needs a whole number of pictures a second from 1 to {FPS_MOST}, or 0 for as many as the display shows, like 30; this is {fps}."
            )),
        }
    }

    /// `scale` as a render scale, or a sentence for whoever wrote it as `what`.
    pub fn scale_of(what: &str, scale: f64) -> Result<f32, String> {
        match (f64::from(SCALE_LEAST)..=1.0).contains(&scale) {
            true => Ok(scale as f32),
            false => Err(format!(
                "{what} needs a scale from {SCALE_LEAST} (half the frame each way) to 1 (the frame's own pixels), like 0.75; this is {scale}."
            )),
        }
    }

    /// What the tier `name` of `tiers` asks, or a sentence for whoever wrote it as `what`.
    pub fn tier_of(what: &str, tiers: &Tiers, name: &str) -> Result<Display, String> {
        let found = tiers.iter().find(|(tier, _)| tier == name);
        found.map(|(_, display)| *display).ok_or_else(|| {
            let names: Vec<&str> = tiers.iter().map(|(tier, _)| tier.as_str()).collect();
            format!(
                "{what} needs a tier of the project file's `[tiers]` ({}); this is \"{name}\".",
                names.join(", ")
            )
        })
    }

    /// The name of the tier the game is drawn in, of `tiers`; none while it is drawn as
    /// its project file is written.
    pub fn tier_in(self, tiers: &Tiers) -> Option<&str> {
        let at = usize::from(self.tier).checked_sub(1)?;
        tiers.get(at).map(|(name, _)| name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cap_is_a_whole_number_to_240_and_a_scale_is_half_to_one() {
        assert_eq!(Display::default(), Display { fps: 0, scale: 1.0, tier: 0 });
        for (fps, cap) in [(0.0, 0), (1.0, 1), (30.0, 30), (240.0, 240)] {
            assert_eq!(Display::fps_of("`frame.fps`", fps), Ok(cap));
        }
        for wrong in [-1.0, 30.5, 241.0, f64::NAN, f64::INFINITY] {
            let said = Display::fps_of("`frame.fps`", wrong).unwrap_err();
            assert!(said.starts_with("`frame.fps` needs") && said.contains("240"), "{said}");
        }
        for scale in [0.5, 0.75, 1.0] {
            assert_eq!(Display::scale_of("`frame.scale`", scale), Ok(scale as f32));
        }
        for wrong in [0.49, 1.01, 0.0, -1.0, f64::NAN, f64::INFINITY] {
            let said = Display::scale_of("`frame.scale`", wrong).unwrap_err();
            assert!(said.contains("from 0.5") && said.contains("to 1"), "{said}");
        }
    }

    #[test]
    fn a_tier_is_found_by_its_name_and_named_by_its_place() {
        let low = Display { fps: 30, scale: 0.5, tier: 1 };
        let tiers = [("low".to_owned(), low), ("high".to_owned(), Display { tier: 2, ..Display::default() })];
        assert_eq!(Display::tier_of("`frame.tier`", &tiers, "low"), Ok(low));
        assert_eq!(low.tier_in(&tiers), Some("low"));
        assert_eq!(Display::default().tier_in(&tiers), None);
        let said = Display::tier_of("`frame.tier`", &tiers, "mid").unwrap_err();
        assert_eq!(
            said,
            "`frame.tier` needs a tier of the project file's `[tiers]` (low, high); this is \"mid\"."
        );
    }
}
