//! 2D lights: a lit quad's every pixel is `lit2d`'s arithmetic on the CPU, byte for byte,
//! smoothly and at a pixel-perfect game's frame pixels, a shadowed light's maps read as the
//! CPU reads them, a normal map read beside its picture, mirrored and turned, as the CPU
//! reads it; an unlit quad beside it is drawn as ever.

use frost_gfx::graph::Graph;
use frost_gfx::lit2d::shadows::{self, Edge, Map};
use frost_gfx::lit2d::{self, cone, normals, Kind, Light2d};
use frost_gfx::{Filter, Pixels, Target, Texels};

use super::*;

const SIZE: (u32, u32) = (64, 40);
/// The frame seen y up, as a game sees it.
const UP: Camera = Camera { left: 0.0, right: 64.0, bottom: 0.0, top: 40.0 };

/// A picture of 16 by 10 whose every texel differs.
fn picture() -> Vec<u8> {
    (0..16 * 10u32)
        .flat_map(|i| [(i * 37 % 256) as u8, (i * 91 % 256) as u8, (255 - i % 200) as u8, 255])
        .collect()
}

fn lights() -> Vec<Light2d> {
    let (s, c) = 200f64.to_radians().sin_cos();
    vec![
        Light2d {
            at: [20.0, 25.0],
            reach: 30.0,
            kind: Kind::Point,
            color: [6000, 4096, 2000],
            cone: [0; 4],
            shadow: 2,
            height: 300,
        },
        Light2d {
            at: [50.0, 30.0],
            reach: 45.0,
            kind: Kind::Spot,
            color: [3000, 3000, 8000],
            cone: cone([c, s], 15f64.to_radians().cos(), 35f64.to_radians().cos()),
            shadow: 0,
            height: 120,
        },
        Light2d {
            at: [0.0; 2],
            reach: 0.0,
            kind: Kind::Ambient,
            color: [600, 700, 900],
            cone: [0; 4],
            shadow: 0,
            height: 0,
        },
    ]
}

/// A box `half` 16ths each way about `c` (16ths of the frame's units), anticlockwise.
fn square(c: [i32; 2], half: [i32; 2]) -> Vec<Edge> {
    let corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(|[x, y]| [c[0] + x * half[0], c[1] + y * half[1]]);
    (0..4).map(|i| [corners[i][0], corners[i][1], corners[(i + 1) % 4][0], corners[(i + 1) % 4][1]]).collect()
}

/// The maps' rows: one the lights do not name, then the point light's, made among two boxes
/// (the frame's units are the world's here): one beside it and one it is inside the reach of.
fn maps() -> &'static [Map] {
    static MADE: std::sync::OnceLock<Vec<Map>> = std::sync::OnceLock::new();
    MADE.get_or_init(made)
}

fn made() -> Vec<Map> {
    let mut edges = square([30 * 16, 22 * 16], [3 * 16, 5 * 16]);
    edges.extend(square([12 * 16, 30 * 16], [2 * 16, 2 * 16]));
    vec![shadows::map([0, 0], 100, &edges), shadows::map([20 * 16, 25 * 16], 30 * 16, &edges)]
}

/// The picture's normal map: every texel another normal, some facing away, one of no length.
fn normal_map() -> Vec<u8> {
    (0..16 * 10u32)
        .flat_map(|i| [(i * 53 % 256) as u8, (i * 29 % 256) as u8, (128 + i * 7 % 128) as u8, 255])
        .chain([128, 128, 128, 255])
        .skip(4)
        .collect()
}

/// Draws the picture over the whole frame, lit by `lights` with `word` and with its normal
/// map by the quad's `normal` word (0: none), and a flat unlit square over its corner;
/// `pixel` as a pixel-perfect game's world, frame pixels `scale` target pixels each.
fn draw(gfx: &mut Gfx, target: &Target, word: u32, pixel: bool, normal: u32) -> Vec<u8> {
    let (colour, normals) = (picture(), normal_map());
    let at =
        |levels| Pixels { width: 16, height: 10, levels, texels: Texels::Rgba8, filter: Filter::Nearest };
    let images = match normal {
        0 => vec![gfx.image(16, 10, &colour, Filter::Nearest).unwrap()],
        _ => Vec::from(gfx.paired(&[[at(&[&colour]), at(&[&normals])]]).unwrap().remove(0)),
    };
    let mut lit = Quad {
        image: Some(0),
        lights: Some(word),
        normal,
        ..quad(32.0, 20.0, 64.0, 40.0, Color::rgb(0xffffff))
    };
    let mut plain = quad(4.0, 36.0, 8.0, 8.0, RED);
    if pixel {
        (lit.pixel, plain.pixel) = (true, true);
    }
    let quads = [lit, plain];
    let lights = lights();
    let maps = maps();
    let batch = Batch { lights: (&lights, maps), ..Batch::new(BACKGROUND, UP, &quads) };
    gfx.render(target, &batch, &images[..1], &[]);
    gfx.read(target).unwrap()
}

/// What `lit2d` says of the target's pixel `x`, `y`, the target `scale` times the frame.
fn worked_out(x: u32, y: u32, (word, normal): (u32, u32), scale: u32, pixel: bool) -> [u8; 4] {
    if x < 8 * scale && y < 8 * scale {
        return bytes(RED);
    }
    let size = (SIZE.0 * scale, SIZE.1 * scale);
    let rows: Vec<_> = lights().iter().map(|light| lit2d::rows(light, UP, size)).collect();
    // The frame pixel's middle, y up, in a pixel-perfect game; else the target pixel's, y down.
    let (fx, fy) = (x / scale, SIZE.1 - 1 - y / scale);
    let p = if pixel { [fx as i32 * 8 + 4, fy as i32 * 8 + 4] } else { [x as i32 * 8 + 4, y as i32 * 8 + 4] };
    let (tx, ty) = (x / (4 * scale), y / (4 * scale));
    let at = ((ty * 16 + tx) * 4) as usize;
    let texel: [u8; 4] = picture()[at..at + 4].try_into().unwrap();
    let facing = (normal != 0).then(|| normals::normal([0, 1, 2].map(|c| normal_map()[at + c]), normal));
    let sum = normals::sum(&rows, p, word, pixel, maps(), facing);
    lit2d::shade(texel, [255; 4], sum)
}

fn every_pixel_is_worked_out(gfx: &mut Gfx, scale: u32, pixel: bool) {
    let target = gfx.target(SIZE.0 * scale, SIZE.1 * scale).unwrap();
    let words = [0b111, 0b001, 0b010, 0b100, 0].map(|word| (word, 0));
    // With the normal map: as it is, mirrored each way and turned by a quarter and by an eighth.
    let normal = [
        normals::word([63, 0], [false, false]),
        normals::word([0, 63], [true, false]),
        normals::word([45, -45], [false, true]),
        normals::word([-63, 0], [true, true]),
    ];
    let normal = [0b111, 0b001, 0b010, 0b111].into_iter().zip(normal);
    for (word, normal) in words.into_iter().chain(normal) {
        let rgba = draw(gfx, &target, word, pixel, normal);
        for y in 0..SIZE.1 * scale {
            for x in 0..SIZE.0 * scale {
                let expected = worked_out(x, y, (word, normal), scale, pixel);
                assert_eq!(
                    super::pixel(&rgba, SIZE.0 * scale, x, y),
                    expected,
                    "pixel {x},{y} of word {word:03b}, normal word {normal:x}"
                );
            }
        }
    }
}

/// The normal map lights the picture otherwise than it is lit flat, by its mirrors and turns.
#[test]
fn a_normal_map_turns_what_each_light_gives() {
    let rows: Vec<_> = lights().iter().map(|light| lit2d::rows(light, UP, SIZE)).collect();
    let mut seen = std::collections::BTreeSet::new();
    for normal in [normals::word([63, 0], [false, false]), normals::word([0, 63], [true, false])] {
        let lit: Vec<_> = (0..SIZE.0 as i32 * SIZE.1 as i32)
            .map(|i| {
                let (x, y) = (i % SIZE.0 as i32, i / SIZE.0 as i32);
                let at = (((y as u32 / 4) * 16 + x as u32 / 4) * 4) as usize;
                let facing = normals::normal([0, 1, 2].map(|c| normal_map()[at + c]), normal);
                normals::sum(&rows, [x * 8 + 4, y * 8 + 4], 0b111, false, maps(), Some(facing))
            })
            .collect();
        seen.insert(lit);
    }
    let flat: Vec<_> = (0..SIZE.0 as i32 * SIZE.1 as i32)
        .map(|i| {
            lit2d::sum(&rows, [i % SIZE.0 as i32 * 8 + 4, i / SIZE.0 as i32 * 8 + 4], 0b111, false, maps())
        })
        .collect();
    assert_eq!(seen.len(), 2, "a mirror and a turn change the light");
    assert!(!seen.contains(&flat), "and a normal map changes it from flat");
}

#[test]
fn a_lit_quad_is_every_pixel_of_the_lights_worked_out_on_the_cpu() {
    let Some(mut gfx) = gfx("a_lit_quad_is_every_pixel_of_the_lights_worked_out_on_the_cpu") else {
        return;
    };
    gfx.use_graph(&Graph::implicit().lit()).unwrap();
    // The point light's shadows darken some of what it lights, and not all of it.
    let rows: Vec<_> = lights().iter().map(|light| lit2d::rows(light, UP, SIZE)).collect();
    let pixels = (0..SIZE.1 as i32).flat_map(|y| (0..SIZE.0 as i32).map(move |x| [x * 8 + 4, y * 8 + 4]));
    let shadowed = pixels
        .filter(|p| lit2d::sum(&rows, *p, 1, false, maps()) != lit2d::sum(&rows, *p, 1, false, &[]))
        .count();
    assert!(shadowed > 50 && shadowed < 1500, "{shadowed} pixels shadowed");
    every_pixel_is_worked_out(&mut gfx, 1, false);
    every_pixel_is_worked_out(&mut gfx, 3, false);
}

#[test]
fn a_pixel_perfect_game_is_lit_at_its_frame_pixels() {
    let Some(mut gfx) = gfx("a_pixel_perfect_game_is_lit_at_its_frame_pixels") else {
        return;
    };
    let mut graph = Graph::implicit().lit();
    graph.raster.pixel = true;
    gfx.use_graph(&graph).unwrap();
    every_pixel_is_worked_out(&mut gfx, 1, true);
    every_pixel_is_worked_out(&mut gfx, 4, true);
}

#[test]
fn a_graph_that_is_not_lit_draws_as_it_did() {
    let Some(mut gfx) = gfx("a_graph_that_is_not_lit_draws_as_it_did") else {
        return;
    };
    // No quad lit and no lights: the frame of a game with none, through a lit graph too.
    let target = gfx.target(SIZE.0, SIZE.1).unwrap();
    let quads = [quad(20.0, 20.0, 10.0, 10.0, SAND), quad(40.0, 10.0, 10.0, 10.0, RED)];
    let camera = Camera::pixels(SIZE.0 as f32, SIZE.1 as f32);
    let mut frames = Vec::new();
    for graph in [Graph::implicit(), Graph::implicit().lit()] {
        gfx.use_graph(&graph).unwrap();
        gfx.render(&target, &Batch::new(BACKGROUND, camera, &quads), &[], &[]);
        frames.push(gfx.read(&target).unwrap());
    }
    assert_eq!(pixels(&frames[0]), pixels(&frames[1]));
}
