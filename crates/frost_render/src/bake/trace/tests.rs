//! What a bake is held to: rooms with one light, whose light can be worked out.

use super::*;

/// No light that is everywhere: the scene's own light alone.
const AMBIENT: [f32; 3] = [0.0; 3];

/// What a surface at `at` facing `n` is lit by, for a scene whose only sky is `ambient`:
/// the scene's light and the ambient light times the share the grid sees of it.
fn lit(baked: &Baked, ambient: [f32; 3], at: [f32; 3], n: [f32; 3]) -> [f32; 3] {
    let (scene, share) = baked.light(at, n);
    [0, 1, 2].map(|c| scene[c] + ambient[c] * share)
}
use crate::bake::{Reflections, Surface};

/// A closed box of 4 by 3 by 4 metres, its faces turned in, a red wall at -x, a
/// glowing panel on the ceiling, and nothing else lighting it.
pub(in crate::bake) fn room() -> Scene {
    let mut scene = Scene::default();
    let quad = |scene: &mut Scene, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], s: u32| {
        scene.triangles.push([a, b, c]);
        scene.triangles.push([a, c, d]);
        scene.surface_of.extend([s, s]);
        scene.uvs.extend([[[0.0; 2]; 3]; 2]);
    };
    scene.surfaces = vec![
        Surface { albedo: [0.7; 3], ..Surface::default() },
        Surface { albedo: [0.8, 0.05, 0.05], ..Surface::default() },
        Surface { albedo: [0.7; 3], glow: [4.0; 3], double_sided: true },
    ];
    let (l, h) = ([-2.0, 0.0, -2.0], [2.0, 3.0, 2.0]);
    // Floor (facing up), ceiling (down), walls facing in.
    quad(&mut scene, [l[0], l[1], l[2]], [l[0], l[1], h[2]], [h[0], l[1], h[2]], [h[0], l[1], l[2]], 0);
    quad(&mut scene, [l[0], h[1], l[2]], [h[0], h[1], l[2]], [h[0], h[1], h[2]], [l[0], h[1], h[2]], 0);
    quad(&mut scene, [l[0], l[1], l[2]], [l[0], h[1], l[2]], [l[0], h[1], h[2]], [l[0], l[1], h[2]], 1);
    quad(&mut scene, [h[0], l[1], l[2]], [h[0], l[1], h[2]], [h[0], h[1], h[2]], [h[0], h[1], l[2]], 0);
    quad(&mut scene, [l[0], l[1], l[2]], [h[0], l[1], l[2]], [h[0], h[1], l[2]], [l[0], h[1], l[2]], 0);
    quad(&mut scene, [l[0], l[1], h[2]], [l[0], h[1], h[2]], [h[0], h[1], h[2]], [h[0], l[1], h[2]], 0);
    // The panel, just under the ceiling.
    let y = 2.95;
    quad(&mut scene, [-0.5, y, -0.5], [0.5, y, -0.5], [0.5, y, 0.5], [-0.5, y, 0.5], 2);
    scene
}

pub(in crate::bake) fn settings() -> Settings {
    Settings {
        spacing: 1.0,
        rays: 64,
        glows: 64,
        bounces: 2,
        bounds: Some(([-2.5, -0.5, -2.5], [2.5, 3.5, 2.5])),
        boxes: Vec::new(),
        reflections: Reflections::None,
        visibility: false,
    }
}

#[test]
fn the_same_scene_bakes_the_same_bytes_on_any_number_of_threads() {
    let one = bake(&room(), &settings(), 1).unwrap();
    let four = bake(&room(), &settings(), 4).unwrap();
    assert_eq!(one.to_bytes(), four.to_bytes());
    assert_eq!(one.grids[0].counts, [5, 4, 5]);
    // And with many glowing triangles, each probe going its own way down their tree.
    let lamps = lamps(0.001);
    let lit = Settings { bounds: Some(([-1.0, -1.0, -1.0], [1.0, 1.0, 1.0])), ..settings() };
    assert_eq!(bake(&lamps, &lit, 1).unwrap().to_bytes(), bake(&lamps, &lit, 3).unwrap().to_bytes());
}

/// A reflection probe in the middle of the room: looking at the red wall (-x) it sees red,
/// across the room the white wall the panel lights, and the same bytes on any threads.
#[test]
fn a_reflection_probe_sees_the_red_wall_and_the_room_it_stands_in() {
    let placed = vec![([0.0, 1.5, 0.0], [-2.0, 0.0, -2.0], [2.0, 3.0, 2.0])];
    let settings = Settings { reflections: Reflections::Placed(placed), ..settings() };
    let baked = bake(&room(), &settings, 2).unwrap();
    assert_eq!(baked.reflections.len(), 1);
    let (red, shown) = baked.reflected([0.0, 1.5, 0.0], [-1.0, 0.0, 0.0], 0.0);
    let (white, _) = baked.reflected([0.0, 1.5, 0.0], [1.0, 0.0, 0.0], 0.0);
    assert_eq!(shown, 1.0);
    assert!(red[0] > 4.0 * red[1] && white[1] > 0.5 * white[0] && white[1] > 0.01, "{red:?} {white:?}");
    assert_eq!(bake(&room(), &settings, 1).unwrap().to_bytes(), baked.to_bytes());
}

/// A square `side` across at `at`, facing the way `n` (one of the axes) says, as two
/// triangles of surface `s`.
fn square(scene: &mut Scene, at: [f32; 3], n: usize, facing: f32, side: f32, s: u32) {
    let (u, v) = ((n + 1) % 3, (n + 2) % 3);
    let corner = |a: f32, b: f32| {
        let mut p = at;
        p[u] += a * side / 2.0;
        p[v] += b * side / 2.0;
        p
    };
    let (a, b, c, d) = (corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0));
    // (u x v) is the axis n: anticlockwise faces it, clockwise faces away.
    if facing > 0.0 {
        quad(scene, [a, b, c, d], s);
    } else {
        quad(scene, [a, d, c, b], s);
    }
}

/// A tiny bright square (a tenth of a metre, glowing 100) a metre from the origin,
/// facing it, and a great dim one (400 metres, glowing `dim`) 200 metres off the other
/// way, facing it too, in 64 pieces: 130 glowing triangles in all.
fn lamps(dim: f32) -> Scene {
    let mut scene = Scene {
        surfaces: vec![
            Surface { glow: [100.0; 3], ..Surface::default() },
            Surface { glow: [dim; 3], ..Surface::default() },
        ],
        ..Scene::default()
    };
    square(&mut scene, [0.0, 0.0, 1.0], 2, -1.0, 0.1, 0);
    for i in 0..8 {
        for j in 0..8 {
            let at = [-175.0 + 50.0 * i as f32, -175.0 + 50.0 * j as f32, -200.0];
            square(&mut scene, at, 2, 1.0, 50.0, 1);
        }
    }
    scene
}

/// A small bright glow beside a probe lights it at a modest count of points although a
/// great dim one far off gives 160 times its light in all: drawn by light alone, its
/// 64 points would fall on the tiny one 0.4 times on the mean (none, or one worth 2.5
/// times the whole), and the probe was lit 0 or 2.5 times what it is.
#[test]
fn a_small_bright_glow_beside_a_probe_lights_it_beside_a_great_dim_one_far_off() {
    let scene = lamps(0.001);
    let one = Settings {
        spacing: 1.0,
        rays: 64,
        glows: 64,
        bounces: 1,
        bounds: Some(([0.0; 3], [0.0; 3])),
        boxes: Vec::new(),
        reflections: Reflections::None,
        visibility: false,
    };
    let baked = bake(&scene, &one, 1).unwrap();
    assert_eq!(baked.grids[0].probes.len(), 1);
    // The solid angle of a square 2a across seen square on from d is 4 asin(a^2 / (a^2 + d^2)),
    // and the probe's constant band is Y0 times the radiance over it, times Y0 again.
    let solid = |a: f64, d: f64| 4.0 * (a * a / (a * a + d * d)).asin();
    let seen = 100.0 * solid(0.05, 1.0) + 0.001 * solid(200.0, 200.0);
    let want = Y0 * Y0 * seen;
    let got = f64::from(baked.grids[0].probes[0].sh[0][0]);
    assert!((got - want).abs() < 0.05 * want, "{got} against {want}");
}

#[test]
fn a_glowing_panel_lights_the_room_and_the_red_wall_tints_what_faces_it() {
    let baked = bake(&room(), &settings(), 2).unwrap();
    let floor = lit(&baked, AMBIENT, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    assert!(floor[1] > 0.08, "the panel lights the floor: {floor:?}");
    let facing_red = lit(&baked, AMBIENT, [0.0, 1.5, 0.0], [-1.0, 0.0, 0.0]);
    let facing_away = lit(&baked, AMBIENT, [0.0, 1.5, 0.0], [1.0, 0.0, 0.0]);
    let warmth = |c: [f32; 3]| c[0] / c[1].max(1e-6);
    assert!(warmth(facing_red) > warmth(facing_away) * 1.05, "{facing_red:?} {facing_away:?}");
}

#[test]
fn open_air_bakes_to_the_light_that_is_everywhere_and_half_of_it_by_a_floor() {
    // One small triangle far off: every probe sees the open air on every side.
    let mut scene = Scene { ambient: [0.3, 0.2, 0.1], ..Scene::default() };
    scene.triangles.push([[100.0, 0.0, 100.0], [101.0, 0.0, 100.0], [100.0, 0.0, 101.0]]);
    scene.surface_of.push(0);
    scene.uvs.push([[0.0; 2]; 3]);
    scene.surfaces.push(Surface::default());
    let open = Settings {
        spacing: 1.0,
        rays: 256,
        glows: 256,
        bounces: 1,
        bounds: Some(([0.0; 3], [1.0; 3])),
        boxes: Vec::new(),
        reflections: Reflections::None,
        visibility: false,
    };
    let baked = bake(&scene, &open, 1).unwrap();
    for n in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]] {
        let got = lit(&baked, scene.ambient, [0.5; 3], n);
        assert!(
            (0..3).all(|c| (got[c] - scene.ambient[c]).abs() < 0.01 * scene.ambient[c] + 1e-4),
            "{got:?}"
        );
    }
    // A black floor under the probes takes the lower half of the sky: a surface facing
    // up keeps all of it, one facing sideways half, as the cosine says.
    let (l, h) = (-500.0, 500.0);
    scene.triangles =
        vec![[[l, -0.01, l], [l, -0.01, h], [h, -0.01, h]], [[l, -0.01, l], [h, -0.01, h], [h, -0.01, l]]];
    scene.surface_of = vec![0, 0];
    scene.uvs = vec![[[0.0; 2]; 3]; 2];
    let baked = bake(&scene, &open, 1).unwrap();
    let up = lit(&baked, scene.ambient, [0.5, 0.5, 0.5], [0.0, 1.0, 0.0]);
    let side = lit(&baked, scene.ambient, [0.5, 0.5, 0.5], [1.0, 0.0, 0.0]);
    // The sky over a floor is L (1 + cos) / 2, which first-order harmonics hold exactly.
    assert!((up[0] - 0.3).abs() < 0.01 && (side[0] - 0.15).abs() < 0.01, "{up:?} {side:?}");
}

#[test]
fn a_room_whose_walls_all_glow_lights_a_point_in_it_as_their_glow() {
    // Every face of the closed room glows 1 and gives nothing back: a point anywhere in
    // it sees 1 every way, which the points drawn on the glow must add up to.
    let mut scene = room();
    scene.triangles.truncate(12);
    scene.surface_of.truncate(12);
    scene.uvs.truncate(12);
    scene.surfaces = vec![Surface { glow: [1.0; 3], ..Surface::default() }];
    scene.surface_of.iter_mut().for_each(|s| *s = 0);
    let open = Settings {
        spacing: 1.0,
        rays: 1024,
        glows: 1024,
        bounces: 1,
        bounds: Some(([-1.0, 1.0, -1.0], [1.0, 2.0, 1.0])),
        boxes: Vec::new(),
        reflections: Reflections::None,
        visibility: false,
    };
    let baked = bake(&scene, &open, 2).unwrap();
    for n in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]] {
        let got = lit(&baked, AMBIENT, [0.0, 1.5, 0.0], n);
        assert!((got[0] - 1.0).abs() < 0.05, "{n:?} {got:?}");
    }
}

#[test]
fn a_denser_box_bakes_its_own_grid_inside_the_whole_and_agrees_with_it() {
    // One bounce: what a probe gathers then depends on nothing but where it stands.
    let mut settings = Settings { bounces: 1, ..settings() };
    settings.boxes = vec![([-2.0, 0.0, -2.0], [2.0, 3.0, 2.0], 0.25)];
    let baked = bake(&room(), &settings, 2).unwrap();
    assert_eq!((baked.grids.len(), baked.grids[1].counts), (2, [16, 12, 16]));
    // Inside the box the denser grid lights a point as a whole grid that dense does.
    let dense = Settings { spacing: 0.25, bounces: 1, ..self::settings() };
    let dense = bake(&room(), &dense, 2).unwrap();
    let at = [0.1, 1.6, -0.2];
    let (fine, whole) =
        (lit(&baked, AMBIENT, at, [0.0, 1.0, 0.0]), lit(&dense, AMBIENT, at, [0.0, 1.0, 0.0]));
    assert!((fine[1] - whole[1]).abs() < 0.01 * whole[1], "{fine:?} {whole:?}");
}

#[test]
fn a_bake_s_key_holds_its_code_and_not_its_tests() {
    let key = Settings::default().key_text();
    assert!(key.contains("code sha256:"), "{key}");
    assert!(!crate::bake::code().contains("mod tests"), "the tests are left out of the code");
    assert_eq!(crate::bake::without_tests("a\n#[cfg(test)]\nmod tests {}"), "a");
    assert!(
        crate::bake::code().contains("pub fn without_tests"),
        "the code after a mention of tests is kept"
    );
}

/// One face of `scene` as two triangles of surface `s`, its front (anticlockwise) the
/// side `(b - a) x (c - a)` points to.
fn quad(scene: &mut Scene, [a, b, c, d]: [[f32; 3]; 4], s: u32) {
    scene.triangles.extend([[a, b, c], [a, c, d]]);
    scene.surface_of.extend([s, s]);
    scene.uvs.extend([[[0.0; 2]; 3]; 2]);
}

fn grid(from: [f32; 3], to: [f32; 3], spacing: f32, rays: u32, bounces: u32) -> Settings {
    Settings {
        spacing,
        rays,
        glows: rays,
        bounces,
        bounds: Some((from, to)),
        boxes: Vec::new(),
        reflections: Reflections::None,
        visibility: false,
    }
}

/// A wall at x = 0 facing +x, albedo 0.8, lit by a sun at 45 degrees, over a black floor:
/// from the floor at its foot the wall fills a quarter of the sphere, which is half of what
/// a floor sees (its form factor), so the floor is lit 0.5 * 0.8 * cos 45 = 0.283.
#[test]
fn a_sunlit_wall_lights_the_floor_at_its_foot_by_its_form_factor() {
    let big = 200.0;
    let mut scene = Scene {
        sun: ([-std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2, 0.0], [1.0; 3]),
        ..Scene::default()
    };
    scene.surfaces = vec![Surface { albedo: [0.8; 3], ..Surface::default() }, Surface::default()];
    quad(&mut scene, [[0.0, 0.0, -big], [0.0, big, -big], [0.0, big, big], [0.0, 0.0, big]], 0);
    quad(&mut scene, [[0.0, -0.01, -big], [0.0, -0.01, big], [big, -0.01, big], [big, -0.01, -big]], 1);
    let baked = bake(&scene, &grid([0.5, 0.0, -1.0], [2.5, 2.0, 1.0], 0.5, 1024, 2), 4).unwrap();
    let want = 0.5 * 0.8 * std::f32::consts::FRAC_1_SQRT_2;
    for x in [0.5, 1.0, 2.0] {
        let floor = lit(&baked, AMBIENT, [x, 0.0, 0.0], [0.0, 1.0, 0.0])[0];
        assert!((floor - want).abs() < 0.1 * want, "at {x}: {floor} against {want}");
    }
}

/// The white furnace of bounces: a closed room whose every face glows 1 and gives back
/// half of what reaches it is lit 1, then 1.5, 1.75 and on to 2 as the bounces add up,
/// in its middle and by a corner alike.
#[test]
fn light_bounced_round_a_closed_room_adds_up_as_a_geometric_series() {
    let mut scene = room();
    scene.triangles.truncate(12);
    scene.surface_of.truncate(12);
    scene.uvs.truncate(12);
    scene.surfaces = vec![Surface { albedo: [0.5; 3], glow: [1.0; 3], ..Surface::default() }];
    scene.surface_of.iter_mut().for_each(|s| *s = 0);
    for bounces in [1, 2, 3, 8] {
        let baked = bake(&scene, &grid([-2.0, 0.0, -2.0], [2.0, 3.0, 2.0], 0.5, 1024, bounces), 4).unwrap();
        let want = 2.0 * (1.0 - 0.5f32.powi(bounces as i32));
        for (at, n) in [([0.0, 1.5, 0.0], [0.0, 1.0, 0.0]), ([1.5, 0.5, 1.5], [1.0, 0.0, 0.0])] {
            let got = lit(&baked, AMBIENT, at, n)[0];
            assert!((got - want).abs() < 0.03 * want, "{bounces} bounces at {at:?}: {got} against {want}");
        }
    }
}

/// The room lit by its panel alone (4, a square metre, facing down), every face giving
/// back 0.7: what arrives on its 80 square metres of faces is what the panel sends (4)
/// and 0.7 of all that arrives, so 4 / (80 * 0.3) on the mean, once the bounces are
/// enough (0.7 to the 16th is 0.3%): no light is lost from one bounce to the next.
#[test]
fn a_room_lit_by_one_panel_keeps_all_its_light() {
    let mut scene = room();
    scene.surfaces[1].albedo = [0.7; 3];
    scene.surfaces[2].double_sided = false;
    let baked = bake(&scene, &grid([-2.0, 0.0, -2.0], [2.0, 3.0, 2.0], 0.5, 1024, 16), 4).unwrap();
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([0.0, 1.0, 0.0], [0.0, 0.01, 0.0], [4.0, 0.0, 4.0]),
        ([0.0, -1.0, 0.0], [0.0, 2.99, 0.0], [4.0, 0.0, 4.0]),
        ([1.0, 0.0, 0.0], [-1.99, 1.5, 0.0], [0.0, 3.0, 4.0]),
        ([-1.0, 0.0, 0.0], [1.99, 1.5, 0.0], [0.0, 3.0, 4.0]),
        ([0.0, 0.0, 1.0], [0.0, 1.5, -1.99], [4.0, 3.0, 0.0]),
        ([0.0, 0.0, -1.0], [0.0, 1.5, 1.99], [4.0, 3.0, 0.0]),
    ];
    let (mut sum, mut area, steps) = (0.0f64, 0.0f64, 20);
    for (n, middle, size) in faces {
        let a = f64::from(size.iter().filter(|v| **v > 0.0).product::<f32>());
        let mut e = 0.0f64;
        for i in 0..steps {
            for j in 0..steps {
                let [u, v] = [i, j].map(|t| (t as f32 + 0.5) / steps as f32 - 0.5);
                let along = match size {
                    [0.0, _, _] => [0.0, u, v],
                    [_, 0.0, _] => [u, 0.0, v],
                    _ => [u, v, 0.0],
                };
                let at = [0, 1, 2].map(|k| middle[k] + along[k] * size[k]);
                e += f64::from(lit(&baked, AMBIENT, at, n)[0]);
            }
        }
        sum += e / f64::from(steps * steps) * a;
        area += a;
    }
    let (mean, want) = (sum / area, 4.0 / (80.0 * 0.3));
    assert!((mean - want).abs() < 0.1 * want, "{mean} against {want}");
}

/// A street canyon `w` wide between black walls `h` high, long along z, under a sky of 1
/// everywhere: the middle of its floor sees the strip of sky over it, whose form factor is
/// the sine of its half-angle, (w / 2) / sqrt(h^2 + (w / 2)^2), not more for the street
/// being open along its length.
#[test]
fn a_street_canyon_floor_sees_the_sky_its_form_factor_gives() {
    for (w, h) in [(2.0f32, 2.0f32), (2.0, 4.0), (4.0, 2.0), (10.0, 15.0)] {
        let mut scene = Scene { ambient: [1.0; 3], ..Scene::default() };
        scene.surfaces = vec![Surface::default()];
        let (x, l) = (w / 2.0, 200.0);
        quad(&mut scene, [[-x, 0.0, -l], [-x, h, -l], [-x, h, l], [-x, 0.0, l]], 0);
        quad(&mut scene, [[x, 0.0, -l], [x, 0.0, l], [x, h, l], [x, h, -l]], 0);
        quad(&mut scene, [[-x, -0.01, -l], [-x, -0.01, l], [x, -0.01, l], [x, -0.01, -l]], 0);
        let s = w / 8.0;
        let baked = bake(&scene, &grid([-x, 0.0, -s], [x, h, s], s, 1024, 1), 4).unwrap();
        let (_, share) = baked.light([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let want = x / (h * h + x * x).sqrt();
        assert!((share - want).abs() < 0.1 * want, "{w} by {h}: {share} against {want}");
    }
}

/// Each bounce adds light and less than the one before: a grey canyon under a sky of 1,
/// its floor lit by the sky it sees and by what the walls give back of theirs. (The
/// first pass once took the surfaces its rays met as seeing the whole sky, which a
/// second bounce then took back: three bounces were darker than two.)
#[test]
fn each_bounce_adds_less_than_the_one_before() {
    let mut scene = Scene { ambient: [1.0; 3], ..Scene::default() };
    scene.surfaces = vec![Surface { albedo: [0.5; 3], ..Surface::default() }];
    let (x, h, l) = (1.0f32, 2.0f32, 200.0f32);
    quad(&mut scene, [[-x, 0.0, -l], [-x, h, -l], [-x, h, l], [-x, 0.0, l]], 0);
    quad(&mut scene, [[x, 0.0, -l], [x, 0.0, l], [x, h, l], [x, h, -l]], 0);
    quad(&mut scene, [[-x, -0.01, -l], [-x, -0.01, l], [x, -0.01, l], [x, -0.01, -l]], 0);
    let floor: Vec<f32> = (1..=4)
        .map(|bounces| {
            let baked = bake(&scene, &grid([-x, 0.0, -0.5], [x, h, 0.5], 0.25, 512, bounces), 4).unwrap();
            lit(&baked, [1.0; 3], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0])[0]
        })
        .collect();
    let added: Vec<f32> = floor.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(added.iter().all(|a| *a >= 0.0), "{floor:?}");
    assert!(added.windows(2).all(|a| a[1] <= a[0]), "{floor:?}");
}
