//! The still a web page shows while its game downloads: the game's own first picture, small,
//! as `still.jpg` beside the page. The export draws it here, on this machine's graphics
//! device; a machine with none writes none and says so.

use std::path::Path;

use frost_remote::Session;

use super::{jpeg, written};
use crate::run::RunError;

/// The still's file, beside the page.
pub(super) const NAME: &str = "still.jpg";

/// The still's width in pixels, and the most bytes it may have.
const WIDE: u32 = 640;
const MOST: usize = 60_000;

/// How many steps are looked at for a first picture that shows something, and how far apart:
/// two seconds.
const LOOKED: u64 = 120;
const APART: u64 = 10;

/// How far the brightest and the darkest of a picture are apart, of 255, when it shows
/// something: many games begin black, or fade in.
const SHOWS: u8 = 32;

/// Writes the still of the game at `game` beside the page in `out` when the page `wants` one,
/// and gives whether it has one.
pub(super) fn write(game: &Path, out: &Path, wants: bool) -> Result<bool, RunError> {
    let file = out.join(NAME);
    if let Some(still) = wants.then(|| of(game)) {
        match still {
            Ok(still) => return std::fs::write(&file, still).map(|()| true).map_err(written(&file)),
            Err(why) => {
                eprintln!("frost export: the page shows no picture of the game while it loads: {why}")
            }
        }
    }
    // One an export before this left here is not this game's.
    if file.is_file() {
        std::fs::remove_file(&file).map_err(written(&file))?;
    }
    Ok(false)
}

/// The still of the game at `game`, or why it has none, in a few words.
fn of(game: &Path) -> Result<Vec<u8>, String> {
    let mut session = Session::load(game).map_err(|error| error.to_string())?;
    // From the first step on: before it no script has placed a camera or shown a thing.
    session.step().map_err(|error| error.to_string())?;
    let mut step = 0;
    loop {
        let (width, height, rgba) = session.pixels().map_err(|error| error.to_string())?;
        if shows(&rgba) {
            let (width, height, rgb) = smaller(width, height, &rgba);
            // A little soft, so that the game's own frame comes as the same picture made sharp.
            // A button in a still cannot be pressed: such a picture is softer and dim, so that
            // nobody takes it for the game's.
            let (reach, light) = if session.menu_up() { (6, 2) } else { (1, 3) };
            let rgb = softened(width, height, &rgb, reach, light);
            return Ok(small(width, height, &rgb));
        }
        if step == LOOKED {
            return Err("its first two seconds are one flat colour".to_owned());
        }
        for _ in 0..APART {
            session.step().map_err(|error| error.to_string())?;
        }
        step += APART;
    }
}

/// Whether a picture shows more than one flat colour.
fn shows(rgba: &[u8]) -> bool {
    (0..3).any(|part| {
        let each = || rgba.iter().skip(part).step_by(4);
        each().max().zip(each().min()).is_some_and(|(most, least)| most - least >= SHOWS)
    })
}

/// The picture without its alpha, no wider than [`WIDE`]: each pixel the middle of those it
/// covers.
fn smaller(width: u32, height: u32, rgba: &[u8]) -> (u32, u32, Vec<u8>) {
    let wide = width.min(WIDE);
    let high = (u64::from(height) * u64::from(wide) / u64::from(width)).max(1) as u32;
    let from = |at: u32, side: u32, of: u32| (u64::from(at) * u64::from(of) / u64::from(side)) as usize;
    let mut rgb = Vec::with_capacity((wide * high * 3) as usize);
    for y in 0..high {
        for x in 0..wide {
            let (left, right) = (from(x, wide, width), from(x + 1, wide, width));
            let (top, bottom) = (from(y, high, height), from(y + 1, high, height));
            for part in 0..3 {
                let at = |x: usize, y: usize| u32::from(rgba[(y * width as usize + x) * 4 + part]);
                let sum: u32 = (top..bottom).flat_map(|y| (left..right).map(move |x| at(x, y))).sum();
                rgb.push((sum / ((bottom - top) * (right - left)) as u32) as u8);
            }
        }
    }
    (wide, high, rgb)
}

/// The picture softened (each pixel the middle of those within `reach` of it, twice) and at
/// `light` thirds of its light.
fn softened(width: u32, height: u32, rgb: &[u8], reach: usize, light: u32) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let soft = |rgb: &[u8], (count, side): (usize, usize), (along, across): (usize, usize)| {
        let mut out = vec![0; rgb.len()];
        for line in 0..count {
            for part in 0..3 {
                let at = |x: usize| (line * across + x * along) * 3 + part;
                for x in 0..side {
                    let (from, to) = (x.saturating_sub(reach), (x + reach + 1).min(side));
                    let sum: usize = (from..to).map(|x| usize::from(rgb[at(x)])).sum();
                    out[at(x)] = (sum / (to - from)) as u8;
                }
            }
        }
        out
    };
    let mut soften = rgb.to_vec();
    for _ in 0..2 {
        soften = soft(&soften, (h, w), (1, w));
        soften = soft(&soften, (w, h), (w, 1));
    }
    soften.iter().map(|value| (u32::from(*value) * light / 3) as u8).collect()
}

/// The picture as the best JPEG of at most [`MOST`] bytes.
fn small(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    for quality in (2..=17).rev().map(|step| step * 5) {
        file = jpeg::encode(width, height, rgb, quality);
        if file.len() <= MOST {
            break;
        }
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The still of a small game whose script is `script`.
    fn still(name: &str, script: &str) -> Result<Vec<u8>, String> {
        let folder = std::env::temp_dir().join(format!("frost-still-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let game = "scene = \"scene.toml\"\nscripts = [\"main.luau\"]\n[window]\nsize = [320, 180]\nbackground = 0\n";
        let scene = "[box.Transform]\nx = 160\ny = 90\n[box.Rect]\nw = 80\nh = 80\ncolor = 0\n";
        for (name, text) in [("game.toml", game), ("scene.toml", scene), ("main.luau", script)] {
            std::fs::write(folder.join(name), text).unwrap();
        }
        let still = of(&folder.join("game.toml"));
        std::fs::remove_dir_all(&folder).unwrap();
        still
    }

    #[test]
    fn a_game_that_begins_black_has_the_still_of_its_first_picture_that_shows() {
        // Black for forty steps, then a white box.
        let late = "state.n = 0\nfunction step()\n state.n = state.n + 1\n if state.n > 40 then set(find(\"box\"), \"Rect\", \"color\", 0xffffff) end\nend\n";
        let still = match still("late", late) {
            Err(why) if why.starts_with("E0201") => return println!("SKIPPED: no graphics adapter"),
            still => still.unwrap(),
        };
        let (width, height, rgba) = frost_assets::jpeg::decode(&still).unwrap();
        assert_eq!((width, height), (320, 180));
        let at = |x: usize, y: usize| rgba[(y * 320 + x) * 4];
        assert!(at(160, 90) > 240 && at(10, 10) < 10, "{} {}", at(160, 90), at(10, 10));
        let never = self::still("never", "function step() end\n");
        assert_eq!(never.unwrap_err(), "its first two seconds are one flat colour");
    }

    #[test]
    fn a_flat_picture_shows_nothing_and_a_still_is_small_and_keeps_its_shape() {
        assert!(!shows(&[9, 9, 9, 255].repeat(50)));
        assert!(!shows(&[[9, 9, 9, 255], [30, 9, 9, 0]].concat()), "a fade that has just begun");
        assert!(shows(&[[9, 9, 9, 255], [60, 9, 9, 255]].concat()));
        // Noise, which no JPEG makes small: the still fits all the same.
        let mut seed = 7u32;
        let rgba: Vec<u8> = (0..1280 * 720 * 4)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect();
        let (width, height, rgb) = smaller(1280, 720, &rgba);
        assert_eq!((width, height, rgb.len()), (640, 360, 640 * 360 * 3));
        let still = small(width, height, &rgb);
        assert!(still.len() <= MOST, "{} bytes", still.len());
        assert_eq!(frost_assets::jpeg::size(&still), Ok((640, 360)));
        // A frame smaller than a still is as it is.
        assert_eq!(smaller(2, 1, &[1, 2, 3, 255, 4, 5, 6, 255]), (2, 1, vec![1, 2, 3, 4, 5, 6]));
        // Softened, a flat picture is itself; under a menu it is at two thirds of its light.
        assert_eq!(softened(8, 4, &[240; 96], 1, 3), [240; 96]);
        assert_eq!(softened(8, 4, &[240; 96], 6, 2), [160; 96]);
    }
}
