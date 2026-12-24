//! One frame's draws give one picture, drawn again: on a mesh made to tell. A tree
//! of drooping ribbons, each a strip of small triangles that share corners, hundreds over
//! one another, painted with a small picture that is another colour at every level; seen
//! small, so that each pixel reads the picture between two of its levels, which the card
//! chooses by how far apart neighbouring pixels read it. On an Apple card a fragment
//! function that can discard a pixel answered that differently from frame to frame at
//! the edges of the ribbons, 140 to 195 pixels of this tree; so a part with no mask is
//! drawn by a module that has no discard in it (`run/masks.rs`).
use super::*;
use frost_gfx::{graph::Graph, Image, MeshData, MeshDraw, Paint, View3};

/// Numbers that are the same every run: a multiply and an add, the top bits given.
struct Chance(u64);
impl Chance {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }
}

/// A picture 64 pixels a side of squares of 16, 4 and 2 pixels, each a colour of its own,
/// added up: no two of its levels are one colour anywhere. With every smaller level.
fn squares(gfx: &Gfx) -> Image {
    let (side, mut chance) = (64usize, Chance(9));
    let mut level = vec![0u8; side * side * 4];
    for size in [16, 4, 2] {
        let cells = side / size;
        let colours: Vec<[u8; 3]> =
            (0..cells * cells).map(|_| std::array::from_fn(|_| (chance.next() * 85.0) as u8)).collect();
        for (at, pixel) in level.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let colour = colours[(at / side / size) * cells + (at % side) / size];
            *pixel = [pixel[0] + colour[0], pixel[1] + colour[1], pixel[2] + colour[2], 255];
        }
    }
    let mut levels = vec![level];
    let mut side = side;
    while side > 1 {
        let (from, half) = (levels.last().unwrap(), side / 2);
        let mut next = vec![0u8; half * half * 4];
        for (at, pixel) in next.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (at % half * 2, at / half * 2);
            for (channel, value) in pixel.iter_mut().enumerate() {
                let of = |x: usize, y: usize| u32::from(from[(y * side + x) * 4 + channel]);
                *value = ((of(x, y) + of(x + 1, y) + of(x, y + 1) + of(x + 1, y + 1) + 2) / 4) as u8;
            }
        }
        levels.push(next);
        side = half;
    }
    let levels: Vec<&[u8]> = levels.iter().map(Vec::as_slice).collect();
    gfx.texture(64, 64, &levels, Filter::Linear).unwrap()
}

/// 400 ribbons that arc out of a crown and droop, each 12 quads that share their corners,
/// narrowing to its tip and turned a little along its length: 9,600 triangles.
fn ribbons() -> MeshData {
    let (mut chance, mut data) = (Chance(5), MeshData::default());
    for _ in 0..400 {
        let turn = chance.between(0.0, std::f32::consts::TAU);
        let (near, top, long) =
            (chance.between(0.1, 0.5), chance.between(4.0, 6.0), chance.between(2.0, 4.5));
        let (wide, twist) = (chance.between(0.05, 0.16), chance.between(-1.0, 1.0));
        let (u, v) = (chance.between(0.0, 0.9), chance.between(0.0, 0.6));
        let (du, dv) = (chance.between(0.02, 0.08), chance.between(0.1, 0.4));
        let (out, base) = ([turn.cos(), turn.sin()], data.positions.len() as u32);
        for k in 0..=12u32 {
            let t = k as f32 / 12.0;
            let far = near + 3.0 * (t * 2.2).min(1.57).sin();
            let y = top + 1.2 * (t * 3.0).sin() - long * t * t * 1.6;
            let side = turn + twist * t * 0.6;
            let half = wide * (1.0 - 0.8 * t);
            for (sign, u) in [(-1.0, u), (1.0, u + du)] {
                let (x, z) =
                    (out[0] * far - side.sin() * half * sign, out[1] * far + side.cos() * half * sign);
                data.positions.push([x, y, z]);
                data.normals.push([out[0], 0.0, out[1]]);
                data.colors.push([255; 4]);
                data.uvs.push([u, v + dv * t]);
            }
            if k < 12 {
                let b = base + 2 * k;
                data.indices.extend([b, b + 1, b + 3, b, b + 3, b + 2]);
            }
        }
    }
    data
}

/// Draws two of the tree six times with `samples` a pixel, masked at `cutoff` (0: no mask),
/// and gives the most pixels a drawing differs from the first in. None where the device
/// cannot draw with that many samples.
fn most_differing(gfx: &mut Gfx, samples: u32, cutoff: f32) -> Option<usize> {
    let mut graph = Graph::implicit_3d();
    graph.raster.samples = samples;
    gfx.use_graph(&graph).ok()?;
    let picture = squares(gfx);
    let glow_factor = [0., 0., 0., cutoff];
    let paint = Paint { base: Some(&picture), double_sided: true, glow_factor, ..Paint::default() };
    let meshes = [gfx.mesh(&ribbons(), &paint).unwrap()];
    // Two trees, small in a frame of 1280 by 720: a unit is 28 pixels, and the one behind
    // is smaller. Depth is 1 at the eye, as the engine has it.
    let tree = |x: f32, y: f32, size: f32, deep: f32| MeshDraw {
        mesh: 0,
        rows: [[size / 22.8, 0., 0., x], [0., size / 12.8, 0., y], [0., 0., 0.02, deep]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.; 4],
        look: MeshDraw::MODEL_S,
        emission: [0.; 4],
        tile: None,
        skin: 0,
        dither: 0.0,
        outline: frost_gfx::MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
        impostors: false,
    };
    let draws = [tree(-0.25, -0.3, 1.0, 0.6), tree(0.2, -0.2, 0.75, 0.4)];
    let clip = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
    let view = View3 { clip, ambient: [1.0; 3], ..View3::default() };
    let batch = Batch { meshes: &draws, view, ..Batch::new(BACKGROUND, Camera::pixels(1280., 720.), &[]) };
    let target = gfx.target(1280, 720).unwrap();
    let mut drawn = || {
        gfx.render(&target, &batch, &[], &meshes);
        gfx.read(&target).unwrap()
    };
    let first = drawn();
    // The trees are there, in the picture's colours: many colours, over tens of thousands of pixels.
    let leaves = pixels(&first).iter().filter(|pixel| **pixel != bytes(BACKGROUND));
    let colours: std::collections::BTreeSet<[u8; 4]> = leaves.clone().copied().collect();
    assert!(leaves.count() > 20_000 && colours.len() > 1_000, "{} colours", colours.len());
    let differing = |now: Vec<u8>| pixels(&first).iter().zip(pixels(&now)).filter(|(a, b)| a != b).count();
    (1..6).map(|_| differing(drawn())).max()
}

#[test]
fn a_tree_of_ribbons_is_one_picture_every_time_it_is_drawn() {
    let Some(mut gfx) = gfx("a_tree_of_ribbons_is_one_picture_every_time_it_is_drawn") else { return };
    assert_eq!(most_differing(&mut gfx, 1, 0.0), Some(0), "pixels of 921,600 differ between drawings");
    // A masked part with four samples is drawn by coverage, which discards nothing either.
    // (With one sample it is cut by a discard, and on an Apple card is as the whole part
    // was before: 91 to 137 pixels of this tree differ. Not held here.)
    let masked = most_differing(&mut gfx, 4, 0.5);
    assert!(matches!(masked, None | Some(0)), "{masked:?} pixels differ between drawings of a masked tree");
}
