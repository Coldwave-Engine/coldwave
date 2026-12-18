//! What a few bytes may ask of the cook, held to a bound: each a small file that once asked
//! for gigabytes or hours, and now cooks or is refused at once.

use super::write::{fill, Cel, Frame, Layer, Pixels, Slice, Sprite, Tag};
use super::*;

/// Frames of no cel.
fn frames(count: usize) -> Vec<Frame> {
    vec![Frame { duration: 100, cels: Vec::new() }; count]
}

#[test]
fn many_frames_of_a_large_canvas_are_refused_before_they_are_made() {
    // 9 empty frames of 4,096 by 4,096 are 151 million pixels: some 300 bytes once asked
    // for 600 MB, and 4,096 such frames (64 KB) for 256 GB.
    let sprite = Sprite { frames: frames(9), ..Sprite::new(4096, 4096) };
    let error = cooked(&sprite.bytes()).unwrap_err();
    assert!(error.starts_with("its frames and slices are 150994944 pixels"), "{error}");
    // A slice of 8,192 by 8,192 is a picture of 256 MB: a few of them are refused.
    let mut sprite = Sprite { frames: frames(1), ..Sprite::new(16, 16) };
    let big = |name: &str| Slice { name: name.to_owned(), keys: vec![(0, [0, 0, 8192, 8192], None, None)] };
    sprite.slices = vec![big("a"), big("b")];
    assert!(cooked(&sprite.bytes()).unwrap_err().contains("its frames and slices are 134217984 pixels"));
}

#[test]
fn a_large_cel_linked_into_every_frame_draws_only_what_is_on_the_canvas() {
    // A cel of 8,192 by 2,048 on a canvas of 1 by 2,048, linked into 255 more frames (27
    // KB): each of its rows was walked whole in every frame (4 billion pixels, 3.4 s in a
    // test build; 4,096 frames of 256 such layers would be hours), and now only the
    // column on the canvas is.
    let mut sprite = Sprite { depth: 8, palette: vec![[0, 0, 0, 0], [9, 8, 7, 255]], ..Sprite::new(1, 2048) };
    sprite.layers = vec![Layer::new("large")];
    let first = Cel::new(0, 0, 0, Pixels::Compressed { w: 8192, h: 2048, bytes: vec![1; 8192 * 2048] });
    sprite.frames = vec![Frame { duration: 100, cels: vec![first] }];
    for _ in 0..255 {
        sprite.frames.push(Frame { duration: 100, cels: vec![Cel::new(0, 0, 0, Pixels::Linked(0))] });
    }
    let made = cooked(&sprite.bytes()).unwrap();
    assert_eq!(super::tests::canvas_of(&made, "255"), [9, 8, 7, 255].repeat(2048));
    // Where the canvas is large too, the pixels drawn in all are bounded: 11 layers of
    // 1,024 by 1,024 drawn in 100 frames are more than a billion, refused before any is.
    let mut sprite = Sprite { frames: Vec::new(), layers: Vec::new(), ..sprite };
    sprite.width = 1024;
    sprite.height = 1024;
    let whole =
        |layer| Cel::new(layer, 0, 0, Pixels::Compressed { w: 1024, h: 1024, bytes: vec![1; 1024 * 1024] });
    sprite.layers = (0..11).map(|at| Layer::new(&format!("layer {at}"))).collect();
    sprite.frames = vec![Frame { duration: 100, cels: (0..11).map(whole).collect() }];
    for _ in 1..100 {
        let links = (0..11).map(|layer| Cel::new(layer, 0, 0, Pixels::Linked(0))).collect();
        sprite.frames.push(Frame { duration: 100, cels: links });
    }
    let error = cooked(&sprite.bytes()).unwrap_err();
    assert!(error.contains("draw more than 1073741824 pixels of cels"), "{error}");
}

#[test]
fn a_chain_of_links_is_followed_once() {
    // Each frame's cel links to the frame before: frame N followed N links (4,096 frames of
    // 16 such layers, 1.6 MB, took 2.4 s in a test build; 256 layers would take minutes).
    // Now each link is read as a link to the cel it shows (18 ms).
    let mut sprite = Sprite::new(2, 1);
    sprite.layers = vec![Layer::new("only")];
    let first = Cel::new(0, 1, 0, Pixels::Raw { w: 1, h: 1, bytes: vec![1, 2, 3, 255] });
    sprite.frames = vec![Frame { duration: 100, cels: vec![first] }];
    for at in 0..1000u16 {
        sprite.frames.push(Frame { duration: 100, cels: vec![Cel::new(0, 1, 0, Pixels::Linked(at))] });
    }
    let file = read::read(&sprite.bytes()).unwrap();
    assert!(file.frames.iter().skip(1).all(|frame| frame.cels[0].pixels == read::Pixels::Linked(0)));
    let made = cooked(&sprite.bytes()).unwrap();
    assert_eq!(super::tests::canvas_of(&made, "1000"), [0, 0, 0, 0, 1, 2, 3, 255]);
    assert_eq!(made.atlas.frames[1000].x, made.atlas.frames[0].x, "the same pixels, packed once");
}

#[test]
fn a_tag_repeated_past_what_a_clip_holds_is_refused_before_it_is_laid_out() {
    // 4,096 frames played 65,535 times: 268 million frames, laid out before they were
    // counted (a gigabyte, 1.7 s; a file of many such tags, as long again for each).
    let mut sprite = Sprite { frames: frames(4096), ..Sprite::new(1, 1) };
    sprite.tags = vec![Tag { name: "long".to_owned(), from: 0, to: 4095, direction: 0, repeat: 65535 }];
    let error = cooked(&sprite.bytes()).unwrap_err();
    assert!(error.contains("its tag \"long\" shows 268431360 frames as a clip"), "{error}");
}

#[test]
fn frames_that_differ_in_one_pixel_are_told_apart_by_a_hash() {
    // 4,096 frames of 32 by 32 that differ only in their last pixel: each new one was
    // compared with every one before, byte by byte to its end (34 GB read, 2.7 s in a test
    // build; larger frames, longer). Now by a hash first (77 ms).
    let mut sprite = Sprite::new(32, 32);
    sprite.layers = vec![Layer::new("ground"), Layer::new("dot")];
    for number in 0..4096u32 {
        let ground = match number {
            0 => Pixels::Compressed { w: 32, h: 32, bytes: fill(32, 32, [50, 60, 70, 255]) },
            _ => Pixels::Linked(0),
        };
        let [r, g, ..] = number.to_le_bytes();
        let dot = Pixels::Raw { w: 1, h: 1, bytes: vec![r, g, 0, 255] };
        sprite
            .frames
            .push(Frame { duration: 100, cels: vec![Cel::new(0, 0, 0, ground), Cel::new(1, 31, 31, dot)] });
    }
    let made = cooked(&sprite.bytes()).unwrap();
    assert_eq!(made.atlas.frames.len(), 4096);
    let places: std::collections::HashSet<_> =
        made.atlas.frames.iter().map(|frame| (frame.page, frame.x, frame.y)).collect();
    assert_eq!(places.len(), 4096, "no two packed as one");
}
