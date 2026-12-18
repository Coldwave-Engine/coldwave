//! A frame of an Aseprite file flattened to one picture: its visible layers' cels, bottom
//! first in the order their z-indexes give, each laid over what is under it by normal
//! blending at its layer's and its own opacity, straight alpha in whole numbers rounded as
//! Aseprite's own exports are.

use super::read::{Cel, Depth, File, Pixels};

/// The most pixels of cels the cook draws onto a file's frames in all.
pub(crate) const DRAWN_MOST: u64 = 1 << 30;

/// Whether the layer at `at` is drawn: visible itself and in groups that are all visible,
/// and not a reference layer.
pub(crate) fn shown(file: &File, at: usize) -> bool {
    let mut level = file.layers[at].level;
    if file.layers[at].flags & 1 == 0 || file.layers[at].flags & 64 != 0 {
        return false;
    }
    // A layer's group is the nearest layer before it one level up.
    for layer in file.layers[..at].iter().rev() {
        if level == 0 {
            break;
        }
        if layer.level + 1 == level {
            if layer.flags & 1 == 0 {
                return false;
            }
            level = layer.level;
        }
    }
    true
}

/// The groups the layer at `at` is in, nearest first, by their places.
fn groups(file: &File, at: usize) -> Vec<usize> {
    let mut level = file.layers[at].level;
    let mut out = Vec::new();
    for (place, layer) in file.layers[..at].iter().enumerate().rev() {
        if level == 0 {
            break;
        }
        if layer.level + 1 == level {
            out.push(place);
            level = layer.level;
        }
    }
    out
}

/// What a blend mode is called, by its number in the format.
fn blend_name(blend: u16) -> String {
    const NAMES: [&str; 19] = [
        "normal",
        "multiply",
        "screen",
        "overlay",
        "darken",
        "lighten",
        "color dodge",
        "color burn",
        "hard light",
        "soft light",
        "difference",
        "exclusion",
        "hue",
        "saturation",
        "color",
        "luminosity",
        "addition",
        "subtract",
        "divide",
    ];
    NAMES.get(usize::from(blend)).map_or_else(|| format!("number {blend}"), |name| (*name).to_owned())
}

/// Refuses what the cook does not draw, before any frame is flattened: a drawn layer or
/// group that does not blend normally, a drawn group that is not opaque, a drawn tilemap,
/// a drawn cel with a z-index where a drawn layer is in a group.
pub(crate) fn check(file: &File) -> Result<(), String> {
    let grouped = (0..file.layers.len()).find(|&at| file.layers[at].level > 0 && shown(file, at));
    if let Some(grouped) = grouped {
        for (number, frame) in file.frames.iter().enumerate() {
            let moved = frame.cels.iter().find(|cel| cel.z != 0 && shown(file, usize::from(cel.layer)));
            if let Some(cel) = moved {
                return Err(format!(
                    "frame {number}: its layer \"{}\" has a cel of z-index {}, and the cook orders cels by z-index only where no drawn layer is in a group, as \"{}\" is: set the z-index to 0 in Aseprite, or take the layers out of their groups",
                    file.layers[usize::from(cel.layer)].name, cel.z, file.layers[grouped].name
                ));
            }
        }
    }
    for (at, layer) in file.layers.iter().enumerate() {
        if layer.kind == 1 || !shown(file, at) {
            continue;
        }
        let name = &layer.name;
        if layer.kind == 2 {
            return Err(format!(
                "its layer \"{name}\" is a tilemap, which the cook does not read: convert it to a normal layer in Aseprite"
            ));
        }
        for place in std::iter::once(at).chain(groups(file, at)) {
            let what = &file.layers[place];
            let called = if place == at { "layer" } else { "group" };
            if what.blend != 0 {
                return Err(format!(
                    "its {called} \"{}\" blends by {}, which the cook does not do: set it to Normal in Aseprite, or merge it down",
                    what.name,
                    blend_name(what.blend)
                ));
            }
            if place != at && what.opacity != 255 {
                return Err(format!(
                    "its group \"{}\" has an opacity of {} of 255, which the cook does not do: set the layers' own opacity in Aseprite",
                    what.name, what.opacity
                ));
            }
        }
    }
    Ok(())
}

/// A cel as it is drawn: where and at what opacity (its own), its width, its height and
/// its pixels (perhaps another frame's, by a link).
type Drawn<'a> = (&'a Cel, u32, u32, &'a [u8]);

/// The cel of `layer` that frame `number` shows, following links (each to an earlier
/// frame, or refused).
fn own_cel(file: &File, number: usize, layer: u16) -> Result<Option<Drawn<'_>>, String> {
    let Some(cel) = file.frames[number].cels.iter().find(|cel| cel.layer == layer) else { return Ok(None) };
    let mut at = number;
    let mut found = cel;
    loop {
        match &found.pixels {
            Pixels::Own { w, h, bytes } => return Ok(Some((cel, *w, *h, bytes))),
            Pixels::Tiles => return Ok(None),
            Pixels::Linked(to) => {
                let to = usize::from(*to);
                if to >= at {
                    return Err(format!(
                        "its cel of layer {layer} links to frame {to}, which is not before it"
                    ));
                }
                at = to;
                let linked = file.frames[at].cels.iter().find(|cel| cel.layer == layer);
                found = linked.ok_or_else(|| {
                    format!("its cel of layer {layer} links to frame {to}, which has no cel of that layer")
                })?;
            }
        }
    }
}

/// The part of a cel at `x`, `y` of `w` by `h` on a canvas: its columns `left..right` and rows
/// `top..bottom`, or None where it is wholly off the canvas.
fn on_canvas(file: &File, (x, y): (i16, i16), w: u32, h: u32) -> Option<[i64; 4]> {
    let (x, y) = (i64::from(x), i64::from(y));
    let (left, top) = ((-x).max(0), (-y).max(0));
    let right = i64::from(w).min(i64::from(file.width) - x);
    let bottom = i64::from(h).min(i64::from(file.height) - y);
    (right > left && bottom > top).then_some([left, top, right, bottom])
}

/// Refuses a file whose frames would draw more than [`DRAWN_MOST`] pixels of cels in all,
/// before any is drawn: links let a small file draw one large cel in every frame.
pub(crate) fn work(file: &File) -> Result<(), String> {
    let mut drawn = 0u64;
    for number in 0..file.frames.len() {
        for (at, layer) in file.layers.iter().enumerate() {
            if layer.kind != 0 || !shown(file, at) {
                continue;
            }
            let found =
                own_cel(file, number, at as u16).map_err(|reason| format!("frame {number}: {reason}"))?;
            if let Some([left, top, right, bottom]) =
                found.and_then(|(cel, w, h, _)| on_canvas(file, (cel.x, cel.y), w, h))
            {
                drawn += ((right - left) * (bottom - top)) as u64;
            }
        }
        if drawn > DRAWN_MOST {
            return Err(format!(
                "its frames up to frame {number} draw more than {DRAWN_MOST} pixels of cels, and the cook draws that many at most"
            ));
        }
    }
    Ok(())
}

/// Frame `number` flattened: RGBA, the canvas's size, the top row first.
pub(crate) fn flatten(file: &File, number: usize) -> Result<Vec<u8>, String> {
    let (width, height) = (file.width as usize, file.height as usize);
    let mut canvas = vec![0u8; width * height * 4];
    // The drawn cels, in the order the format's NOTE.5 gives: by layer index plus z-index,
    // then by z-index (`check` holds that no drawn layer is then in a group).
    let mut drawn = Vec::new();
    for (at, layer) in file.layers.iter().enumerate() {
        if layer.kind != 0 || !shown(file, at) {
            continue;
        }
        if let Some(found) =
            own_cel(file, number, at as u16).map_err(|reason| format!("frame {number}: {reason}"))?
        {
            // A linked cel's own z-index, not that of the cel it shows.
            let z = i32::from(found.0.z);
            drawn.push((at as i32 + z, z, layer, found));
        }
    }
    drawn.sort_by_key(|&(order, z, _, _)| (order, z));
    for (_, _, layer, (cel, w, h, bytes)) in drawn {
        let opacity = mul(u32::from(cel.opacity), u32::from(layer.opacity));
        let background = layer.flags & 8 != 0;
        // Only the part of the cel on the canvas.
        let Some([left, top, right, bottom]) = on_canvas(file, (cel.x, cel.y), w, h) else { continue };
        let (x0, y0) = (i64::from(cel.x), i64::from(cel.y));
        for row in top..bottom {
            let y = y0 + row;
            for column in left..right {
                let x = x0 + column;
                let from = (row * i64::from(w) + column) as usize;
                let [r, g, b, a] = pixel(file, bytes, from, background)?;
                let alpha = mul(u32::from(a), opacity);
                let to = (y as usize * width + x as usize) * 4;
                over(&mut canvas[to..to + 4], [r, g, b], alpha);
            }
        }
    }
    Ok(canvas)
}

/// The pixel at `at` of a cel's bytes as RGBA.
fn pixel(file: &File, bytes: &[u8], at: usize, background: bool) -> Result<[u8; 4], String> {
    Ok(match file.depth {
        Depth::Rgba => [bytes[at * 4], bytes[at * 4 + 1], bytes[at * 4 + 2], bytes[at * 4 + 3]],
        Depth::Grey => [bytes[at * 2], bytes[at * 2], bytes[at * 2], bytes[at * 2 + 1]],
        Depth::Indexed => {
            let index = bytes[at];
            if index == file.clear && !background {
                return Ok([0; 4]);
            }
            *file.palette.get(usize::from(index)).ok_or_else(|| {
                format!("a pixel is colour {index}, and its palette has {} colours", file.palette.len())
            })?
        }
    })
}

/// `a` times `b`, both of 255, rounded.
fn mul(a: u32, b: u32) -> u32 {
    let t = a * b + 128;
    (t + (t >> 8)) >> 8
}

/// Lays a colour of `alpha` (of 255) over the pixel `under`, straight alpha: the alpha is
/// `below + alpha - below * alpha`, and each channel moves from what is under towards the
/// colour by `alpha` of that, the quotient cut towards zero. Cut, not rounded: so Aseprite's
/// own exports are (`lightning.aseprite` in `fixtures/aseprite/real/`, every pixel of its
/// export; rounding put 558 of its 2,560 pixels one level off).
fn over(under: &mut [u8], colour: [u8; 3], alpha: u32) {
    if alpha == 0 {
        return;
    }
    let below = u32::from(under[3]);
    let total = below + alpha - mul(below, alpha);
    for channel in 0..3 {
        let (from, to) = (i32::from(under[channel]), i32::from(colour[channel]));
        // Between `from` and `to`, as alpha <= total.
        under[channel] = (from + (to - from) * alpha as i32 / total as i32) as u8;
    }
    under[3] = total as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_blending_in_whole_numbers() {
        let mut pixel = [0, 0, 0, 0];
        over(&mut pixel, [200, 100, 50], 255);
        assert_eq!(pixel, [200, 100, 50, 255], "opaque over clear");
        over(&mut pixel, [0, 0, 0], 0);
        assert_eq!(pixel, [200, 100, 50, 255], "clear over anything");
        over(&mut pixel, [0, 0, 0], 128);
        assert_eq!(pixel, [100, 50, 25, 255], "half black over opaque");
        // A pixel of `lightning.aseprite`'s export: 47 of 255 of a light blue over a dark
        // red is 44, 42, 51 (rounding gave 44, 43, 51).
        let mut lit = [30, 11, 13, 255];
        over(&mut lit, [107, 184, 220], 47);
        assert_eq!(lit, [44, 42, 51, 255], "cut towards zero, as Aseprite does");
        let mut darker = [200, 200, 200, 255];
        over(&mut darker, [0, 0, 0], 100);
        assert_eq!(darker, [122, 122, 122, 255], "200 less 78.4 cut towards zero is 122");
        let mut clear = [9, 9, 9, 0];
        over(&mut clear, [10, 20, 30], 77);
        assert_eq!(clear, [10, 20, 30, 77], "over clear keeps the colour");
        assert_eq!((mul(255, 255), mul(255, 0), mul(128, 255)), (255, 0, 128));
    }
}
