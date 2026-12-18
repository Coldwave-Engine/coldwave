//! A phone app's icon. The placeholder a phone export makes for a game with no
//! `[export] icon`: 1,024 pixels a side, a colour picked from the title and the title's
//! initials in white. The same title makes the same picture. A store wants the game's own
//! (W0463 says so at export). And [`adaptive`]: Android's adaptive icon made from either,
//! with a monochrome layer for themed icons and the icon's edge as its background.

/// A letter or digit, 5 by 7 dots, the top row first, each row's five dots the low bits.
fn glyph(letter: char) -> Option<[u8; 7]> {
    Some(match letter {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 17, 25, 21, 19, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [31, 2, 4, 2, 1, 17, 14],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        _ => return None,
    })
}

/// The colours a placeholder is painted in, one picked by the title.
const COLOURS: [u32; 8] = [0x3b5bdb, 0xe8590c, 0x2b8a3e, 0xc2255c, 0x5f3dc4, 0x0b7285, 0xd9480f, 0x495057];

/// The title's initials: the first letter or digit of its first two words, as capitals.
pub(super) fn initials(title: &str) -> String {
    let first = |word: &str| word.chars().map(|c| c.to_ascii_uppercase()).find(|c| glyph(*c).is_some());
    let found: String = title.split_whitespace().filter_map(first).take(2).collect();
    if found.is_empty() {
        "?".to_owned()
    } else {
        found
    }
}

/// The icon's pixels, RGBA, `SIDE` by `SIDE`.
pub(super) const SIDE: u32 = 1024;

/// The placeholder for `title`, as a PNG file's bytes.
pub(super) fn placeholder(title: &str) -> Vec<u8> {
    let sum = title.bytes().fold(0u32, |sum, byte| sum.wrapping_mul(31).wrapping_add(u32::from(byte)));
    let colour = COLOURS[(sum % COLOURS.len() as u32) as usize];
    let [r, g, b] = [(colour >> 16) as u8, (colour >> 8) as u8, colour as u8];
    let letters: Vec<[u8; 7]> =
        initials(title).chars().map(|c| glyph(c).unwrap_or([0, 14, 17, 2, 4, 0, 4])).collect();
    // Each letter is 5 dots and a dot of room; together they are three fifths of the side.
    let columns = letters.len() as u32 * 6 - 1;
    let dot = (SIDE * 3 / 5 / columns).min(SIDE / 2 / 7);
    let (left, top) = ((SIDE - columns * dot) / 2, (SIDE - 7 * dot) / 2);
    let mut rgba = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        // Lighter at the top, darker at the bottom.
        let shade =
            |channel: u8| (f32::from(channel) * (1.15 - 0.3 * y as f32 / SIDE as f32)).min(255.0) as u8;
        for x in 0..SIDE {
            let lit = |x: u32, y: u32| {
                let (column, row) = (x.checked_sub(left)? / dot, y.checked_sub(top)? / dot);
                let letter = letters.get((column / 6) as usize)?;
                let bits = *letter.get(row as usize)?;
                (column % 6 < 5 && bits >> (4 - column % 6) & 1 == 1).then_some(())
            };
            let pixel = match (lit(x, y), lit(x.saturating_sub(dot / 4), y.saturating_sub(dot / 4))) {
                (Some(()), _) => [255, 255, 255],
                (None, Some(())) => [shade(r) / 2, shade(g) / 2, shade(b) / 2],
                _ => [shade(r), shade(g), shade(b)],
            };
            rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
    }
    frost_assets::image::encode(SIDE, SIDE, &rgba)
}

/// An Android launcher icon made from a square picture: the picture at each density
/// for a phone before Android 8, and from 8 an adaptive icon: the picture scaled into the
/// layers' safe zone (66 of 108 dp) on a background of its own edge colour, and a
/// monochrome layer for Android 13's themed icons.
pub(super) struct Adaptive {
    /// Each `res` folder's `icon.png`: `mipmap-mdpi` 48 pixels to `mipmap-xxxhdpi` 192.
    pub(super) legacy: Vec<(&'static str, Vec<u8>)>,
    /// The foreground layer, 432 pixels a side (108 dp at xxxhdpi).
    pub(super) foreground: Vec<u8>,
    /// The monochrome layer, the same size: white where the picture is drawn.
    pub(super) monochrome: Vec<u8>,
    /// The background layer's colour, 0xRRGGBB: the picture's edge.
    pub(super) background: u32,
}

/// The densities of a legacy launcher icon: its folder and its side in pixels.
const DENSITIES: [(&str, u32); 5] = [
    ("mipmap-mdpi", 48),
    ("mipmap-hdpi", 72),
    ("mipmap-xhdpi", 96),
    ("mipmap-xxhdpi", 144),
    ("mipmap-xxxhdpi", 192),
];

/// An adaptive layer's side at xxxhdpi, and the safe zone's within it.
const LAYER: u32 = 432;
const SAFE: u32 = LAYER * 66 / 108;

/// The adaptive icon from a square PNG file's bytes, or why it cannot be one.
pub(super) fn adaptive(png: &[u8]) -> Result<Adaptive, String> {
    let (side, height, rgba) = frost_assets::image::decode(png)?;
    if side != height || side == 0 {
        return Err(format!("it is {side} by {height} pixels, and an icon is square"));
    }
    let background = edge(&rgba, side);
    let legacy = DENSITIES
        .iter()
        .map(|(folder, wide)| {
            (*folder, frost_assets::image::encode(*wide, *wide, &scaled(&rgba, side, *wide)))
        })
        .collect();
    // The picture in the middle of the layer, in its safe zone; clear around it.
    let inner = scaled(&rgba, side, SAFE);
    let at = (LAYER - SAFE) / 2;
    let mut layer = vec![0u8; (LAYER * LAYER * 4) as usize];
    for y in 0..SAFE {
        let from = (y * SAFE * 4) as usize;
        let to = (((y + at) * LAYER + at) * 4) as usize;
        layer[to..to + (SAFE * 4) as usize].copy_from_slice(&inner[from..from + (SAFE * 4) as usize]);
    }
    // Themed icons draw the monochrome layer's alpha in the theme's colour: a picture with
    // see-through parts gives its own alpha; an opaque one, where it is not its edge colour.
    let clear = rgba.chunks(4).any(|pixel| pixel[3] < 255);
    let edge = [(background >> 16) as u8, (background >> 8) as u8, background as u8];
    let mono: Vec<u8> = layer
        .chunks(4)
        .flat_map(|pixel| {
            let alpha = match clear {
                true => pixel[3],
                false => {
                    let apart: u32 = (0..3).map(|c| u32::from(pixel[c].abs_diff(edge[c]))).sum();
                    ((apart * 3).min(255) as u8).min(pixel[3])
                }
            };
            [255, 255, 255, alpha]
        })
        .collect();
    Ok(Adaptive {
        legacy,
        foreground: frost_assets::image::encode(LAYER, LAYER, &layer),
        monochrome: frost_assets::image::encode(LAYER, LAYER, &mono),
        background,
    })
}

/// The adaptive icon's own file, `mipmap-anydpi-v26/icon.xml`, which Android 8 and later
/// read in place of the legacy pictures.
pub(super) const ADAPTIVE_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
  <background android:drawable="@color/icon_background"/>
  <foreground android:drawable="@mipmap/icon_foreground"/>
  <monochrome android:drawable="@mipmap/icon_monochrome"/>
</adaptive-icon>
"#;

/// The colour of a picture's edge, from its outermost pixels that are mostly opaque: the
/// one at least half of them have (so a mark that touches the edge is not mixed in), else
/// their average (a shade from top to bottom gives its middle); white when they are all
/// clear.
fn edge(rgba: &[u8], side: u32) -> u32 {
    let mut seen = std::collections::BTreeMap::<u32, u64>::new();
    let (mut sum, mut count) = ([0u64; 3], 0u64);
    for y in 0..side {
        for x in 0..side {
            if x != 0 && y != 0 && x != side - 1 && y != side - 1 {
                continue;
            }
            let pixel = &rgba[((y * side + x) * 4) as usize..][..4];
            if pixel[3] >= 128 {
                let colour = u32::from(pixel[0]) << 16 | u32::from(pixel[1]) << 8 | u32::from(pixel[2]);
                *seen.entry(colour).or_default() += 1;
                (0..3).for_each(|c| sum[c] += u64::from(pixel[c]));
                count += 1;
            }
        }
    }
    if count == 0 {
        return 0xff_ffff;
    }
    if let Some((colour, _)) = seen.into_iter().find(|(_, times)| times * 2 >= count) {
        return colour;
    }
    let [r, g, b] = sum.map(|channel| ((channel + count / 2) / count) as u32);
    r << 16 | g << 8 | b
}

/// A square RGBA picture `side` pixels wide, made `wide` pixels wide: each pixel the
/// average of the ones it covers, weighed by their alpha so a clear edge does not darken;
/// nearest when it is made larger.
fn scaled(rgba: &[u8], side: u32, wide: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((wide * wide * 4) as usize);
    let span = |at: u32| {
        let start = u64::from(at) * u64::from(side) / u64::from(wide);
        let end = (u64::from(at + 1) * u64::from(side)).div_ceil(u64::from(wide));
        (start as u32, (end as u32).max(start as u32 + 1).min(side))
    };
    for y in 0..wide {
        let (top, bottom) = span(y);
        for x in 0..wide {
            let (left, right) = span(x);
            let (mut sum, mut alpha, mut count) = ([0u64; 3], 0u64, 0u64);
            for row in top..bottom {
                for column in left..right {
                    let pixel = &rgba[((row * side + column) * 4) as usize..][..4];
                    let a = u64::from(pixel[3]);
                    (0..3).for_each(|c| sum[c] += u64::from(pixel[c]) * a);
                    alpha += a;
                    count += 1;
                }
            }
            let colour = |c: usize| (sum[c] + alpha / 2).checked_div(alpha).unwrap_or(0) as u8;
            out.extend_from_slice(&[colour(0), colour(1), colour(2), ((alpha + count / 2) / count) as u8]);
        }
    }
    out
}

/// The side of an icon's picture, or why it cannot be one: a square PNG file.
pub(super) fn side(path: &std::path::Path) -> Result<u32, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let side = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let png = bytes.len() >= 24 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") && &bytes[12..16] == b"IHDR";
    if !png {
        return Err("it is not a PNG file".into());
    }
    let (width, height) = (side(16), side(20));
    if width != height {
        return Err(format!("it is {width} by {height} pixels, and an icon is square"));
    }
    Ok(width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_placeholder_is_a_square_png_of_the_title_s_initials_the_same_every_time() {
        assert_eq!(initials("Embers"), "E");
        assert_eq!(initials("The Last Lamplighter"), "TL");
        assert_eq!(initials("  "), "?");
        assert_eq!(initials("3 in a row"), "3I");
        let png = placeholder("Thumbs");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let side = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
        assert_eq!((side(16), side(20)), (SIDE, SIDE));
        assert_eq!(placeholder("Thumbs"), png);
        assert_ne!(placeholder("Other"), png);
    }

    #[test]
    fn an_android_icon_is_adaptive_with_its_edge_as_background_and_a_monochrome_layer() {
        // A blue square with a white cross, opaque: the placeholder's kind.
        let side = 64;
        let mut rgba = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let cross = (28..36).contains(&x) || (28..36).contains(&y);
                rgba.extend_from_slice(if cross { &[255, 255, 255, 255] } else { &[0x20, 0x40, 0xc0, 255] });
            }
        }
        let made = adaptive(&frost_assets::image::encode(side, side, &rgba)).unwrap();
        assert_eq!(made.background, 0x2040c0);
        let folders: Vec<&str> = made.legacy.iter().map(|(folder, _)| *folder).collect();
        assert_eq!(
            folders,
            ["mipmap-mdpi", "mipmap-hdpi", "mipmap-xhdpi", "mipmap-xxhdpi", "mipmap-xxxhdpi"]
        );
        let (wide, _, xxxh) = frost_assets::image::decode(&made.legacy[4].1).unwrap();
        assert_eq!(wide, 192);
        assert_eq!(&xxxh[..4], &[0x20, 0x40, 0xc0, 255]);
        // The foreground: clear outside the safe zone, the picture inside it.
        let (layer, _, fore) = frost_assets::image::decode(&made.foreground).unwrap();
        assert_eq!(layer, LAYER);
        let at = |pixels: &[u8], x: u32, y: u32| pixels[((y * LAYER + x) * 4) as usize..][..4].to_vec();
        assert_eq!(at(&fore, 10, 10)[3], 0, "clear outside the safe zone");
        assert_eq!(at(&fore, LAYER / 2, LAYER / 2), [255, 255, 255, 255], "the cross in the middle");
        assert_eq!(at(&fore, (LAYER - SAFE) / 2 + 4, (LAYER - SAFE) / 2 + 4), [0x20, 0x40, 0xc0, 255]);
        // Monochrome: the cross, which is not the edge colour; the blue is clear.
        let (_, _, mono) = frost_assets::image::decode(&made.monochrome).unwrap();
        assert_eq!(at(&mono, LAYER / 2, LAYER / 2), [255, 255, 255, 255]);
        assert_eq!(at(&mono, (LAYER - SAFE) / 2 + 4, (LAYER - SAFE) / 2 + 4)[3], 0);
        assert!(
            ADAPTIVE_XML.contains("@mipmap/icon_monochrome")
                && ADAPTIVE_XML.contains("@color/icon_background")
        );
        assert!(adaptive(&frost_assets::image::encode(4, 2, &[0; 32])).err().unwrap().contains("square"));
        // A shade from top to bottom has no colour most of its edge has: its middle is taken.
        let mut shaded = Vec::new();
        for y in 0..side {
            for _ in 0..side {
                shaded.extend_from_slice(&[(100 + y) as u8, 50, 50, 255]);
            }
        }
        let middle = edge(&shaded, side);
        assert!((0x82_3232..=0x84_3232).contains(&middle), "{middle:06x}");
        // A clear edge does not darken what is scaled.
        let half = scaled(&[255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 2, 1);
        assert_eq!(half, [255, 0, 0, 64]);
    }
}
