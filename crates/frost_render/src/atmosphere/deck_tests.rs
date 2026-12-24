//! A closed sky's light, held to what an overcast day is: no sun, one grey, less from below.
use super::super::*;
use frost_core::{Space, Value};
use frost_gfx::Camera;

/// A world with the look `overcast` and its sun's shadows asked for, and what draws it.
struct Day {
    world: World,
    renderer: crate::Renderer,
    sky: (frost_core::Entity, frost_core::ComponentId),
}

impl Day {
    fn new() -> Self {
        let mut world = World::new();
        let renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
        let id = world.component("Sky").unwrap();
        let entity = world.spawn();
        world.insert(entity, id).unwrap();
        world.set(entity, id, "look", Value::Str("overcast".into())).unwrap();
        world.set(entity, id, "shadows", Value::Bool(true)).unwrap();
        Self { world, renderer, sky: (entity, id) }
    }
    fn set(&mut self, fields: &[(&str, f32)]) {
        for (field, value) in fields {
            self.world.set(self.sky.0, self.sky.1, field, Value::F32(*value)).unwrap();
        }
    }
    /// What a picture draws with now, its light settled.
    fn settled(&mut self, fields: &[(&str, f32)]) -> (View3, Arc<SkyData>) {
        self.set(fields);
        let camera = Camera::pixels(80.0, 60.0);
        self.renderer.settle_sky(&self.world, camera);
        let view = self.renderer.frame_lighting(&self.world, camera).unwrap();
        let data = view.atmosphere.clone().unwrap();
        (view, data)
    }
}

const UP: [f32; 3] = [0.0, 1.0, 0.0];
const DOWN: [f32; 3] = [0.0, -1.0, 0.0];

/// Some hundreds of ways about the sky, none under the horizon.
fn ways() -> impl Iterator<Item = [f32; 3]> {
    (0..1024).map(|i| lighting::sphere_direction(i, 2048).map(|v| v as f32))
}

fn grey(rgb: [f32; 3]) -> f32 {
    rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722
}

/// How far apart the brightest and the dimmest of a colour's three are, over the brightest.
fn colour(rgb: [f32; 3]) -> f32 {
    let (most, least) = (rgb[0].max(rgb[1]).max(rgb[2]), rgb[0].min(rgb[1]).min(rgb[2]));
    (most - least) / most
}

#[test]
fn a_coverage_of_two_leaves_no_sun_no_moon_no_star_and_no_shadow() {
    let mut day = Day::new();
    let (open, _) = day.settled(&[("time", 12.0), ("cloud_coverage", 1.0)]);
    assert!(open.shadow.is_some() && open.sun_color[0] > 0.5, "whole cloud lets the sun through");
    for time in [0.0, 6.2, 12.0, 17.9, 18.6] {
        let (view, data) = day.settled(&[("time", time), ("cloud_coverage", 2.0)]);
        assert_eq!((view.sun_color, data.moon_color), ([0.0; 3], [0.0; 3]), "at {time}");
        assert_eq!(data.weather[2][0], 0.0, "no high cloud is worked out behind it");
        assert!(view.shadow.is_none() && view.cascades.iter().all(Option::is_none), "at {time}");
        for way in ways().chain([data.sun, data.moon]) {
            assert_eq!(data.celestial(way), [0.0; 3], "a disc or a star at {time}, {way:?}");
        }
    }
}

#[test]
fn a_closed_sky_lights_things_grey_from_above_and_by_the_ground_s_share_from_below() {
    let mut day = Day::new();
    for (albedo, soft) in [(0.2, ""), (0.6, "soft")] {
        day.world.set(day.sky.0, day.sky.1, "clouds", Value::Str(soft.into())).unwrap();
        let (_, data) = day.settled(&[("time", 13.0), ("cloud_coverage", 2.0), ("albedo", albedo)]);
        let (above, below) = (data.ambient(UP), data.ambient(DOWN));
        assert!(colour(above) < 0.15, "a grey day: {above:?}");
        let share = grey(below) / grey(above);
        assert!((share - albedo).abs() < 0.07, "the ground gives back {albedo}: {share}");
        // The clouds are as bright as the light under them: the sky a level place sees, each
        // way counted by its height.
        let up = ways().map(|way| way[1]).sum::<f32>();
        let sky = ways().map(|way| way[1] * grey(data.radiance(way))).sum::<f32>() / up;
        assert!((sky / grey(above) - 1.0).abs() < 0.15, "the sky {sky}, a level place {above:?}");
    }
    // An open sky lights them from below as its horizon is bright, as it always did: by far
    // more than the ground gives back.
    let (_, open) = day.settled(&[("cloud_coverage", 1.0), ("albedo", 0.2)]);
    assert!(grey(open.ambient(DOWN)) > grey(open.ambient(UP)) * 0.6);
}

/// Overhead a closed sky is brightest and at the horizon half as bright, evenly between, and
/// grey all over: no blue is left, and nothing warm where the sun would stand.
#[test]
fn a_closed_sky_is_grey_and_brightest_overhead() {
    let mut day = Day::new();
    for look in ["overcast", "storm"] {
        day.world.set(day.sky.0, day.sky.1, "look", Value::Str(look.into())).unwrap();
        let (_, data) = day.settled(&[("time", 13.0)]);
        assert_eq!(data.closed, 1.0, "`{look}` is a closed sky");
        let mut last = 0.0;
        for tenth in 0..=10 {
            let up = tenth as f32 / 10.0;
            let flat = (1.0 - up * up).sqrt();
            let round = (0..8).map(|turn| {
                let turn = turn as f32 * std::f32::consts::FRAC_PI_4;
                data.air([turn.sin() * flat, up, turn.cos() * flat])
            });
            let row: Vec<[f32; 3]> = round.collect();
            assert!(row.iter().all(|rgb| colour(*rgb) < 0.1), "{look} {up}: {row:?}");
            let bright = row.iter().map(|rgb| grey(*rgb)).sum::<f32>() / 8.0;
            assert!(bright > last, "{look} {up}: {bright} after {last}");
            last = bright;
        }
        let horizon = grey(data.air([1.0, 0.0, 0.0]));
        assert!((last / horizon - 2.0).abs() < 0.05, "{look}: {last} overhead, {horizon} at the horizon");
    }
}

/// A closed evening dims as it goes, and there is light enough left to see a street by.
#[test]
fn a_closed_evening_dims_and_stays_to_be_seen() {
    let mut day = Day::new();
    let mut light = |time: f32| grey(day.settled(&[("time", time)]).1.ambient(UP));
    let noon = light(12.0);
    let evening = [15.0, 17.0, 17.7, 18.1, 18.5, 19.0].map(&mut light);
    assert!(evening[0] < noon && evening.windows(2).all(|two| two[1] < two[0]), "{noon}, {evening:?}");
    assert!(evening[2] > noon * 0.3 && evening[5] < noon * 0.2, "{noon}, {evening:?}");
}

/// What a surface far into the haze or the fog fades to is what the sky is at the horizon
/// behind it, whichever way the eye looks and whatever the hour.
#[test]
fn land_fades_into_a_closed_sky_with_no_seam() {
    let mut day = Day::new();
    for time in [6.0, 13.0, 17.6, 23.0] {
        let (_, data) = day.settled(&[("time", time), ("cloud_coverage", 2.0), ("cloud_density", 4.0)]);
        for turn in 0..36 {
            let turn = (turn as f32 * 10.0).to_radians();
            let toward = |lift: f32| {
                let flat = (1.0 - lift * lift).sqrt();
                [turn.sin() * flat, lift, -turn.cos() * flat]
            };
            let land = data.air(toward(-0.02)).map(|v| v * data.weather[4][3]);
            let sky = data.radiance(toward(0.02));
            for c in 0..3 {
                // The sky two hundredths up is that much brighter than its horizon.
                assert!((land[c] * 1.02 - sky[c]).abs() <= sky[c] * 5e-3, "at {time}: {land:?}, {sky:?}");
            }
        }
    }
    // Under whole cloud with the sun over it the fog is dimmed and the horizon is not.
    let (_, open) = day.settled(&[("time", 13.0), ("cloud_coverage", 1.0)]);
    let way = [0.0, 0.02, -1.0];
    assert!(grey(open.air(way)) * open.weather[4][3] < grey(open.radiance(way)) * 0.5);
}

/// `cloud_density` says how dark the day is, by the law a cloud's shadow has.
#[test]
fn the_thicker_the_closed_clouds_the_darker_the_day() {
    let mut day = Day::new();
    let mut light = |density: f32| {
        let (_, data) = day.settled(&[("cloud_coverage", 2.0), ("cloud_density", density)]);
        grey(data.ambient(UP)) * (1.0 + 1.6 * density)
    };
    let thin = light(0.3);
    for density in [1.0, 2.0, 4.0] {
        let share = light(density) / thin;
        assert!((share - 1.0).abs() < 0.05, "{density}: {share} of what the law says");
    }
}

/// From 1 to 2 the day dims evenly, starts from the sky as it is at 1 and never flickers.
#[test]
fn the_clouds_close_with_no_step_in_the_light() {
    let mut day = Day::new();
    day.set(&[("time", 13.0), ("cloud_density", 1.0)]);
    let mut light = |coverage: f32| {
        let (view, data) = day.settled(&[("cloud_coverage", coverage)]);
        (grey(view.sun_color), grey(data.ambient(UP)), grey(data.ambient(DOWN)), data)
    };
    let (sun, above, below, open) = light(1.0);
    let (just_sun, just_above, just_below, _) = light(1.01);
    for (now, was) in [(just_sun, sun), (just_above, above), (just_below, below)] {
        assert!((now / was - 1.0).abs() < 0.03, "{now} just over 1, {was} at 1");
    }
    let mut last = (sun, below);
    for tenth in 1..=10 {
        let (sun_now, _, below_now, _) = light(1.0 + tenth as f32 / 10.0);
        assert!((sun_now - sun * (1.0 - tenth as f32 / 10.0)).abs() < sun * 1e-4);
        assert!(below_now < last.1, "less from below at {tenth}: {below_now}, {}", last.1);
        last = (sun_now, below_now);
    }
    // Opened again it is the sky it was, to the bit.
    assert_eq!(light(1.0).3, open);
}

/// Which edits work the sky's own light out anew: how far a closed sky is closed, how thick
/// it is and how high, and none of them while it is open.
#[test]
fn only_a_closed_sky_s_light_depends_on_its_clouds() {
    let mut day = Day::new();
    let read = |day: &mut Day, fields: &[(&str, f32)]| {
        day.set(fields);
        Params::read(&day.world, day.sky.1, 0, [0.0; 3]).unwrap()
    };
    let changed = |was: Params, now: &Params| {
        let same_light = was.same_light(now);
        let built = invalidation::Environment { p: was, eye: [0.0; 3], step: 0, exact: true };
        (built.changed(now), !same_light)
    };
    let half = read(&mut day, &[("cloud_coverage", 0.5)]);
    assert_eq!(half.closed(), 0.0);
    let whole = read(&mut day, &[("cloud_coverage", 1.0)]);
    let thick = read(&mut day, &[("cloud_density", 3.0)]);
    assert_eq!((changed(half, &whole), changed(whole, &thick)), ((false, false), (false, false)));
    let closed = read(&mut day, &[("cloud_coverage", 2.0)]);
    assert_eq!((closed.closed(), changed(thick, &closed)), (1.0, (true, true)));
    let thin = read(&mut day, &[("cloud_density", 1.0)]);
    assert_eq!(changed(closed, &thin), (true, true));
    let high = read(&mut day, &[("cloud_height", 900.0)]);
    assert_eq!(changed(thin, &high), (true, true));
    // Clouds of no density close nothing, and over 2 is 2.
    assert_eq!(read(&mut day, &[("cloud_density", 0.0)]).closed(), 0.0);
    assert_eq!(read(&mut day, &[("cloud_density", 1.0), ("cloud_coverage", 7.0)]), {
        let two = read(&mut day, &[("cloud_coverage", 2.0)]);
        assert_eq!(two.coverage[0], 2.0);
        two
    });
}

/// A script that cuts to an overcast scene has its light in the first picture; one that
/// closes the clouds by and by has it in slices, as the sun's own way across the sky.
#[test]
fn a_cut_to_a_closed_sky_is_lit_at_once_and_a_slow_closing_in_slices() {
    let mut day = Day::new();
    let camera = Camera::pixels(80.0, 60.0);
    day.set(&[("cloud_coverage", 1.0)]);
    day.renderer.frame_lighting(&day.world, camera).unwrap();
    day.world.advance_change_tick();
    day.set(&[("cloud_coverage", 1.05)]);
    day.renderer.frame_lighting(&day.world, camera).unwrap();
    assert!(day.renderer.atmosphere.pending.is_some(), "a slow closing");
    day.world.advance_change_tick();
    day.set(&[("cloud_coverage", 2.0)]);
    let cut = day.renderer.frame_lighting(&day.world, camera).unwrap().atmosphere.unwrap();
    assert!(day.renderer.atmosphere.pending.is_none());
    let mut fresh = crate::Renderer::in_space(&mut World::new(), false, Space::Three).unwrap();
    let never_open = fresh.frame_lighting(&day.world, camera).unwrap().atmosphere.unwrap();
    assert_eq!(cut, never_open);
}

/// A pictured sky closed over its sun: the picture and the light it gives stay to the bit, and
/// the sun, the moon and the shadows go evenly, as under clouds that are drawn. Up to 1 the
/// coverage changes nothing at all.
#[test]
fn a_pictured_sky_closes_over_the_sun_and_stays_as_painted() {
    let mut day = Day::new();
    let pixels = [[90, 96, 104, 255], [60, 64, 70, 255]].concat().repeat(4);
    day.renderer.set_image("sky.png", 4, 2, pixels).unwrap();
    day.world.set(day.sky.0, day.sky.1, "look", Value::Str("clear".into())).unwrap();
    day.world.set(day.sky.0, day.sky.1, "picture", Value::Str("sky.png".into())).unwrap();
    let (open, painted) = day.settled(&[("time", 16.0)]);
    assert!(open.shadow.is_some() && open.sun_color[0] > 0.5);
    for coverage in [0.0, 0.6, 1.0] {
        let (view, data) = day.settled(&[("cloud_coverage", coverage)]);
        assert_eq!((view.sun_color, view.shadow), (open.sun_color, open.shadow), "{coverage}");
        assert_eq!((data.moon_color, data.sh), (painted.moon_color, painted.sh), "{coverage}");
        assert_eq!(data.texels, painted.texels, "{coverage}");
    }
    for coverage in [1.25, 1.5, 2.0] {
        let (view, data) = day.settled(&[("cloud_coverage", coverage)]);
        let left = 2.0 - coverage;
        for (now, was) in view.sun_color.iter().zip(open.sun_color) {
            assert!((now - was * left).abs() < 1e-5, "{coverage}: {now} of {was}");
        }
        for (now, was) in data.moon_color.iter().zip(painted.moon_color) {
            assert!((now - was * left).abs() < 1e-5, "{coverage}: {now} of {was}");
        }
        assert_eq!(view.shadow.is_some(), left > 0.0, "{coverage}");
        assert!(data.texels == painted.texels && data.sh == painted.sh, "the picture at {coverage}");
        for way in ways() {
            assert_eq!(data.radiance(way), painted.radiance(way), "{coverage}, {way:?}");
            assert_eq!(data.air(way), painted.air(way), "what the haze is lit by at {coverage}, {way:?}");
        }
    }
    // A script that closes it while it plays works no sky out again.
    let camera = Camera::pixels(80.0, 60.0);
    day.world.advance_change_tick();
    day.set(&[("cloud_coverage", 1.1)]);
    let view = day.renderer.frame_lighting(&day.world, camera).unwrap();
    assert!(day.renderer.atmosphere.pending.is_none());
    assert!((view.sun_color[0] - open.sun_color[0] * 0.9).abs() < 1e-5);
}
