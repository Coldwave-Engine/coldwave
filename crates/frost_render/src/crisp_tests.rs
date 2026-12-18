//! A style kept as distance fields drawn larger or smaller than its size: each
//! glyph whole against the font library's own picture of it at the drawn size, and kerned
//! pairs where the font puts them.

use frost_core::{Entity, Value, World};
use frost_gfx::{Camera, Color, Gfx, GfxError};

use crate::ttf::Face;
use crate::{Renderer, TextStyle};

fn fraunces() -> Vec<u8> {
    let fonts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/examples/keepfall/fonts/");
    std::fs::read(format!("{fonts}Fraunces-Text.ttf")).unwrap()
}

/// The UI 2 fixture's body style: Fraunces at 10 pixels, its fields reaching 10.
const STYLE: TextStyle = TextStyle { size: 10, field: 10, slant: 0.0, spacing: 0.0, line: 1.0 };

fn written(world: &mut World, r: &Renderer, at: (f32, f32), words: &str) -> Entity {
    let entity = world.spawn();
    for component in [r.transform, r.text, r.screen, r.font.unwrap()] {
        world.insert(entity, component).unwrap();
    }
    world.set(entity, r.transform, "x", Value::F32(at.0)).unwrap();
    world.set(entity, r.transform, "y", Value::F32(at.1)).unwrap();
    world.set(entity, r.text, "text", Value::Str(words.into())).unwrap();
    world.set(entity, r.text, "align", Value::F32(0.0)).unwrap();
    world.set(entity, r.font.unwrap(), "style", Value::Str("body".into())).unwrap();
    entity
}

/// The marks of a coverage picture `w` wide at or over half: how many 8-connected pieces
/// of more than two pixels they make.
fn pieces(cover: &[f32], w: usize) -> usize {
    let h = cover.len() / w;
    let mut seen = vec![false; cover.len()];
    let mut count = 0;
    for start in 0..cover.len() {
        if seen[start] || cover[start] < 0.5 {
            continue;
        }
        let (mut stack, mut size) = (vec![start], 0);
        seen[start] = true;
        while let Some(at) = stack.pop() {
            size += 1;
            let (x, y) = ((at % w) as i32, (at / w) as i32);
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let next = ny as usize * w + nx as usize;
                if !seen[next] && cover[next] >= 0.5 {
                    seen[next] = true;
                    stack.push(next);
                }
            }
        }
        count += usize::from(size > 2);
    }
    count
}

/// How well two coverage pictures hold each other's marks, the second moved by whole
/// pixels up to two each way to where they agree most: of the pixels either covers at
/// least three quarters, the share the other covers at least a quarter, the less of the
/// two ways. 1: nothing of either is missing from the other, half a pixel either way.
fn shared(ours: &[f32], (ow, oh): (usize, usize), theirs: &[f32], (tw, th): (usize, usize)) -> f32 {
    let at = |picture: &[f32], w: usize, h: usize, x: i32, y: i32| {
        if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
            0.0
        } else {
            picture[y as usize * w + x as usize]
        }
    };
    let mut best = 0.0f32;
    for dy in -2i32..=2 {
        for dx in -2i32..=2 {
            let (mut held, mut strong) = ([0usize; 2], [0usize; 2]);
            let (w, h) = (ow.max(tw) as i32 + 4, oh.max(th) as i32 + 4);
            for y in -2..h {
                for x in -2..w {
                    let mine = at(ours, ow, oh, x, y);
                    let yours = at(theirs, tw, th, x + dx, y + dy);
                    for (side, (a, b)) in [(mine, yours), (yours, mine)].into_iter().enumerate() {
                        if a >= 0.75 {
                            strong[side] += 1;
                            held[side] += usize::from(b >= 0.25);
                        }
                    }
                }
            }
            let share = |side: usize| held[side] as f32 / strong[side].max(1) as f32;
            best = best.max(share(0).min(share(1)));
        }
    }
    best
}

/// From three quarters of the style's size to four times it, and at a phone's sizes, each
/// glyph of the words that broke is whole: as much ink as the font library's own picture
/// of it at the drawn size (within a tenth; 15 hundredths below its size) and, from twice
/// its size, in as many pieces and the same shape (`shared`: 97 hundredths at the least).
#[test]
fn a_small_style_drawn_large_is_whole_against_the_font_s_own_picture() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => return eprintln!("SKIPPED: {error}"),
        Err(error) => panic!("{error}"),
    };
    let face = Face::open(fraunces()).unwrap();
    // 0.75 to 3 times, then 2.625 and 3.5: a 360 by 640 frame on phones of 3 and of 3.5.
    for scale in [0.75f32, 1.0, 1.5, 2.0, 3.0, 4.0, 2.625, 3.5] {
        let drawn = STYLE.size as f32 * scale;
        for letter in "40Settings45LeaveAVgk".chars() {
            let mut world = World::new();
            let mut r = Renderer::new(&mut world).unwrap();
            r.set_font("body", STYLE, vec![fraunces()]).unwrap();
            let side = (drawn * 3.0).ceil() as u32;
            let units = side as f32 / scale;
            written(&mut world, &r, (units / 3.0, units / 2.0), &letter.to_string());
            let target = gfx.target(side, side).unwrap();
            let camera = Camera { left: 0.0, right: units, bottom: 0.0, top: units };
            r.render(&world, &mut gfx, &target, Color::rgb(0), camera).unwrap();
            let rgba = gfx.read(&target).unwrap();
            let ours: Vec<f32> = rgba.as_chunks::<4>().0.iter().map(|p| f32::from(p[0]) / 255.0).collect();
            let glyph = face.glyph(letter).unwrap();
            let theirs = face.draw(drawn, glyph, 0.0);
            let reference: Vec<f32> = theirs.pixels.iter().map(|c| f32::from(*c) / 255.0).collect();
            let (ink, wanted) = (ours.iter().sum::<f32>(), reference.iter().sum::<f32>());
            let what = format!("{letter:?} drawn {drawn} pixels to the em ({scale} times)");
            // Smaller than its size a field loses a little of its thinnest strokes.
            let bound = if scale < 1.0 { 0.15 } else { 0.1 };
            assert!((ink / wanted - 1.0).abs() <= bound, "{what}: {ink} of ink against the font's {wanted}");
            let (tw, th) = (theirs.width as usize, theirs.height as usize);
            // Under 20 pixels to the em a stroke under a pixel wide is cut at half by
            // either picture as its place on the pixels falls: its pieces are compared from
            // twice the style's size, where the 4 broke.
            if scale < 2.0 {
                continue;
            }
            assert_eq!(pieces(&ours, side as usize), pieces(&reference, tw), "{what}: its pieces");
            // Our picture cut to where the mark is, to set beside the font's.
            let (mut left, mut top) = (side as usize, side as usize);
            for (at, c) in ours.iter().enumerate() {
                if *c >= 0.5 {
                    (left, top) = (left.min(at % side as usize), top.min(at / side as usize));
                }
            }
            let cut: Vec<f32> = (0..th + 4)
                .flat_map(|y| (0..tw + 4).map(move |x| (y, x)))
                .map(|(y, x)| {
                    let (x, y) = ((left + x).wrapping_sub(2), (top + y).wrapping_sub(2));
                    if x < side as usize && y < side as usize {
                        ours[y * side as usize + x]
                    } else {
                        0.0
                    }
                })
                .collect();
            let share = shared(&cut, (tw + 4, th + 4), &reference, (tw, th));
            assert!(share >= 0.97, "{what}: {share} of its marks shared with the font's");
        }
    }
}

/// A pair the font kerns is set where the font says, within a pixel of the size it is
/// drawn at, at 4 times a style of 10: "A" and "V" closer by the font's own amount.
#[test]
fn kerned_pairs_stand_where_the_font_puts_them_when_drawn_large() {
    let face = Face::open(fraunces()).unwrap();
    for pair in ["AV", "To", "LT", "Av"] {
        let mut world = World::new();
        let mut r = Renderer::new(&mut world).unwrap();
        r.set_font("body", STYLE, vec![fraunces()]).unwrap();
        let scale = 4.0;
        r.pixels = scale;
        written(&mut world, &r, (20.0, 50.0), pair);
        r.batch(&world, Camera::pixels(320.0, 180.0));
        let pair_x = [r.quads[0].x, r.quads[1].x];
        // Each letter alone, from the same pen: where its quad stands from the pen.
        let alone = pair.chars().map(|letter| {
            let mut world = World::new();
            let mut r = Renderer::new(&mut world).unwrap();
            r.set_font("body", STYLE, vec![fraunces()]).unwrap();
            r.pixels = scale;
            written(&mut world, &r, (20.0, 50.0), &letter.to_string());
            r.batch(&world, Camera::pixels(320.0, 180.0));
            r.quads[0].x
        });
        let alone: Vec<f32> = alone.collect();
        let chars: Vec<char> = pair.chars().collect();
        let (a, b) = (face.glyph(chars[0]).unwrap(), face.glyph(chars[1]).unwrap());
        let size = STYLE.size as f32;
        let wanted = face.advance(size, a) + face.kern(size, a, b);
        let pen = (pair_x[1] - alone[1]) - (pair_x[0] - alone[0]);
        // In pixels drawn: the frame's units times `scale`.
        let off = (pen - wanted) * scale;
        assert!(off.abs() <= 1.0, "{pair}: the second letter is {off} pixels from where the font sets it");
        assert!(face.kern(size, a, b) < -0.1, "{pair} is a kerned pair of this font");
    }
}
