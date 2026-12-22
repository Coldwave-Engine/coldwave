//! Horizon: a hairline of light opens across the dark from the middle out, the mark's own
//! blade swells on it, the ring is drawn round it as one stroke from both ends of the cut,
//! above and below, closing at the crest and the foot in the same moment, and the name
//! comes in, light and spaced wide. Then, still, the line catches a cold light rising
//! behind it, as at dawn; then it gives way to the game.
//!
//! Few elements: the ground (a cold gradient and a vignette, one band and one soft spot of
//! added light, with a faint grain over all that keeps the gradient from banding), the line
//! (a sharp core, sub-pixel, and its light), the light behind it, the mark, the words.
//! Every move is one ease in and out.

use std::f32::consts::FRAC_PI_2;

use super::{along, Ink, Part, Pen, Pose, ICE, MIST};

/// Seconds it holds, and seconds it gives way in: `frost_remote`'s `HOLD` and `FADE`.
pub(super) const LENGTH: (f32, f32) = (1.85, 0.35);

/// The seconds by which the mark and the words are in.
pub(super) const IN: f32 = WORDS.1;

/// The ground at the screen's edges, a little under the brand's Ink; the light added to it
/// makes the middle the brand's own.
const DARK: u32 = 0x07090d;
/// The cold of the light on the ground.
const COLD: u32 = 0x15212e;
/// The line's core.
const LINE: u32 = 0xeef7fc;
/// The light that rises behind it.
const DAWN: u32 = 0xa9c8e6;

/// When the line opens, the blade swells, each ring is drawn (both closing at `CLOSED`)
/// and the words come in: from, to, in seconds.
const OPENS: (f32, f32) = (0.05, 0.75);
const SWELLS: (f32, f32) = (0.20, 0.70);
const CLOSED: f32 = 1.00;
const DRAWN: [(f32, f32); 2] = [(0.35, CLOSED), (0.42, CLOSED)];
const WORDS: (f32, f32) = (0.85, 1.45);

/// Slow at both ends, with no jolt at either: the quintic smoother step.
fn ease(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * p * (p * (p * 6.0 - 15.0) + 10.0)
}

pub(super) fn draw(pen: &mut Pen<'_>, t: f32, shown: f32) {
    let (ring, (mx, my)) = pen.ring();
    let (width, height) = pen.size;
    let still = Pose { scale: (1.0, 1.0), lift: (0.0, 0.0) };
    pen.ground(Ink::over(DARK, shown));

    // The light that rises behind the line: its upper half stands on the line, a faint
    // half of it lies under the line as on ice.
    let rise = ease(along(t, CLOSED + 0.05, LENGTH.0 + 0.2));
    let (wide, tall) = (ring * 2.8, ring * (0.4 + 0.5 * rise));
    let light = Ink::light(DAWN, 0.38 * rise * shown);
    pen.soft(Part::Dot, (0.0, 0.5), (mx, my + tall / 4.0), (wide, tall / 2.0), 0.0, light);
    let under = Ink { alpha: light.alpha * 0.3, ..light };
    pen.soft(Part::Dot, (0.5, 1.0), (mx, my - tall / 8.0), (wide, tall / 4.0), 0.0, under);

    // The line: opening from the middle to past both edges, brightest in the middle; a
    // little quieter once the mark has come, so the mark leads.
    let open = ease(along(t, OPENS.0, OPENS.1));
    let reach = 2.0 * mx.max(width - mx) * (0.04 + 0.96 * open) * 1.04;
    let calm = 1.0 - 0.25 * ease(along(t, 0.8, 1.5));
    let caught = 0.25 * ease(along(t, CLOSED + 0.05, LENGTH.0));
    let on = along(t, OPENS.0, OPENS.0 + 0.2) * shown;
    let core = (ring / 125.0).max(2.4);
    pen.soft(Part::Beam, (0.0, 1.0), (mx, my), (reach, core), 0.0, Ink::over(LINE, 0.95 * on));
    // Its light: close about it, and wide and faint where it is brightest.
    let glow = (calm + caught) * on;
    pen.soft(Part::Beam, (0.0, 1.0), (mx, my), (reach, ring * 0.035), 0.0, Ink::light(ICE, 0.16 * glow));
    pen.soft(Part::Beam, (0.0, 1.0), (mx, my), (reach * 0.7, ring * 0.16), 0.0, Ink::light(ICE, 0.05 * glow));

    // The ring, whole, then the ground over what of it is not drawn yet.
    pen.part(Part::Arc, still, Ink::over(ICE, shown));
    pen.part(Part::Echo, still, Ink::over(ICE, shown));
    let unit = ring / 380.0;
    for ((up, inner), (from, to)) in [(1.0, 128.0), (-1.0, 168.0)].into_iter().zip(DRAWN) {
        // From where the cut meets the ring's outer edge round to the crest or the foot.
        let start = (22.0f32 / 190.0).asin();
        let round = start + (FRAC_PI_2 - start) * ease(along(t, from, to));
        undrawn(pen, (mx, my), unit, up, inner, round);
    }

    // The blade swells out along the line from the middle.
    let swell = ease(along(t, SWELLS.0, SWELLS.1));
    let blade = Pose { scale: (swell, 1.0), ..still };
    pen.part(Part::Blade, blade, Ink::over(ICE, (swell * 4.0).min(1.0) * shown));

    // The words: in together, their spacing closing a little as they come.
    let words = ease(along(t, WORDS.0, WORDS.1));
    if words > 0.0 {
        for (part, colour, track, alpha) in [(Part::Made, MIST, 0.55, 0.85), (Part::Word, ICE, 0.42, 0.92)] {
            let lifted = Pose { lift: (0.0, -(1.0 - words) * ring * 0.012), ..still };
            pen.letters(part, track + 0.06 * (1.0 - words), lifted, |_, _| {
                Some((Ink::over(colour, alpha * words * shown), (0.0, 0.0)))
            });
        }
    }

    // The cold in the dark: a band of it along the horizon and a spot of it about the mark,
    // which leaves the edges darker.
    let cold = shown * (0.6 + 0.4 * ease(along(t, 0.0, 0.9)));
    let deep = width.max(height);
    let band = Ink::light(COLD, 0.30 * cold);
    pen.soft(Part::Glow, (0.0, 1.0), (width / 2.0, my), (width * 1.2, height * 0.9), 0.0, band);
    pen.soft(Part::Dot, (0.0, 1.0), (mx, my), (deep * 1.9, deep * 1.9), 0.0, Ink::light(COLD, 0.40 * cold));
    pen.grain(0.012 * shown);
}

/// Covers with the ground what of one ring is not drawn yet: on each side, its band from
/// `round` radians off level to the crest (`up` 1) or the foot (`up` -1), the drawn end
/// soft and square to the band. In the mark's units, `unit` pixels each, about `middle`;
/// `inner` is the band's inner radius (its outer is 190).
fn undrawn(pen: &mut Pen<'_>, (mx, my): (f32, f32), unit: f32, up: f32, inner: f32, round: f32) {
    if round >= FRAC_PI_2 - 0.001 {
        return;
    }
    let (ground, far, low, from) = (Ink::over(DARK, 1.0), 196.0, 15.0, 100.0);
    let at = |x: f32, y: f32| (mx + x * unit, my + y * unit);
    for side in [-1.0f32, 1.0] {
        // Beside the axis, clear of the band where it is drawn.
        let beside = 0.92 * inner * round.cos();
        let centre = at(side * beside / 2.0, up * (low + far) / 2.0);
        pen.quad(centre, (beside * unit, (far - low) * unit), 0.0, ground, None);
        // Along the drawn end, out to what is beside the axis.
        let ray = (side * round.cos(), up * round.sin());
        let toward = (-side * round.sin(), up * round.cos());
        let wide = far * ((beside / far).min(1.0).acos() - round).max(0.0).sin() + 4.0;
        let middle = (from + far) / 2.0;
        let centre = at(ray.0 * middle + toward.0 * wide / 2.0, ray.1 * middle + toward.1 * wide / 2.0);
        let turn = ray.1.atan2(ray.0);
        pen.quad(centre, ((far - from) * unit, wide * unit), turn, ground, None);
        // The end itself, soft over a pixel or two, fading as the two ends meet.
        let meet = 1.0 - along(round, FRAC_PI_2 - 0.10, FRAC_PI_2);
        let band = (inner + 190.0) / 2.0;
        let size = ((190.0 - inner + 14.0) * unit, 2.2 / 0.18);
        pen.soft(Part::Glow, (0.0, 1.0), at(ray.0 * band, ray.1 * band), size, turn, Ink::over(DARK, meet));
    }
}
