//! Shelves (`src/shelf.rs`): pictures of one size are layers of one texture, so quads
//! whose pictures alternate are one draw call; a picture of another size is another shelf,
//! and short runs of up to eight shelves are merged into one draw (`batch::mix`) unless a
//! quad is large; a class whose shelf is full gets another twice as large as pictures come
//! in one at a time, and past the device's most layers a second shelf takes the rest. Each
//! quad shows its own picture throughout.

use super::*;
use frost_gfx::{Pixels, Texels};

/// A picture `side` square of one colour, the colour from `n`.
fn colour(n: u32) -> [u8; 4] {
    [(n * 37 % 251) as u8, (n * 101 % 241) as u8, (n * 7 % 239) as u8, 255]
}

/// `pictures` put on the device together, each a square of `side` in its own colour.
fn put(gfx: &Gfx, side: u32, colours: std::ops::Range<u32>) -> Vec<frost_gfx::Image> {
    put_levels(gfx, side, colours, false)
}

/// [`put`], with a second level (black) when `levelled`.
fn put_levels(gfx: &Gfx, side: u32, colours: std::ops::Range<u32>, levelled: bool) -> Vec<frost_gfx::Image> {
    let pixels: Vec<Vec<u8>> = colours.map(|n| colour(n).repeat((side * side) as usize)).collect();
    let black = vec![0; ((side / 2).max(1) * (side / 2).max(1) * 4) as usize];
    let levels: Vec<Vec<&[u8]>> = pixels
        .iter()
        .map(|pixels| if levelled { vec![pixels.as_slice(), &black] } else { vec![pixels.as_slice()] })
        .collect();
    let given: Vec<Pixels<'_>> = levels
        .iter()
        .map(|levels| Pixels {
            width: side,
            height: side,
            levels,
            texels: Texels::Rgba8,
            filter: Filter::Nearest,
        })
        .collect();
    gfx.images(&given).unwrap()
}

/// Draws one 2-pixel quad of each of `images` in a row of a target, in `order`, and reads
/// each quad's middle; with the draw calls of the frame.
fn draw(gfx: &mut Gfx, images: &[frost_gfx::Image], order: &[u32]) -> (Vec<[u8; 4]>, u32) {
    let width = order.len() as u32 * 2;
    let target = gfx.target(width, 2).unwrap();
    let quads: Vec<Quad> = order
        .iter()
        .enumerate()
        .map(|(at, image)| Quad {
            image: Some(*image),
            ..quad(at as f32 * 2.0 + 1.0, 1.0, 2.0, 2.0, Color::rgb(0xffffff))
        })
        .collect();
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(width as f32, 2.0), &quads), images, &[]);
    let rgba = gfx.read(&target).unwrap();
    let seen = (0..order.len() as u32).map(|at| pixel(&rgba, width, at * 2, 1)).collect();
    (seen, gfx.pass_draws().iter().sum())
}

#[test]
fn pictures_of_one_size_alternating_are_one_draw_and_of_two_sizes_two_shelves() {
    let Some(mut gfx) = gfx("pictures_of_one_size_alternating_are_one_draw_and_of_two_sizes_two_shelves")
    else {
        return;
    };
    let mut images = put(&gfx, 4, 0..3);
    images.extend(put(&gfx, 6, 3..5));
    // Three of 4 by 4 taken round in turn: one shelf, one draw.
    let (seen, draws) = draw(&mut gfx, &images, &[0, 1, 2, 0, 1, 2, 2, 1, 0]);
    assert_eq!(seen, [0, 1, 2, 0, 1, 2, 2, 1, 0].map(colour));
    assert_eq!(draws, 1, "one shelf is one draw");
    // The two sizes interleaved: the two shelves bound together, one draw (a draw at each
    // change of shelf before).
    let order = [0, 3, 1, 4, 2, 3, 0];
    let (seen, draws) = draw(&mut gfx, &images, &order);
    assert_eq!(seen, order.map(colour));
    assert_eq!(draws, 1);
    let (seen, draws) = draw(&mut gfx, &images, &[0, 2, 1, 3, 4, 3]);
    assert_eq!(seen, [0, 2, 1, 3, 4, 3].map(colour));
    assert_eq!(draws, 1, "each size's pictures together, both short: one draw");
}

#[test]
fn a_full_shelf_is_followed_by_one_twice_as_large_and_lets_go_of_none() {
    let Some(mut gfx) = gfx("a_full_shelf_is_followed_by_one_twice_as_large_and_lets_go_of_none") else {
        return;
    };
    // 16 by 16 is 1 KiB a layer: shelves of 1, 2, 4, 8, 16 and 32 layers, the most a class
    // arriving one at a time takes (`shelf.rs`), each quad a draw only where shelves change.
    let images: Vec<_> = (0..63).flat_map(|n| put(&gfx, 16, n..n + 1)).collect();
    let order: Vec<u32> = (0..63).rev().collect();
    let (seen, draws) = draw(&mut gfx, &images, &order);
    assert_eq!(seen, order.iter().map(|n| colour(*n)).collect::<Vec<_>>());
    // Shelves of 32, 16, 8, 4, 2 and 1: the 32 drawn alone (more than `MERGED_MOST`), the
    // other five merged; six draws before.
    assert_eq!(draws, 2, "six shelves for 63 pictures that came one at a time");
    // A layer let go of is taken by the next picture, and the rest stay as they were.
    let mut images = images;
    images[5] = put(&gfx, 16, 99..100).remove(0);
    let (seen, _) = draw(&mut gfx, &images, &[4, 5, 6]);
    assert_eq!(seen, [colour(4), colour(99), colour(6)]);
}

#[test]
fn past_the_devices_most_layers_a_second_shelf_takes_the_rest() {
    let Some(mut gfx) = gfx("past_the_devices_most_layers_a_second_shelf_takes_the_rest") else {
        return;
    };
    // The defaults' most layers are 256 (WebGL2's least too): 300 of one size need two.
    let images = put(&gfx, 1, 0..300);
    let order: Vec<u32> = (0..300).collect();
    let (seen, draws) = draw(&mut gfx, &images, &order);
    assert_eq!(seen, order.iter().map(|n| colour(*n)).collect::<Vec<_>>());
    assert_eq!(draws, 2, "two shelves, never a failure");
}

#[test]
fn nine_sizes_taken_round_in_turn_are_two_draws_a_round() {
    let Some(mut gfx) = gfx("nine_sizes_taken_round_in_turn_are_two_draws_a_round") else {
        return;
    };
    // Nine sizes, one more than a draw binds: the first eight are one set, the ninth
    // another, so each round is the eight's draw and the ninth's (nine a round before).
    let images: Vec<_> = (0..9).flat_map(|n| put(&gfx, 2 + n, n..n + 1)).collect();
    let order: Vec<u32> = (0..3).flat_map(|_| 0..9).collect();
    let (seen, draws) = draw(&mut gfx, &images, &order);
    assert_eq!(seen, order.iter().map(|n| colour(*n)).collect::<Vec<_>>());
    assert_eq!(draws, 6, "three rounds of nine sizes");
}

#[test]
fn a_size_with_levels_is_never_bound_with_another_and_breaks_no_order() {
    let Some(mut gfx) = gfx("a_size_with_levels_is_never_bound_with_another_and_breaks_no_order") else {
        return;
    };
    // 0 and 2 have one level, 1 has two (its second black): it is drawn alone, as ever,
    // and the two around it are drawn together only where they follow each other.
    let mut images = put(&gfx, 4, 0..1);
    images.extend(put_levels(&gfx, 2, 1..2, true));
    images.extend(put(&gfx, 6, 2..3));
    let (seen, draws) = draw(&mut gfx, &images, &[0, 1, 2, 0, 1, 2]);
    assert_eq!(seen, [0, 1, 2, 0, 1, 2].map(colour));
    assert_eq!(draws, 5, "only the 2 and the 0 that follow each other are drawn together");
    let (seen, draws) = draw(&mut gfx, &images, &[0, 2, 0, 2, 1, 1]);
    assert_eq!(seen, [0, 2, 0, 2, 1, 1].map(colour));
    assert_eq!(draws, 2, "the two of one level together, the one with levels alone");
}

#[test]
fn a_large_quad_is_drawn_alone_and_the_small_ones_round_it_together() {
    let Some(mut gfx) = gfx("a_large_quad_is_drawn_alone_and_the_small_ones_round_it_together") else {
        return;
    };
    let mut images = put(&gfx, 4, 0..1);
    images.extend(put(&gfx, 6, 1..2));
    // A target of 200 by 100: small quads of 2 by 2 and one of 100 by 100 (10,000 pixels,
    // over `BIG_PIXELS`), each read at its middle.
    let target = gfx.target(200, 100).unwrap();
    let small = |x: f32, image| Quad { image: Some(image), ..quad(x, 1.0, 2.0, 2.0, Color::rgb(0xffffff)) };
    let quads = [
        small(1.0, 0),
        small(3.0, 1),
        Quad { image: Some(0), ..quad(150.0, 50.0, 100.0, 100.0, Color::rgb(0xffffff)) },
        small(5.0, 1),
        small(7.0, 0),
    ];
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(200.0, 100.0), &quads), &images, &[]);
    let rgba = gfx.read(&target).unwrap();
    let seen = [1, 3, 150, 5, 7].map(|x| pixel(&rgba, 200, x, if x == 150 { 50 } else { 1 }));
    assert_eq!(seen, [0, 1, 0, 1, 0].map(colour));
    assert_eq!(gfx.pass_draws().iter().sum::<u32>(), 3, "two small, the large alone, two small");
}
