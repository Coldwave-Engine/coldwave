use super::write::{fill, Cel, Frame, Layer, Pixels, Slice, Sprite, Tag};
use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// A figure of 16 by 16 on two layers over three frames: a body that moves, a hat that is
/// raw in the first, compressed in the second and linked in the third; a walk tag and a
/// slice at its feet with a pivot, and a panel slice with a nine-slice centre.
fn figure() -> Sprite {
    let mut sprite = Sprite::new(16, 16);
    sprite.layers = vec![Layer::new("body"), Layer::new("hat")];
    let body = |x| Cel::new(0, x, 8, Pixels::Compressed { w: 4, h: 8, bytes: fill(4, 8, RED) });
    let hat = |pixels| Cel::new(1, 4, 4, pixels);
    sprite.frames = vec![
        Frame {
            duration: 100,
            cels: vec![body(4), hat(Pixels::Raw { w: 4, h: 4, bytes: fill(4, 4, BLUE) })],
        },
        Frame {
            duration: 200,
            cels: vec![body(5), hat(Pixels::Compressed { w: 4, h: 4, bytes: fill(4, 4, BLUE) })],
        },
        Frame { duration: 100, cels: vec![body(4), hat(Pixels::Linked(0))] },
    ];
    sprite.tags = vec![Tag { name: "walk".to_owned(), from: 0, to: 2, direction: 2, repeat: 0 }];
    sprite.slices = vec![
        Slice { name: "feet".to_owned(), keys: vec![(0, [0, 0, 16, 16], None, Some([8, 15]))] },
        Slice { name: "panel".to_owned(), keys: vec![(0, [4, 4, 4, 4], Some([1, 1, 2, 2]), None)] },
    ];
    sprite
}

#[test]
fn a_figure_cooks_to_frames_clips_pivots_and_borders() {
    let cooked = Cooked::from_bytes(&cook(&figure().bytes(), None).unwrap()).unwrap();
    let names: Vec<&str> = cooked.atlas.frames.iter().map(|frame| frame.name.as_str()).collect();
    assert_eq!(names, ["0", "1", "2", "feet", "panel"]);
    let [zero, one, two, feet, panel] = &cooked.atlas.frames[..] else { panic!() };
    // The third frame is the first's pixels: packed once.
    assert_eq!((zero.x, zero.y, zero.page), (two.x, two.y, two.page));
    assert_ne!((zero.x, zero.y), (one.x, one.y));
    // Trimmed to the hat and the body, keeping the canvas.
    assert_eq!((zero.source, zero.kept()), ([4, 4, 16, 16], (4, 12)));
    assert_eq!((one.source, one.kept()), ([4, 4, 16, 16], (5, 12)));
    // The feet slice gives every frame its pivot, as a point of the canvas, and itself.
    assert_eq!([zero.pivot, one.pivot, two.pivot, feet.pivot], [Some([8.0, 15.0]); 4]);
    assert_eq!(panel.pivot, None);
    assert_eq!(cooked.borders, [("panel".to_owned(), [1, 1, 1, 1])]);
    // 100, 200, 100 ms there and back: 6, 12, 6, 12 steps, a unit of 6.
    assert_eq!(cooked.clips.len(), 1);
    let walk = &cooked.clips[0];
    assert_eq!((walk.name.as_str(), walk.unit, walk.looped), ("walk", 6, true));
    assert_eq!(walk.frames, [0, 1, 1, 2, 1, 1]);
    assert_eq!(walk.fps(), 10.0);
    assert!(cooked.notes.is_empty());
    // The page holds the pixels: the hat's blue over the body's red at the top.
    let page = &cooked.atlas.pages[0].texture;
    let at = ((zero.y * page.width + zero.x) * 4) as usize;
    assert_eq!(&page.rgba[at..at + 4], &BLUE);
    // The same file cooks to the same bytes.
    assert_eq!(cook(&figure().bytes(), None), cook(&figure().bytes(), None));
}

#[test]
fn opacity_grey_and_indexed_pixels_are_flattened() {
    let mut sprite = Sprite::new(2, 1);
    sprite.layers = vec![Layer::new("under"), Layer { opacity: 128, ..Layer::new("over") }];
    sprite.frames = vec![Frame {
        duration: 100,
        cels: vec![
            Cel::new(0, 0, 0, Pixels::Raw { w: 2, h: 1, bytes: fill(2, 1, [200, 200, 200, 255]) }),
            Cel { opacity: 255, ..Cel::new(1, 0, 0, Pixels::Raw { w: 1, h: 1, bytes: vec![0, 0, 0, 255] }) },
        ],
    }];
    let page = |sprite: &Sprite| {
        let made = cooked(&sprite.bytes()).unwrap();
        let frame = made.atlas.frames[0].clone();
        let texture = &made.atlas.pages[0].texture;
        let row = (frame.y * texture.width + frame.x) as usize * 4;
        texture.rgba[row..row + 8].to_vec()
    };
    assert_eq!(page(&sprite), [100, 100, 100, 255, 200, 200, 200, 255], "half black over grey");
    let mut grey = Sprite { depth: 16, ..Sprite::new(2, 1) };
    grey.layers = vec![Layer::new("only")];
    grey.frames = vec![Frame {
        duration: 1,
        cels: vec![Cel::new(0, 0, 0, Pixels::Raw { w: 2, h: 1, bytes: vec![50, 255, 90, 255] })],
    }];
    assert_eq!(page(&grey), [50, 50, 50, 255, 90, 90, 90, 255]);
    let mut indexed = Sprite { depth: 8, clear: 0, ..Sprite::new(2, 1) };
    indexed.layers = vec![Layer::new("only")];
    indexed.palette = vec![[0, 0, 0, 0], [10, 20, 30, 255]];
    indexed.frames = vec![Frame {
        duration: 1,
        cels: vec![Cel::new(0, 0, 0, Pixels::Raw { w: 2, h: 1, bytes: vec![1, 1] })],
    }];
    assert_eq!(page(&indexed), [10, 20, 30, 255, 10, 20, 30, 255]);
    // The old palette chunk, where there is no new one.
    let old = Sprite { palette: Vec::new(), old_palette: vec![[0, 0, 0], [7, 8, 9]], ..indexed.clone() };
    assert_eq!(page(&old), [7, 8, 9, 255, 7, 8, 9, 255]);
    let none = Sprite { palette: Vec::new(), ..indexed };
    assert_eq!(cooked(&none.bytes()).unwrap_err(), "it is indexed and has no palette");
}

/// Where the first frame's kept part is on its canvas: left, top, width, height.
fn placed(cooked: &Cooked) -> [u32; 4] {
    let frame = &cooked.atlas.frames[0];
    let (w, h) = frame.kept();
    [frame.source[0], frame.source[1], w, h]
}

#[test]
fn hidden_and_reference_layers_are_left_out() {
    let mut sprite = figure();
    sprite.layers[1].flags = 0;
    let no_hat = cooked(&sprite.bytes()).unwrap();
    assert_eq!(placed(&no_hat), [4, 8, 4, 8], "no hat");
    let mut sprite = figure();
    sprite.layers.insert(0, Layer { kind: 1, flags: 0, ..Layer::new("group") });
    for layer in &mut sprite.layers[1..] {
        layer.level = 1;
    }
    for frame in &mut sprite.frames {
        for cel in &mut frame.cels {
            cel.layer += 1;
        }
    }
    let cooked_hidden = cooked(&sprite.bytes()).unwrap();
    assert_eq!(placed(&cooked_hidden), [0, 0, 1, 1], "in a hidden group: nothing drawn");
    sprite.layers[0].flags = 1;
    assert_eq!(placed(&cooked(&sprite.bytes()).unwrap()), [4, 4, 4, 12], "shown again");
    sprite.layers[2].flags |= 64;
    assert_eq!(placed(&cooked(&sprite.bytes()).unwrap()), [4, 8, 4, 8], "a reference layer");
}

#[test]
fn what_the_cook_does_not_draw_is_refused_in_words() {
    let refused = |change: &dyn Fn(&mut Sprite)| {
        let mut sprite = figure();
        change(&mut sprite);
        cooked(&sprite.bytes()).unwrap_err()
    };
    assert_eq!(
        refused(&|sprite| sprite.layers[1].blend = 1),
        "its layer \"hat\" blends by multiply, which the cook does not do: set it to Normal in Aseprite, or merge it down"
    );
    assert!(refused(&|sprite| sprite.layers[1].kind = 2).contains("\"hat\" is a tilemap"));
    let grouped = refused(&|sprite| {
        sprite.layers.insert(0, Layer { kind: 1, ..Layer::new("group") });
        sprite.layers[2].level = 1;
        sprite.frames.iter_mut().flat_map(|frame| &mut frame.cels).for_each(|cel| cel.layer += 1);
        sprite.frames[1].cels[0].z = 2;
    });
    assert_eq!(
        grouped,
        "frame 1: its layer \"body\" has a cel of z-index 2, and the cook orders cels by z-index only where no drawn layer is in a group, as \"hat\" is: set the z-index to 0 in Aseprite, or take the layers out of their groups"
    );
    assert!(refused(&|sprite| sprite.depth = 24).contains("colour depth is 24 bits"));
    assert!(refused(&|sprite| sprite.tags[0].to = 3).contains("the file has frames 0 to 2"));
    assert!(refused(&|sprite| sprite.frames[2].cels[1].pixels = Pixels::Linked(2)).contains("frame 2"));
    let both = refused(&|sprite| {
        let more = Slice { name: "head".to_owned(), keys: vec![(1, [0, 0, 4, 4], None, Some([1, 1]))] };
        sprite.slices.push(more);
    });
    assert_eq!(both, "frame 1: the slices \"feet\" and \"head\" both give it a pivot: give one of them none");
    assert!(refused(&|sprite| sprite.slices[0].name = "1".to_owned()).contains("\"1\""));
    assert!(refused(&|sprite| sprite.tags.push(sprite.tags[0].clone())).contains("two of its tags"));
}

#[test]
fn every_truncation_and_many_damaged_files_are_refused_without_a_panic() {
    let whole = figure().bytes();
    for end in 0..whole.len() {
        assert!(cooked(&whole[..end]).is_err(), "cut at {end}");
    }
    // Damaged at every byte by a few values, one at a time: an answer, never a panic.
    for at in 0..whole.len() {
        for value in [0, 1, 0x7F, 0xFF] {
            let mut damaged = whole.clone();
            damaged[at] = value;
            let _ = cooked(&damaged);
        }
    }
    assert_eq!(cooked(b"").unwrap_err(), "it is too short to be an Aseprite file");
    let mut magic = whole.clone();
    magic[4] = 0;
    assert!(cooked(&magic).unwrap_err().contains("not an Aseprite file"));
}

#[test]
fn a_cel_that_inflates_past_its_size_is_refused() {
    let mut sprite = Sprite::new(4, 4);
    sprite.layers = vec![Layer::new("bomb")];
    // Says 4 by 4 (64 bytes) and inflates to a megabyte.
    let body = {
        let mut body = vec![4, 0, 4, 0];
        body.extend(miniz_oxide::deflate::compress_to_vec_zlib(&vec![0u8; 1 << 20], 9));
        body
    };
    sprite.frames =
        vec![Frame { duration: 1, cels: vec![Cel::new(0, 0, 0, Pixels::Other { kind: 2, body })] }];
    let error = cooked(&sprite.bytes()).unwrap_err();
    assert!(error.contains("does not inflate to the 64 bytes it should"), "{error}");
    // And one that inflates to fewer.
    let short = vec![4, 0, 4, 0].into_iter().chain(miniz_oxide::deflate::compress_to_vec_zlib(&[0; 10], 6));
    sprite.frames[0].cels[0].pixels = Pixels::Other { kind: 2, body: short.collect() };
    assert!(cooked(&sprite.bytes()).unwrap_err().contains("inflates to 10 bytes"));
}

#[test]
fn sizes_past_the_caps_are_refused_before_anything_is_made() {
    let error =
        cooked(&Sprite { frames: vec![Frame::default()], ..Sprite::new(5000, 16) }.bytes()).unwrap_err();
    assert!(error.contains("its canvas is 5000 by 16"), "{error}");
    assert_eq!(cooked(&Sprite::new(16, 16).bytes()).unwrap_err(), "it has no frame");
    // A cel that says it is 9000 by 9000.
    let mut sprite = Sprite::new(16, 16);
    sprite.layers = vec![Layer::new("big")];
    sprite.frames = vec![Frame {
        duration: 1,
        cels: vec![Cel::new(0, 0, 0, Pixels::Other { kind: 2, body: vec![0x28, 0x23, 0x28, 0x23] })],
    }];
    assert!(cooked(&sprite.bytes()).unwrap_err().contains("9000 by 9000"));
    // A slice that says it has a billion keys.
    let mut sprite = figure();
    sprite.extra.push((0x2022, {
        let mut body = 1_000_000_000u32.to_le_bytes().to_vec();
        body.extend([0; 8]);
        body.extend([1, 0, b'x']);
        body
    }));
    assert!(cooked(&sprite.bytes()).unwrap_err().contains("more than its bytes hold"));
}

#[test]
fn chunks_it_does_not_read_are_passed_over() {
    let mut sprite = figure();
    sprite.extra =
        vec![(0x2020, vec![1, 0, 0, 0, 2, 0, b'h', b'i']), (0x2007, vec![0; 8]), (0x7777, vec![9; 3])];
    let with = cooked(&sprite.bytes()).unwrap();
    assert_eq!(with, cooked(&figure().bytes()).unwrap());
}

#[test]
fn cooked_bytes_read_back_and_damaged_ones_are_refused() {
    let bytes = cook(&figure().bytes(), None).unwrap();
    assert_eq!(Cooked::from_bytes(&bytes).unwrap().to_bytes(), bytes);
    for end in 0..bytes.len() {
        assert!(Cooked::from_bytes(&bytes[..end]).is_err(), "cut at {end}");
    }
    assert!(is("art/Hero.ASEPRITE") && is("a.ase") && !is(".ase") && !is("hero.png"));
}

/// Every file saved by real Aseprite in `fixtures/aseprite/real/` (none until the
/// maintainers put some there: its README says which) cooks, and what it made is printed.
#[test]
fn every_real_file_cooks() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/aseprite/real");
    let mut files: Vec<_> = std::fs::read_dir(&folder)
        .map(|entries| {
            entries.flatten().map(|entry| entry.path()).filter(|path| is(&path.to_string_lossy())).collect()
        })
        .unwrap_or_default();
    files.sort();
    println!("{} files in fixtures/aseprite/real", files.len());
    for path in files {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let made = cooked(&std::fs::read(&path).unwrap()).unwrap_or_else(|reason| panic!("{name}: {reason}"));
        let pages: Vec<String> = made
            .atlas
            .pages
            .iter()
            .map(|page| format!("{}x{}", page.texture.width, page.texture.height))
            .collect();
        println!("{name}: {} frames on pages {}", made.atlas.frames.len(), pages.join(", "));
        for frame in &made.atlas.frames {
            println!(
                "  frame {:>8}: {:?} on page {}, kept of {:?}, pivot {:?}",
                frame.name,
                [frame.x, frame.y, frame.w, frame.h],
                frame.page,
                frame.source,
                frame.pivot
            );
        }
        for clip in &made.clips {
            println!(
                "  clip {}: {} fps, loops {}, frames {:?}",
                clip.name,
                clip.fps(),
                clip.looped,
                clip.frames
            );
        }
        for (frame, borders) in &made.borders {
            println!("  borders of {frame}: left, right, top, bottom {borders:?}");
        }
        for note in &made.notes {
            println!("  said: {note}");
        }
    }
}

/// Frame `name` of a cooked file as its whole canvas, RGBA: cut from its page and put back
/// where the trim took it from.
pub(super) fn canvas_of(cooked: &Cooked, name: &str) -> Vec<u8> {
    let frame = cooked.atlas.frames.iter().find(|frame| frame.name == name).expect("a frame of that name");
    assert!(!frame.turned, "an Aseprite file's frames are never turned");
    let page = &cooked.atlas.pages[frame.page as usize].texture;
    let [left, top, width, height] = frame.source;
    let mut out = vec![0u8; (width * height * 4) as usize];
    for row in 0..frame.h {
        let from = (((frame.y + row) * page.width + frame.x) * 4) as usize;
        let to = (((top + row) * width + left) * 4) as usize;
        let length = (frame.w * 4) as usize;
        out[to..to + length].copy_from_slice(&page.rgba[from..from + length]);
    }
    out
}

/// Three layers of one pixel each, red, green and blue from the bottom, with these z-indexes:
/// the colour on top.
fn on_top(z: [i16; 3]) -> [u8; 4] {
    let mut sprite = Sprite::new(1, 1);
    sprite.layers = vec![Layer::new("red"), Layer::new("green"), Layer::new("blue")];
    let colours = [RED, [0, 255, 0, 255], BLUE];
    let cels = (0..3)
        .map(|at| Cel {
            z: z[at],
            ..Cel::new(at as u16, 0, 0, Pixels::Raw { w: 1, h: 1, bytes: colours[at].to_vec() })
        })
        .collect();
    sprite.frames = vec![Frame { duration: 100, cels }];
    canvas_of(&cooked(&sprite.bytes()).unwrap(), "0").try_into().unwrap()
}

#[test]
fn cels_are_drawn_in_the_order_their_z_indexes_give() {
    assert_eq!(on_top([0, 0, 0]), BLUE);
    assert_eq!(on_top([0, 0, -2]), [0, 255, 0, 255], "blue back under red");
    assert_eq!(
        on_top([2, 0, 0]),
        RED,
        "red 2 layers later: at blue's place, and after it, its z-index higher"
    );
    assert_eq!(on_top([1, 0, -1]), RED, "red and green at 1, blue at 1: red's z-index is the highest");
    // A hidden layer's cel is not drawn wherever its z-index puts it, and a group of the
    // file's then does not matter.
    let mut sprite = figure();
    sprite.layers.insert(0, Layer { kind: 1, ..Layer::new("group") });
    sprite.layers[2].level = 1;
    sprite.layers[1].flags = 0;
    sprite.frames.iter_mut().flat_map(|frame| &mut frame.cels).for_each(|cel| cel.layer += 1);
    sprite.frames[0].cels[0].z = -3;
    assert!(cooked(&sprite.bytes()).is_ok());
}

#[test]
fn what_the_header_says_is_not_kept_is_not_read() {
    // A group's blend mode and opacity, where the header's flag 2 is not set, are not the
    // group's: they are drawn as normal and opaque (files saved by Aseprite do write them).
    let mut sprite = figure();
    sprite.layers.insert(0, Layer { kind: 1, blend: 10, opacity: 0, ..Layer::new("group") });
    sprite.layers[1].level = 1;
    sprite.frames.iter_mut().flat_map(|frame| &mut frame.cels).for_each(|cel| cel.layer += 1);
    let plain = cooked(&figure().bytes()).unwrap();
    assert_eq!(cooked(&sprite.bytes()).unwrap().atlas.pages, plain.atlas.pages);
    sprite.flags = 1 | 2;
    let refused = cooked(&sprite.bytes()).unwrap_err();
    assert!(refused.contains("its group \"group\" blends by difference"), "{refused}");
    // A frame whose duration is 0 lasts the header's speed (100 ms in the writer's files).
    let mut sprite = figure();
    sprite.frames[1].duration = 0;
    let walk = cooked(&sprite.bytes()).unwrap().clips.remove(0);
    assert_eq!((walk.unit, walk.frames), (6, vec![0, 1, 2, 1]), "100 ms each, there and back");
}
