//! Which point and spot lights a frame is lit by: of the world's, the most (the game's cap,
//! at most [`MOST_LIGHTS`]) that give what the eye sees the most light, chosen again each
//! frame.
//!
//! A light that gives no light (off, a `night` lamp by day, no energy, no range) never
//! takes a place, nor one whose reach does not meet what the eye sees: its sphere of
//! `range` is wholly outside a side of the view. The others are ranked by how bright they
//! are and how near the eye they are for their range, the lower slot first on a tie, and
//! the first up to the cap are drawn: the [`LIGHTS`] strongest in the view's own block,
//! which alone cast shadows, and the rest past them, each set in slot order. With more
//! than the cap, a drawn light is dimmed as its rank comes close to that of the best one
//! left out, to nothing as they meet, so a light that comes into the set or leaves it
//! fades rather than pops; one ranked exactly as the best left out (alike lamps alike far
//! off) is drawn whole, the lower slots first.
//! Nothing here is kept from one frame to the next: the same world and eye choose the
//! same lights, and a world with no more than [`LIGHTS`] that reach the view lights them
//! all at their full strength, as it did before there were more.

use frost_core::{Schema, Value};
use frost_gfx::{PointLight, LIGHTS, MOST_LIGHTS};

/// The `Light` part.
pub(crate) fn schema() -> Schema {
    Schema::new("Light")
        .field("kind", Value::Str("point".to_owned()))
        .words("kind", &["point", "spot", "sun", "ambient"])
        .color("color", 0xffffff)
        .field("energy", Value::F32(1.0))
        .field("range", Value::F32(10.0))
        .field("inner", Value::F32(20.0))
        .field("outer", Value::F32(30.0))
        .field("shadows", Value::Bool(false))
        .field("night", Value::Bool(false))
        .field("cookie", Value::Str(String::new()))
        .added("cookie")
        .added("inner")
        .added("outer")
        .added("shadows")
        .added("night")
        .field("cascades", Value::I32(1))
        .added("cascades")
        .field("fog", Value::F32(0.0))
        .added("fog")
}

/// How much a lamp that says `fog` lights the fog it stands in: that, or nothing for less
/// than 0 and for what is no number.
pub(crate) fn in_fog(asked: f32) -> f32 {
    if asked.is_finite() {
        asked.max(0.0)
    } else {
        0.0
    }
}

/// How far over the best light left out a drawn light's rank must be to be drawn at its
/// full strength: a quarter.
const MARGIN: f64 = 0.25;

/// Of `lights` (each its slot and the light), the ones to draw with the view `clip` (the
/// world to clip space, its columns one after another, depth reversed and from 0 to 1)
/// from the eye at `eye`, at most `most` (and [`MOST_LIGHTS`]): their places in `lights`,
/// each with how much of its light is drawn (1 but at the edge of the set) and its rank.
/// The [`LIGHTS`] strongest come first, then the rest, each in slot order.
pub(crate) fn chosen(
    lights: &[(u32, PointLight)],
    clip: &[f32; 16],
    eye: [f64; 3],
    most: usize,
) -> Vec<(usize, f32, f64)> {
    let most = most.min(MOST_LIGHTS);
    let mut ranked: Vec<(usize, f64)> = lights
        .iter()
        .enumerate()
        .filter_map(|(at, (_, light))| Some((at, rank(light, clip, eye)?)))
        .collect();
    ranked.sort_by(|(a, rank_a), (b, rank_b)| rank_b.total_cmp(rank_a).then(lights[*a].0.cmp(&lights[*b].0)));
    let left_out = ranked.get(most).map(|(_, rank)| *rank);
    // Those that reach the view and are drawn, and those that reach it and are not.
    frost_profile::count("lights.used", ranked.len().min(most) as u64);
    frost_profile::count("lights.left_out", ranked.len().saturating_sub(most) as u64);
    ranked.truncate(most);
    let mut drawn: Vec<(usize, f32, f64)> =
        ranked.into_iter().map(|(at, rank)| (at, whole(rank, left_out) as f32, rank)).collect();
    let strongest = drawn.len().min(LIGHTS);
    drawn[..strongest].sort_by_key(|(at, _, _)| lights[*at].0);
    drawn[strongest..].sort_by_key(|(at, _, _)| lights[*at].0);
    drawn
}

/// How much of something ranked `rank` is drawn when the best left out is ranked
/// `left_out`: whole a quarter over it, nothing as they meet. One ranked exactly as the
/// best left out is in by its lower slot, and whole: seventeen alike lamps the same way
/// off light sixteen of them, not none.
pub(crate) fn whole(rank: f64, left_out: Option<f64>) -> f64 {
    match left_out {
        Some(next) if next > 0.0 && rank > next => ((rank / next - 1.0) / MARGIN).clamp(0.0, 1.0),
        _ => 1.0,
    }
}

/// How much light `light` gives what the eye sees, to rank it by: its brightness, less as
/// the eye is further from it for its range. None when it gives none, or none in view.
fn rank(light: &PointLight, clip: &[f32; 16], eye: [f64; 3]) -> Option<f64> {
    let [r, g, b] = light.color.map(f64::from);
    let bright = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let range = f64::from(light.range);
    // Not more than 0 (a NaN too) gives nothing.
    if !(bright > 0.0 && range > 0.0) || !seen(light.at.map(f64::from), f64::from(light.range), clip) {
        return None;
    }
    let away: f64 = (0..3).map(|axis| (f64::from(light.at[axis]) - eye[axis]).powi(2)).sum();
    Some(bright / (1.0 + away / (range * range)))
}

/// Whether the ball `radius` round `at` meets the view `clip`: not wholly on the outer
/// side of any of its five sides (left, right, bottom, top, near; and depth 0, the far
/// end of a view that has one). A little more than its radius, so that nothing in it in
/// view is ever left out.
pub(crate) fn seen(at: [f64; 3], radius: f64, clip: &[f32; 16]) -> bool {
    let row = |r: usize| [0, 1, 2, 3].map(|c| f64::from(clip[c * 4 + r]));
    let (x, y, z, w) = (row(0), row(1), row(2), row(3));
    let sides = [
        [0, 1, 2, 3].map(|c| w[c] + x[c]),
        [0, 1, 2, 3].map(|c| w[c] - x[c]),
        [0, 1, 2, 3].map(|c| w[c] + y[c]),
        [0, 1, 2, 3].map(|c| w[c] - y[c]),
        [0, 1, 2, 3].map(|c| w[c] - z[c]),
        z,
    ];
    let reach = radius * 1.001 + 1e-4;
    sides.iter().all(|side| {
        let long = (side[0] * side[0] + side[1] * side[1] + side[2] * side[2]).sqrt();
        // A side with no direction (a lens that has none there) leaves nothing out.
        long == 0.0 || (side[0] * at[0] + side[1] * at[1] + side[2] * at[2] + side[3]) / long >= -reach
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use frost_core::{Mat4, Place};

    /// The eye at the origin looking down -z, 90 degrees, near 0.1, no far end.
    fn clip() -> [f32; 16] {
        Mat4::seen(&Place::ORIGIN, Mat4::lens(90.0, 1.0, 0.1, 0.0)).0
    }

    fn lamp(at: [f32; 3], range: f32, bright: f32) -> PointLight {
        PointLight { at, range, color: [bright; 3], cone: None, fog: 0.0 }
    }

    #[test]
    fn off_and_unseen_lights_take_no_place_and_the_rest_are_drawn_whole_in_slot_order() {
        let lights = [
            (9, lamp([0.0, 0.0, -5.0], 3.0, 1.0)),
            (2, lamp([0.0, 0.0, -6.0], 3.0, 0.0)),  // off
            (4, lamp([0.0, 0.0, 20.0], 3.0, 1.0)),  // behind the eye, its reach too
            (5, lamp([0.0, 0.0, 2.0], 3.0, 1.0)),   // behind the eye, its reach not
            (7, lamp([40.0, 0.0, -5.0], 3.0, 1.0)), // far off to the right
            (1, lamp([0.0, 0.0, -50.0], 0.0, 1.0)), // no range
            (3, lamp([0.0, 0.0, -9.0], 3.0, f32::NAN)),
        ];
        assert_eq!(
            chosen(&lights, &clip(), [0.0; 3], LIGHTS)
                .iter()
                .map(|(at, whole, _)| (*at, *whole))
                .collect::<Vec<_>>(),
            [(3, 1.0), (0, 1.0)]
        );
    }

    #[test]
    fn of_many_the_brightest_and_nearest_are_drawn_and_the_last_fade_towards_the_first_left_out() {
        // Twenty lamps down the view, each a metre further: the sixteen nearest are drawn.
        let lights: Vec<(u32, PointLight)> =
            (0..20).map(|i| (19 - i, lamp([0.0, 0.0, -2.0 - i as f32], 2.0, 1.0))).collect();
        let drawn = chosen(&lights, &clip(), [0.0; 3], LIGHTS);
        assert_eq!(drawn.len(), LIGHTS);
        let mut nearest: Vec<usize> = drawn.iter().map(|(at, _, _)| *at).collect();
        nearest.sort_unstable();
        assert_eq!(nearest, (0..LIGHTS).collect::<Vec<_>>());
        // In slot order, so the furthest drawn (slot 4) comes first; it is dimmed, the nearest not.
        assert_eq!(lights[drawn[0].0].0, 4);
        assert!(drawn[0].1 < 1.0, "{drawn:?}");
        assert_eq!(drawn.last().unwrap().1, 1.0);
        // The same world chooses the same, whatever order the lights come in.
        let mut turned = lights.clone();
        turned.reverse();
        let again: Vec<u32> =
            chosen(&turned, &clip(), [0.0; 3], LIGHTS).iter().map(|(at, _, _)| turned[*at].0).collect();
        let first: Vec<u32> = drawn.iter().map(|(at, _, _)| lights[*at].0).collect();
        assert_eq!(again, first);
    }

    #[test]
    fn of_alike_lamps_alike_far_off_the_lowest_slots_are_drawn_whole() {
        // Seventeen alike, each four metres ahead of the eye: none ranks above another.
        let lights: Vec<(u32, PointLight)> =
            (0..=LIGHTS as u32).map(|i| (i, lamp([0.0, 0.0, -4.0], 2.0, 1.0))).collect();
        let drawn = chosen(&lights, &clip(), [0.0; 3], LIGHTS);
        assert_eq!(
            drawn.iter().map(|(at, whole, _)| (*at, *whole)).collect::<Vec<_>>(),
            (0..LIGHTS).map(|at| (at, 1.0)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn at_sixteen_or_fewer_in_view_any_cap_chooses_as_sixteen_did() {
        // Sixteen in view and four out of it: the same choice, the same strengths and ranks,
        // whatever the cap past sixteen.
        let mut lights: Vec<(u32, PointLight)> =
            (0..16).map(|i| (30 - i, lamp([i as f32 * 0.3 - 2.0, 0.0, -3.0 - i as f32], 2.0, 1.0))).collect();
        lights.extend((0..4).map(|i| (40 + i, lamp([0.0, 0.0, 20.0 + i as f32], 3.0, 1.0))));
        let sixteen = chosen(&lights, &clip(), [0.0; 3], LIGHTS);
        assert_eq!(sixteen.len(), LIGHTS);
        for most in [17, 40, MOST_LIGHTS, usize::MAX] {
            assert_eq!(chosen(&lights, &clip(), [0.0; 3], most), sixteen, "{most}");
        }
    }

    #[test]
    fn past_sixteen_the_strongest_come_first_then_the_rest_each_in_slot_order_all_whole() {
        // Forty lamps down the view, a metre apart, slots against their nearness: with room
        // for all, all are drawn whole; the sixteen nearest first.
        let lights: Vec<(u32, PointLight)> =
            (0..40).map(|i| (100 - i, lamp([0.0, 0.0, -2.0 - i as f32], 2.0, 1.0))).collect();
        let drawn = chosen(&lights, &clip(), [0.0; 3], MOST_LIGHTS);
        assert_eq!(drawn.len(), 40);
        assert!(drawn.iter().all(|(_, whole, _)| *whole == 1.0));
        let slots: Vec<u32> = drawn.iter().map(|(at, _, _)| lights[*at].0).collect();
        let (strongest, rest) = slots.split_at(LIGHTS);
        assert_eq!(strongest, (85..=100).collect::<Vec<_>>(), "the sixteen nearest, in slot order");
        assert_eq!(rest, (61..=84).collect::<Vec<_>>(), "the others, in slot order");
    }

    #[test]
    fn a_light_crossing_into_a_set_past_sixteen_fades_in_from_nothing() {
        // As at sixteen, at a cap of twenty: twenty fixed lamps and one that comes nearer.
        let mut lights: Vec<(u32, PointLight)> =
            (0..20).map(|i| (i, lamp([0.0, 0.0, -3.0 - i as f32 * 0.1], 2.0, 1.0))).collect();
        let furthest = -3.0 - 19.0 * 0.1;
        for (z, near_nothing) in [(furthest - 0.001, true), (furthest + 0.001, true), (-3.0, false)] {
            lights.truncate(20);
            lights.push((20, lamp([0.0, 0.0, z], 2.0, 1.0)));
            let drawn = chosen(&lights, &clip(), [0.0; 3], 20);
            assert_eq!(drawn.len(), 20);
            let given =
                |slot: u32| drawn.iter().find(|(at, _, _)| lights[*at].0 == slot).map_or(0.0, |(_, f, _)| *f);
            assert_eq!(given(19).max(given(20)) < 0.01, near_nothing, "{z}: {drawn:?}");
        }
    }

    #[test]
    fn a_light_crossing_into_the_set_fades_in_from_nothing() {
        // Sixteen fixed lamps and one that comes nearer: just as it passes the furthest of
        // them, what each gives is near nothing, on both sides of the swap.
        let mut lights: Vec<(u32, PointLight)> =
            (0..16).map(|i| (i, lamp([0.0, 0.0, -3.0 - i as f32 * 0.1], 2.0, 1.0))).collect();
        let furthest = -3.0 - 15.0 * 0.1;
        for (z, near_nothing) in [(furthest - 0.001, true), (furthest + 0.001, true), (-3.0, false)] {
            lights.truncate(16);
            lights.push((16, lamp([0.0, 0.0, z], 2.0, 1.0)));
            let drawn = chosen(&lights, &clip(), [0.0; 3], LIGHTS);
            let given =
                |slot: u32| drawn.iter().find(|(at, _, _)| lights[*at].0 == slot).map_or(0.0, |(_, f, _)| *f);
            let swapping = given(15).max(given(16));
            assert_eq!(swapping < 0.01, near_nothing, "{z}: {drawn:?}");
        }
    }
}
