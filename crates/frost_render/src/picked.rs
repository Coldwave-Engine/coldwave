//! A terrain map's tiles, picked once and kept: a frame reads one number a tile, as a
//! legend's tile is read, and a write to the map's `rows` picks again only the lines it
//! changed and the lines beside them (a tile is picked from the cells round it).
//!
//! What is kept, for each map whose picture has a set, under its entity (slot and
//! generation): its picture's path, its legend, a copy of its text and where its lines
//! are, and a number a cell (a point, for a corner set): four bytes and one a cell. Each
//! picture holds every kept map to the world's: the same picture, legend and text cost a
//! comparison of their bytes (no version number is trusted: a world put back, sought or
//! drawn aside may give an old number to other text); another text of the same lines and
//! width costs a pick of the lines that differ, each with its neighbours; anything else a
//! pick of the whole map. A pick is a function of the set, the picture, the legend and the
//! text alone, so a kept one is reused only where a pick afresh would make the same. Only
//! the maps the last picture drew are kept: the rest are let go as it ends.

use std::ops::Range;

use frost_core::Entity;

use crate::terrain::{Grid, Legend, Terrain};

/// Nothing drawn here.
pub(crate) const NONE: u32 = u32::MAX;

/// One map's tiles.
#[derive(Debug)]
pub(crate) struct Picked {
    entity: Entity,
    image: String,
    legend: String,
    text: String,
    lines: Vec<(usize, usize)>,
    /// A corner set's: a number a point, `(widest + 1) * (count + 1)` of them.
    pub(crate) corners: bool,
    pub(crate) widest: usize,
    pub(crate) count: usize,
    /// Each cell's (or point's) tile, `column | row << 16` of the picture, or [`NONE`]; by
    /// line from the top, `widest` (or `widest + 1`) to a line.
    pub(crate) cells: Vec<u32>,
    seen: bool,
}

impl Picked {
    /// The tile of the cell (or point) at `column` and `line`.
    pub(crate) fn at(&self, column: usize, line: usize) -> u32 {
        let across = self.widest + usize::from(self.corners);
        self.cells.get(line * across + column).copied().unwrap_or(NONE)
    }
}

/// Every terrain map's tiles, kept from one picture to the next.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    maps: Vec<Picked>,
}

impl Kept {
    /// The tiles of `entity`'s map (`rows`, its `lines`, `legend`, drawn with `set`: the
    /// picture's path and its terrains): picked again where it differs from what was kept.
    pub(crate) fn of(
        &mut self,
        entity: Entity,
        (image, set): (&str, &Terrain),
        rows: &str,
        lines: &[(usize, usize)],
        legend: &str,
    ) -> &Picked {
        let at = match self.maps.iter().position(|map| map.entity == entity) {
            Some(at) => at,
            None => {
                self.maps.push(Picked {
                    entity,
                    image: String::new(),
                    legend: String::new(),
                    text: String::new(),
                    lines: Vec::new(),
                    corners: false,
                    widest: 0,
                    count: 0,
                    cells: Vec::new(),
                    seen: false,
                });
                self.maps.len() - 1
            }
        };
        let map = &mut self.maps[at];
        map.seen = true;
        let same = map.image == image && map.legend == legend && !map.cells.is_empty();
        if !(same && map.text == rows) {
            pick(map, image, set, rows, lines, legend, same);
        }
        &self.maps[at]
    }

    /// Ends a picture: every map not drawn in it is let go.
    pub(crate) fn drawn(&mut self) {
        self.maps.retain(|map| map.seen);
        self.maps.iter_mut().for_each(|map| map.seen = false);
    }

    /// Forgets every map: the sets changed.
    pub(crate) fn clear(&mut self) {
        self.maps.clear();
    }
}

/// Picks `map`'s tiles from `rows` again: only the lines that changed and those beside them
/// when `same` (the picture and the legend as before) and the map has the same lines and
/// width, else all of it.
fn pick(
    map: &mut Picked,
    image: &str,
    set: &Terrain,
    rows: &str,
    lines: &[(usize, usize)],
    legend: &str,
    same: bool,
) {
    // A text past ASCII is read a character a byte; what changed is found in it as it is.
    let squashed = crate::terrain::squashed(rows);
    let grid = match &squashed {
        Some((bytes, at)) => Grid::new(bytes, at),
        None => Grid::new(rows.as_bytes(), lines),
    };
    let legend_bytes = Legend::of(legend);
    let corners = set.matching() == crate::terrain::Match::Corners;
    let shape = (corners, grid.widest, grid.count);
    let whole = !same || (map.corners, map.widest, map.count) != shape;
    let across = grid.widest + usize::from(corners);
    let tall = grid.count + usize::from(corners);
    if whole {
        map.cells.clear();
        map.cells.resize(across * tall, NONE);
        set.pick_lines(&grid, &legend_bytes, 0..tall, &mut map.cells);
    } else {
        // A changed line moves the tiles of the lines beside it (and a corner set's points
        // above and below it).
        let old = |line: usize| map.lines.get(line).map(|&(from, to)| &map.text.as_bytes()[from..to]);
        let new = |line: usize| lines.get(line).map(|&(from, to)| &rows.as_bytes()[from..to]);
        let mut line = 0;
        while line < grid.count {
            if old(line) == new(line) {
                line += 1;
                continue;
            }
            // A run of changed lines, and one more each side.
            let start = line;
            while line < grid.count && old(line) != new(line) {
                line += 1;
            }
            let reach: Range<usize> = match corners {
                true => start..(line + 1).min(tall),
                false => start.saturating_sub(1)..(line + 1).min(tall),
            };
            set.pick_lines(&grid, &legend_bytes, reach, &mut map.cells);
        }
    }
    (map.corners, map.widest, map.count) = shape;
    map.image.clear();
    map.image.push_str(image);
    map.legend.clear();
    map.legend.push_str(legend);
    map.text.clear();
    map.text.push_str(rows);
    map.lines.clear();
    map.lines.extend_from_slice(lines);
}
