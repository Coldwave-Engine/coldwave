//! The Aseprite files of `fixtures/aseprite`, made by this crate's writer (`write.rs`):
//! the script that makes them. `FROST_WRITE=1 cargo test -p frost_assets --lib
//! aseprite::fixture` writes them again; otherwise the test holds the files checked in to
//! what it makes.

use super::write::{Cel, Frame, Layer, Pixels, Slice, Sprite, Tag};

/// A picture being painted, RGBA.
struct Paint {
    w: u16,
    h: u16,
    rgba: Vec<u8>,
}

impl Paint {
    fn new(w: u16, h: u16) -> Self {
        Self { w, h, rgba: vec![0; usize::from(w) * usize::from(h) * 4] }
    }
    fn rect(mut self, x: i32, y: i32, w: i32, h: i32, colour: [u8; 4]) -> Self {
        for row in y.max(0)..(y + h).min(i32::from(self.h)) {
            for column in x.max(0)..(x + w).min(i32::from(self.w)) {
                let at = (row as usize * usize::from(self.w) + column as usize) * 4;
                self.rgba[at..at + 4].copy_from_slice(&colour);
            }
        }
        self
    }
    fn cel(self, layer: u16) -> Cel {
        Cel::new(layer, 0, 0, Pixels::Compressed { w: self.w, h: self.h, bytes: self.rgba })
    }
}

const SKIN: [u8; 4] = [240, 196, 150, 255];
const HAIR: [u8; 4] = [70, 44, 30, 255];
const SHIRT: [u8; 4] = [62, 120, 196, 255];
const TROUSERS: [u8; 4] = [48, 52, 70, 255];
const BOOTS: [u8; 4] = [30, 24, 22, 255];
const CAPE: [u8; 4] = [196, 52, 64, 255];
const EYE: [u8; 4] = [20, 20, 30, 255];

/// The figure's body, its head and shirt, `bob` pixels down; its eyes shut when `blink`.
fn body(bob: i32, blink: bool) -> Paint {
    let eyes = if blink { HAIR } else { EYE };
    Paint::new(24, 32)
        .rect(8, 3 + bob, 8, 8, SKIN)
        .rect(8, 2 + bob, 8, 3, HAIR)
        .rect(10, 7 + bob, 1, 2 - i32::from(blink), eyes)
        .rect(13, 7 + bob, 1, 2 - i32::from(blink), eyes)
        .rect(7, 11 + bob, 10, 10, SHIRT)
}

/// Its legs: each foot's step forward, in pixels.
fn legs(front: i32, back: i32) -> Paint {
    Paint::new(24, 32)
        .rect(8 + back, 21, 3, 8, TROUSERS)
        .rect(13 + front, 21, 3, 8, TROUSERS)
        .rect(7 + back, 29, 4, 3, BOOTS)
        .rect(13 + front, 29, 4, 3, BOOTS)
}

/// Its arm: raised to `up` (0 down, 2 over its head).
fn arm(up: i32, bob: i32) -> Paint {
    match up {
        0 => Paint::new(24, 32).rect(17, 12 + bob, 3, 8, SHIRT).rect(17, 20 + bob, 3, 2, SKIN),
        1 => Paint::new(24, 32).rect(17, 8 + bob, 3, 6, SHIRT).rect(20, 7 + bob, 2, 3, SKIN),
        _ => Paint::new(24, 32).rect(17, 2 + bob, 3, 10, SHIRT).rect(17, bob, 3, 2, SKIN),
    }
}

/// The figure: nine frames on four layers (a cape behind at three quarters, legs, a body,
/// an arm), cels compressed and linked; tags `walk` (forward, for ever), `idle` (there and
/// back, for ever) and `wave` (there and back, twice); a slice over it all with its pivot
/// at its feet.
pub(crate) fn hero() -> Sprite {
    let mut sprite = Sprite::new(24, 32);
    sprite.layers = vec![
        Layer { opacity: 192, ..Layer::new("cape") },
        Layer::new("legs"),
        Layer::new("body"),
        Layer::new("arm"),
    ];
    let cape = |bob: i32| Paint::new(24, 32).rect(6, 11 + bob, 12, 14, CAPE).cel(0);
    let walking = [(2, -2, 0), (0, 0, 1), (-2, 2, 0), (0, 0, 1)];
    let mut frames: Vec<Frame> = walking
        .iter()
        .zip([100, 150, 100, 150])
        .map(|(&(front, back, bob), duration)| Frame {
            duration,
            cels: vec![cape(bob), legs(front, back).cel(1), body(bob, false).cel(2), arm(0, bob).cel(3)],
        })
        .collect();
    // Idle: standing, then the same with its eyes shut; the cape, legs and arm linked.
    frames.push(Frame {
        duration: 400,
        cels: vec![cape(0), legs(0, 0).cel(1), body(0, false).cel(2), arm(0, 0).cel(3)],
    });
    frames.push(Frame {
        duration: 150,
        cels: vec![
            Cel::new(0, 0, 0, Pixels::Linked(4)),
            Cel::new(1, 0, 0, Pixels::Linked(4)),
            body(0, true).cel(2),
            Cel::new(3, 0, 0, Pixels::Linked(4)),
        ],
    });
    // Wave: the arm up in three steps, the rest linked to the idle frame.
    for up in 0..3 {
        frames.push(Frame {
            duration: 100,
            cels: vec![
                Cel::new(0, 0, 0, Pixels::Linked(4)),
                Cel::new(1, 0, 0, Pixels::Linked(4)),
                Cel::new(2, 0, 0, Pixels::Linked(4)),
                arm(up, 0).cel(3),
            ],
        });
    }
    sprite.frames = frames;
    let tag =
        |name: &str, from, to, direction, repeat| Tag { name: name.to_owned(), from, to, direction, repeat };
    sprite.tags = vec![tag("walk", 0, 3, 0, 0), tag("idle", 4, 5, 2, 0), tag("wave", 6, 8, 2, 2)];
    sprite.slices =
        vec![Slice { name: "feet".to_owned(), keys: vec![(0, [0, 0, 24, 32], None, Some([12, 31]))] }];
    sprite
}

/// A panel for an interface, indexed with a palette of five colours: a frame of 16 by 16
/// whose slice has a nine-slice centre of 8 by 8 and a pivot at its middle.
pub(crate) fn panel() -> Sprite {
    let mut sprite = Sprite { depth: 8, clear: 0, ..Sprite::new(16, 16) };
    sprite.palette =
        vec![[0, 0, 0, 0], [28, 32, 44, 255], [96, 110, 140, 255], [200, 210, 228, 255], [52, 60, 80, 255]];
    sprite.layers = vec![Layer::new("panel")];
    let mut pixels = vec![0u8; 256];
    for y in 0..16 {
        for x in 0..16 {
            let edge = x == 0 || y == 0 || x == 15 || y == 15;
            let rim = x == 1 || y == 1 || x == 14 || y == 14;
            let light = (x == 2 || y == 2) && !(x > 13 || y > 13);
            pixels[y * 16 + x] = if edge {
                1
            } else if rim {
                2
            } else if light {
                3
            } else {
                4
            };
        }
    }
    // Its corners clear, so the panel is rounded.
    for at in [0, 15, 240, 255] {
        pixels[at] = 0;
    }
    sprite.frames = vec![Frame {
        duration: 100,
        cels: vec![Cel::new(0, 0, 0, Pixels::Raw { w: 16, h: 16, bytes: pixels })],
    }];
    sprite.slices = vec![Slice {
        name: "panel".to_owned(),
        keys: vec![(0, [0, 0, 16, 16], Some([4, 4, 8, 8]), Some([8, 8]))],
    }];
    sprite
}

#[test]
fn the_fixture_files_are_what_the_writer_makes() {
    let art = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/aseprite/art");
    for (name, sprite) in [("hero.aseprite", hero()), ("panel.aseprite", panel())] {
        let bytes = sprite.bytes();
        // Each cooks, as a game loads it.
        super::cook(&bytes, None).unwrap_or_else(|reason| panic!("{name}: {reason}"));
        let path = art.join(name);
        if std::env::var_os("FROST_WRITE").is_some() {
            std::fs::create_dir_all(&art).unwrap();
            std::fs::write(&path, &bytes).unwrap();
        }
        let kept = std::fs::read(&path).unwrap_or_default();
        assert!(kept == bytes, "{name} is not what the writer makes: FROST_WRITE=1 writes it again");
    }
}
