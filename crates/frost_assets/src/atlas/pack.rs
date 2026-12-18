//! Pictures packed onto pages. Two packers, both of whole numbers and of inputs in one
//! order, so the same pictures always make the same pages:
//!
//! - by shelves, for an atlas that asks for nothing new: tallest first, left to right,
//!   a new shelf where a picture does not fit the rest of one; the page as narrow as a
//!   power of two from 16 can be with every shelf within that width in height. The pages
//!   it always made.
//! - tightly (MaxRects, each picture where it leaves the shortest side of a free space,
//!   ties to the top then the left, unturned before turned): for an atlas that trims,
//!   turns or sizes its pages. The page is the smallest square of a power of two from 16
//!   (or the largest side asked) that holds them, cut to as tall as what is on it.
//!
//! Pictures that do not fit the largest page go on another, and so on, each taken in the
//! same order. Each picture is kept with a border of one pixel all round: its own pixel
//! beyond a trimmed edge (clear, or nearly), else its edge pixel copied once outward, so a
//! sprite sampled at a frame's edge, nearest or linear, never takes a neighbour's colour.

use super::{Atlas, Frame, Page, TOO_LARGE};
use crate::texture::Texture;

/// How pictures are packed.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Options {
    /// Clear borders are cut off.
    pub(crate) trim: bool,
    /// A picture may lie a quarter turn clockwise.
    pub(crate) rotate: bool,
    /// The largest page side.
    pub(crate) most: u32,
    /// Packed tightly, not by shelves.
    pub(crate) tight: bool,
}

/// A picture to pack: its frame's name, its size and its RGBA pixels.
pub(crate) struct Picture {
    pub(crate) name: String,
    pub(crate) w: u32,
    pub(crate) h: u32,
    pub(crate) rgba: Vec<u8>,
}

/// The part of a picture kept: left, top, width, height. With `trim`, the smallest
/// rectangle that holds every pixel that is not wholly clear; a wholly clear picture keeps
/// its top left pixel.
fn kept(picture: &Picture, trim: bool) -> [u32; 4] {
    if !trim {
        return [0, 0, picture.w, picture.h];
    }
    let solid = |x: u32, y: u32| picture.rgba[((y * picture.w + x) * 4 + 3) as usize] != 0;
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..picture.h {
        for x in 0..picture.w {
            if solid(x, y) {
                (left, top) = (left.min(x), top.min(y));
                (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
            }
        }
    }
    if left == u32::MAX {
        return [0, 0, 1.min(picture.w), 1.min(picture.h)];
    }
    [left, top, right - left, bottom - top]
}

/// A cell to place: a picture's kept part and its border, unturned.
#[derive(Clone, Copy)]
struct Cell {
    w: u32,
    h: u32,
}

/// Where a cell went on a page: left, top, and whether it is turned.
type Place = (u32, u32, bool);

/// How good a place is, the least best: the short side left, the long side left, top,
/// left, turned.
type Score = (u32, u32, u32, u32, bool);

/// A page as it is filled: its width, its height, and each picture on it by its place in
/// the list with where it went.
type Filled = (u32, u32, Vec<(usize, Place)>);

/// Where each cell goes on a page `width` wide by shelves, in the order given: the places
/// and the height the shelves take.
fn shelves(cells: &[Cell], width: u32) -> (Vec<Place>, u32) {
    let (mut x, mut y, mut shelf) = (0u32, 0u32, 0u32);
    let mut places = Vec::with_capacity(cells.len());
    for cell in cells {
        if x + cell.w > width {
            (x, y, shelf) = (0, y + shelf, 0);
        }
        places.push((x, y, false));
        x += cell.w;
        shelf = shelf.max(cell.h);
    }
    (places, y + shelf)
}

/// The smallest page of shelves that holds every cell, at most `most` on a side: its
/// width, the places and its height.
fn shelved(cells: &[Cell], most: u32) -> Option<(u32, Vec<Place>, u32)> {
    let widest = cells.iter().map(|cell| cell.w).max().unwrap_or(1);
    let mut width = 16.min(most);
    loop {
        let (places, height) = shelves(cells, width);
        if widest <= width && height <= width {
            return Some((width, places, height));
        }
        if width >= most {
            return None;
        }
        width = (width * 2).min(most);
    }
}

/// Free space on a page, for MaxRects: left, top, width, height.
type Free = [u32; 4];

/// Packs cells onto a square page of `side` by MaxRects: the place of each cell that fits
/// (None for one that does not), each taken in order.
fn maxrects(cells: &[Cell], side: u32, rotate: bool) -> Vec<Option<Place>> {
    let mut free: Vec<Free> = vec![[0, 0, side, side]];
    let mut places = Vec::with_capacity(cells.len());
    for cell in cells {
        // The best place: the least short side left, then long side, then the top, the
        // left, and unturned before turned.
        let mut best: Option<(Score, Place)> = None;
        for space in &free {
            for turned in [false, true] {
                if turned && (!rotate || cell.w == cell.h) {
                    continue;
                }
                let (w, h) = if turned { (cell.h, cell.w) } else { (cell.w, cell.h) };
                if w > space[2] || h > space[3] {
                    continue;
                }
                let (across, down) = (space[2] - w, space[3] - h);
                let score = (across.min(down), across.max(down), space[1], space[0], turned);
                if best.is_none_or(|(so_far, _)| score < so_far) {
                    best = Some((score, (space[0], space[1], turned)));
                }
            }
        }
        let Some((_, place)) = best else {
            places.push(None);
            continue;
        };
        let (w, h) = if place.2 { (cell.h, cell.w) } else { (cell.w, cell.h) };
        split(&mut free, [place.0, place.1, w, h]);
        places.push(Some(place));
    }
    places
}

/// Takes `used` out of every free space it overlaps, as up to four spaces around it, and
/// lets go of each space another holds.
fn split(free: &mut Vec<Free>, used: Free) {
    let [ux, uy, uw, uh] = used;
    let mut made = Vec::new();
    free.retain(|&[x, y, w, h]| {
        let overlaps = ux < x + w && ux + uw > x && uy < y + h && uy + uh > y;
        if !overlaps {
            return true;
        }
        if ux > x {
            made.push([x, y, ux - x, h]);
        }
        if ux + uw < x + w {
            made.push([ux + uw, y, x + w - (ux + uw), h]);
        }
        if uy > y {
            made.push([x, y, w, uy - y]);
        }
        if uy + uh < y + h {
            made.push([x, uy + uh, w, y + h - (uy + uh)]);
        }
        false
    });
    free.extend(made);
    let holds = |a: &Free, b: &Free| {
        a[0] <= b[0] && a[1] <= b[1] && a[0] + a[2] >= b[0] + b[2] && a[1] + a[3] >= b[1] + b[3]
    };
    let mut at = 0;
    while at < free.len() {
        let space = free[at];
        // Held by another: by an earlier one when they are the same.
        let held = free
            .iter()
            .enumerate()
            .any(|(other, by)| other != at && holds(by, &space) && (by != &space || other < at));
        if held {
            free.remove(at);
        } else {
            at += 1;
        }
    }
}

/// The smallest square page of MaxRects, a power of two from 16 up to `most` (or `most`
/// itself), that holds every cell: its side and the places.
fn tight(cells: &[Cell], most: u32, rotate: bool) -> Option<(u32, Vec<Place>)> {
    let area: u64 = cells.iter().map(|cell| u64::from(cell.w) * u64::from(cell.h)).sum();
    let longest = cells.iter().map(|cell| cell.w.max(cell.h)).max().unwrap_or(1);
    let mut side = 16.min(most);
    loop {
        if u64::from(side) * u64::from(side) >= area && side >= longest {
            let places = maxrects(cells, side, rotate);
            if places.iter().all(Option::is_some) {
                return Some((side, places.into_iter().flatten().collect()));
            }
        }
        if side >= most {
            return None;
        }
        side = (side * 2).min(most);
    }
}

/// The pictures packed onto pages as `options` says.
pub(crate) fn packed(mut pictures: Vec<Picture>, options: Options) -> Result<Atlas, String> {
    let keeps: Vec<[u32; 4]> = pictures.iter().map(|picture| kept(picture, options.trim)).collect();
    let mut order: Vec<usize> = (0..pictures.len()).collect();
    if options.tight {
        // Longest side first, then the other side, then by name.
        let sides = |at: usize| (keeps[at][2].max(keeps[at][3]), keeps[at][2].min(keeps[at][3]));
        order.sort_by(|&a, &b| sides(b).cmp(&sides(a)).then(pictures[a].name.cmp(&pictures[b].name)));
    } else {
        // Tallest first, then widest, then by name.
        order.sort_by(|&a, &b| {
            let (one, two) = (&pictures[a], &pictures[b]);
            two.h.cmp(&one.h).then(two.w.cmp(&one.w)).then(one.name.cmp(&two.name))
        });
    }
    let cell = |at: usize| Cell { w: keeps[at][2] + 2, h: keeps[at][3] + 2 };
    let most = options.most;
    if let Some(&at) = order.iter().find(|&&at| {
        let Cell { w, h } = cell(at);
        w > most || h > most
    }) {
        let picture = &pictures[at];
        return Err(format!(
            "{TOO_LARGE}, {most} by {most}: \"{}\" is {} by {} with its border of a pixel",
            picture.name,
            cell(at).w,
            cell(at).h
        ));
    }
    // Page by page: all that fit on the smallest page, else what fits on the largest.
    let mut pages: Vec<Filled> = Vec::new();
    let mut left = order;
    while !left.is_empty() {
        let cells: Vec<Cell> = left.iter().map(|&at| cell(at)).collect();
        let whole = match options.tight {
            false => shelved(&cells, most).map(|(width, places, height)| (width, height, places)),
            true => tight(&cells, most, options.rotate).map(|(side, places)| {
                let height = places
                    .iter()
                    .zip(&cells)
                    .map(|(&(_, y, turned), cell)| y + if turned { cell.w } else { cell.h })
                    .max()
                    .unwrap_or(1);
                (side, height, places)
            }),
        };
        if let Some((width, height, places)) = whole {
            pages.push((width, height, left.iter().copied().zip(places).collect()));
            break;
        }
        // The largest page, filled in order; what does not fit waits for the next.
        let places: Vec<Option<Place>> = match options.tight {
            true => maxrects(&cells, most, options.rotate),
            false => {
                let (places, _) = shelves(&cells, most);
                let mut fitting = true;
                places
                    .into_iter()
                    .zip(&cells)
                    .map(|(place, cell)| {
                        fitting = fitting && place.1 + cell.h <= most;
                        fitting.then_some(place)
                    })
                    .collect()
            }
        };
        let mut on = Vec::new();
        let mut rest = Vec::new();
        for (&at, place) in left.iter().zip(places) {
            match place {
                Some(place) => on.push((at, place)),
                None => rest.push(at),
            }
        }
        let height = on
            .iter()
            .map(|&(at, (_, y, turned))| y + if turned { cell(at).w } else { cell(at).h })
            .max()
            .unwrap_or(1);
        pages.push((most, height, on));
        left = rest;
    }
    let mut frames = Vec::with_capacity(pictures.len());
    let mut made = Vec::with_capacity(pages.len());
    for (page, (width, height, on)) in pages.into_iter().enumerate() {
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        for (at, (x, y, turned)) in on {
            let picture = &mut pictures[at];
            let [left, top, kw, kh] = keeps[at];
            // Each pixel of the cell, from the picture: the kept part at (x + 1, y + 1), and
            // round it the picture's own pixel or the kept part's edge.
            let (cw, ch) = if turned { (kh + 2, kw + 2) } else { (kw + 2, kh + 2) };
            for row in 0..ch {
                for column in 0..cw {
                    // In the kept part's own place, counted from -1.
                    let (a, b) = match turned {
                        false => (column as i64 - 1, row as i64 - 1),
                        true => (row as i64 - 1, i64::from(kh) - column as i64),
                    };
                    let source = |along: i64, start: u32, size: u32, whole: u32| {
                        let at = i64::from(start) + along;
                        if (0..i64::from(whole)).contains(&at) {
                            at as u32
                        } else {
                            start + along.clamp(0, i64::from(size) - 1) as u32
                        }
                    };
                    let (sx, sy) = (source(a, left, kw, picture.w), source(b, top, kh, picture.h));
                    let from = ((sy * picture.w + sx) * 4) as usize;
                    let to = (((y + row) * width + x + column) * 4) as usize;
                    rgba[to..to + 4].copy_from_slice(&picture.rgba[from..from + 4]);
                }
            }
            let (w, h) = if turned { (kh, kw) } else { (kw, kh) };
            frames.push(Frame {
                name: std::mem::take(&mut picture.name),
                x: x + 1,
                y: y + 1,
                w,
                h,
                page: page as u32,
                turned,
                source: [left, top, picture.w, picture.h],
                pivot: None,
            });
        }
        made.push(Page { texture: Texture::picture(width, height, rgba), blocks: None });
    }
    frames.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Atlas { frames, pages: made })
}
