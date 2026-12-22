//! Terrains: a tile picked by the cells round it.
//!
//! A terrain is a character of a map's `rows`, like a tile; the project says, once for a
//! tileset picture, which cell of the picture each arrangement of a terrain's neighbours
//! draws (its `keys`: the picture drawn again in characters, a block a cell). Reading the
//! keys makes a table from every arrangement to its tiles, the arrangements no key has
//! given the nearest key's, so drawing a cell is a few bytes read and one look in it.
//!
//! The rule, all whole numbers over the characters of `rows` (nothing else is read):
//! - `both` (the 47-tile "blob"): a terrain cell's eight neighbours, each the same
//!   terrain or not; a corner counts only when both sides beside it are the same.
//! - `sides` (16): its four sides; corners are not read.
//! - `corners` (16, the dual grid): a tile on each point where four cells meet, its four
//!   corners those cells' terrains, so a terrain's edge runs along the cells' edges.
//! - Past the map's edge (its first and last line, its first column, the end of its
//!   longest line) the map goes on as its edge cells; inside it, past a shorter line's
//!   end, is nothing.
//! - A legend character is the legend's tile, never a terrain.
//! - Several tiles with one key are variations, picked by a whole-number hash of the
//!   cell ([`spread`]); an arrangement no key has draws the nearest key's tile (the most
//!   read neighbours agree; on a tie the first in the picture's order).

use std::fmt;

/// How a set's tiles are matched to the cells round them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    /// A tile on each point where four cells meet, by its four corners (16 tiles).
    Corners,
    /// A cell's tile by its four sides (16 tiles).
    Sides,
    /// A cell's tile by its sides and its corners (47 tiles).
    Both,
}

impl Match {
    /// The word a project writes for it.
    pub fn word(self) -> &'static str {
        match self {
            Match::Corners => "corners",
            Match::Sides => "sides",
            Match::Both => "both",
        }
    }

    /// How many characters a side of its key is.
    fn side(self) -> usize {
        match self {
            Match::Corners => 2,
            _ => 3,
        }
    }
}

/// The most terrains one set may have: a corner set looks up every arrangement of four
/// corners, `(terrains + 1)^4` of them.
pub const MOST_TERRAINS: usize = 8;

/// A neighbour's bit in an arrangement of a cell's eight: the reading order of its key.
const NW: u8 = 1;
const N: u8 = 2;
const NE: u8 = 4;
const W: u8 = 8;
const E: u8 = 16;
const SW: u8 = 32;
const S: u8 = 64;
const SE: u8 = 128;
/// Each neighbour's bit with its column and line from the cell, in the key's reading order.
const ROUND: [(u8, isize, isize); 8] =
    [(NW, -1, -1), (N, 0, -1), (NE, 1, -1), (W, -1, 0), (E, 1, 0), (SW, -1, 1), (S, 0, 1), (SE, 1, 1)];

/// The arrangement as it is read: in `both` a corner only with both its sides, in
/// `sides` no corner.
fn read(matching: Match, mask: u8) -> u8 {
    let sides = mask & (N | W | E | S);
    if matching == Match::Sides {
        return sides;
    }
    let both = |a: u8, b: u8, corner: u8| if mask & a != 0 && mask & b != 0 { mask & corner } else { 0 };
    sides | both(N, W, NW) | both(N, E, NE) | both(S, W, SW) | both(S, E, SE)
}

/// Where a terrain's tiles for one arrangement are in [`Terrain::tiles`], and whether
/// a key has that arrangement (else they are the nearest key's).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pick {
    first: u32,
    count: u32,
    exact: bool,
}

/// One terrain set, read from its keys ([`Terrain::read`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terrain {
    matching: Match,
    /// Each byte's terrain, numbered from 1 in the order the keys first name them; 0 none.
    of: [u8; 256],
    /// The terrains' characters, by their numbers less one.
    chars: Vec<u8>,
    /// For each arrangement: in `sides` and `both` terrain `t`'s eight neighbours at
    /// `(t - 1) * 256 + mask`; in `corners` the four corners' terrains `tl + tr * B +
    /// bl * B^2 + br * B^3`, with `B` the number of terrains and one.
    picks: Vec<Pick>,
    /// Every tile's cell of the picture (its column and row), each arrangement's together.
    tiles: Vec<(u16, u16)>,
}

/// Why a set's keys cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerrainError {
    /// The line of the keys it is on, from 0; `None` for the set as a whole.
    pub line: Option<usize>,
    /// What is wrong and what to write, as the end of a sentence about the keys.
    pub problem: String,
}

impl fmt::Display for TerrainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.problem)
    }
}

/// An arrangement a map has that no key of its set has, as `frost check` names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    /// The arrangement as a key is written, a line of it after another with `/` between:
    /// `.g./ggg/...`, or a corner set's `g./gg`. A neighbour `sides` does not read is `?`.
    pub key: String,
    /// The terrain's character; for a corner set, the first terrain among the corners.
    pub terrain: char,
    /// Where it is first met: its column of `rows`, from 0 at the left. For a corner set,
    /// the point at the top-left corner of that cell.
    pub column: usize,
    /// And its line of `rows`, from 0 at the top.
    pub line: usize,
    /// How many cells (or points) have it.
    pub count: usize,
    /// The cell of the picture drawn for it meanwhile (its column and row).
    pub drawn: (u16, u16),
}

/// What a byte of a map is, for its set: the legend's tile, a terrain, or nothing.
fn is_char(byte: u8) -> bool {
    byte.is_ascii_graphic() && byte != b'.' && byte != b'-'
}

impl Terrain {
    /// Reads a set: `matching` is the project's `match` and `keys` its keys.
    pub fn read(matching: &str, keys: &str) -> Result<Self, TerrainError> {
        let whole = |problem: String| TerrainError { line: None, problem };
        let matching = match matching {
            "corners" => Match::Corners,
            "sides" => Match::Sides,
            "both" => Match::Both,
            other => {
                return Err(whole(format!(
                    "is \"{other}\": write \"corners\" (a 16-tile set drawn between cells), \"sides\" (16 tiles by a cell's sides) or \"both\" (the 47-tile set, by sides and corners)."
                )))
            }
        };
        let blocks = blocks(matching, keys)?;
        let mut set =
            Terrain { matching, of: [0; 256], chars: Vec::new(), picks: Vec::new(), tiles: Vec::new() };
        // The terrains first, in the order the keys name them: a corner arrangement's
        // number needs how many there are.
        for (_, line, chars) in &blocks {
            for &byte in chars {
                if byte != b'.' && set.of[usize::from(byte)] == 0 {
                    if set.chars.len() == MOST_TERRAINS {
                        let problem = format!("names a ninth terrain, `{}`: a set has {MOST_TERRAINS} at most. Make a second set on another picture, drawn by another map.", byte as char);
                        return Err(TerrainError { line: Some(*line), problem });
                    }
                    set.chars.push(byte);
                    set.of[usize::from(byte)] = set.chars.len() as u8;
                }
            }
        }
        // Every key: its cell, its arrangement, read as a cell's is.
        let keyed: Vec<((u16, u16), usize)> =
            blocks.iter().map(|(cell, _, chars)| (*cell, set.arrangement_of(chars))).collect();
        if keyed.is_empty() {
            return Err(whole("has no key: draw at least one cell's key, a block of characters for each tile of the picture.".to_owned()));
        }
        set.fill(&keyed);
        Ok(set)
    }

    /// How the set is matched.
    pub fn matching(&self) -> Match {
        self.matching
    }

    /// The terrains' characters, in the order the keys first name them.
    pub fn terrains(&self) -> impl Iterator<Item = char> + '_ {
        self.chars.iter().map(|&byte| byte as char)
    }

    /// The furthest column and row of the picture a key names.
    pub fn furthest(&self) -> (u16, u16) {
        let column = self.tiles.iter().map(|tile| tile.0).max().unwrap_or(0);
        let row = self.tiles.iter().map(|tile| tile.1).max().unwrap_or(0);
        (column, row)
    }

    /// The terrain a byte is, numbered from 1, or 0.
    pub(crate) fn terrain_of(&self, byte: u8) -> u8 {
        self.of[usize::from(byte)]
    }

    /// The arrangement a key's characters say (reading order, tested by [`blocks`]).
    fn arrangement_of(&self, chars: &[u8]) -> usize {
        let terrain = |byte: u8| usize::from(self.of[usize::from(byte)]);
        match self.matching {
            Match::Corners => {
                self.corner_index([chars[0], chars[1], chars[2], chars[3]].map(|b| terrain(b) as u8))
            }
            _ => {
                let middle = chars[4];
                let around = [0, 1, 2, 3, 5, 6, 7, 8];
                let mask = ROUND
                    .iter()
                    .zip(around)
                    .filter(|(_, at)| chars[*at] == middle)
                    .fold(0, |m, (r, _)| m | r.0);
                (terrain(middle) - 1) * 256 + usize::from(read(self.matching, mask))
            }
        }
    }

    /// The number of a corner arrangement: top-left, top-right, bottom-left, bottom-right.
    fn corner_index(&self, corners: [u8; 4]) -> usize {
        let base = self.chars.len() + 1;
        corners.iter().rev().fold(0, |index, &corner| index * base + usize::from(corner))
    }

    /// How many arrangements there are.
    fn arrangements(&self) -> usize {
        match self.matching {
            Match::Corners => (self.chars.len() + 1).pow(4),
            _ => self.chars.len() * 256,
        }
    }

    /// How far apart two arrangements are: the read neighbours (or corners) that differ.
    /// `None` for two that can never stand for each other (two terrains' cells).
    fn apart(&self, a: usize, b: usize) -> Option<u32> {
        match self.matching {
            Match::Corners => {
                let base = self.chars.len() + 1;
                Some(
                    (0..4)
                        .filter(|at| (a / base.pow(*at as u32)) % base != (b / base.pow(*at as u32)) % base)
                        .count() as u32,
                )
            }
            _ if a / 256 != b / 256 => None,
            matching => {
                let (a, b) = (read(matching, (a % 256) as u8), read(matching, (b % 256) as u8));
                Some((a ^ b).count_ones())
            }
        }
    }

    /// Makes the table from the keys, each a cell and its arrangement in the picture's order.
    fn fill(&mut self, keyed: &[((u16, u16), usize)]) {
        // The keys' arrangements, each once, in the order of its first tile.
        let mut groups: Vec<usize> = Vec::new();
        for (_, arrangement) in keyed {
            if !groups.contains(arrangement) {
                groups.push(*arrangement);
            }
        }
        let mut picks = vec![Pick::default(); self.arrangements()];
        for &group in &groups {
            let first = self.tiles.len() as u32;
            self.tiles
                .extend(keyed.iter().filter(|(_, arrangement)| *arrangement == group).map(|(cell, _)| *cell));
            picks[group] = Pick { first, count: self.tiles.len() as u32 - first, exact: true };
        }
        for index in 0..picks.len() {
            if picks[index].exact || !self.drawn_at(index) {
                continue;
            }
            // The nearest key; on a tie the one whose first tile comes first.
            let near = groups
                .iter()
                .filter_map(|&group| Some((self.apart(index, group)?, group)))
                .min_by_key(|(far, _)| *far);
            if let Some((_, group)) = near {
                picks[index] = Pick { exact: false, ..picks[group] };
            }
        }
        self.picks = picks;
    }

    /// Whether an arrangement draws anything: a corner set's point with a terrain at a
    /// corner, and every arrangement of a cell's, as a cell asks it (its corners read).
    fn drawn_at(&self, index: usize) -> bool {
        match self.matching {
            Match::Corners => index != 0,
            matching => usize::from(read(matching, (index % 256) as u8)) == index % 256,
        }
    }

    /// The pick for an arrangement as a map gives it (a cell's eight neighbours as they
    /// are, which the table reads as its match does).
    fn pick(&self, index: usize) -> Pick {
        match self.matching {
            Match::Corners => self.picks[index],
            matching => self.picks[index / 256 * 256 + usize::from(read(matching, (index % 256) as u8))],
        }
    }

    /// The tile of `pick` that the place `(x, y)` draws: a variation by [`spread`].
    fn tile(&self, pick: Pick, x: i32, y: i32) -> Option<(u16, u16)> {
        (pick.count > 0).then(|| self.tiles[(pick.first + spread(x, y) % pick.count) as usize])
    }

    /// The cell a terrain cell of terrain `terrain` draws, its neighbours being `mask`,
    /// at `(x, y)` (its column, and its row counted from the map's bottom).
    pub(crate) fn cell(&self, terrain: u8, mask: u8, x: i32, y: i32) -> Option<(u16, u16)> {
        self.tile(self.pick((usize::from(terrain) - 1) * 256 + usize::from(mask)), x, y)
    }

    /// The cell a point draws, its four corners' terrains being `corners` (top-left,
    /// top-right, bottom-left, bottom-right), at `(x, y)`.
    pub(crate) fn corner(&self, corners: [u8; 4], x: i32, y: i32) -> Option<(u16, u16)> {
        self.tile(self.picks[self.corner_index(corners)], x, y)
    }

    /// Picks the tile of each cell of `lines` of a map (of a corner set, each point of those
    /// rows of points) into `out`, laid out as [`crate::picked::Picked`] keeps them.
    pub(crate) fn pick_lines(
        &self,
        grid: &Grid<'_>,
        legend: &Legend,
        lines: std::ops::Range<usize>,
        out: &mut [u32],
    ) {
        let pack = |tile: Option<(u16, u16)>| {
            tile.map_or(crate::picked::NONE, |(x, y)| u32::from(x) | u32::from(y) << 16)
        };
        let corners = self.matching == Match::Corners;
        let across = grid.widest + usize::from(corners);
        for line in lines {
            for column in 0..across {
                let (at, down) = (column as isize, line as isize);
                out[line * across + column] = match corners {
                    true => pack(self.corner(
                        grid.corners(self, legend, at, down),
                        column as i32,
                        (grid.count - line) as i32,
                    )),
                    false => match grid.terrain(self, legend, at, down) {
                        0 => crate::picked::NONE,
                        kind => {
                            let mask = grid.mask(self, legend, kind, at, down);
                            pack(self.cell(kind, mask, column as i32, (grid.count - 1 - line) as i32))
                        }
                    },
                };
            }
        }
    }

    /// Every arrangement `rows` has (with `legend`'s characters its tiles, not terrains)
    /// that no key has, in the order first met, top line first.
    pub fn missing(&self, rows: &str, legend: &str) -> Vec<Missing> {
        let (bytes, lines) =
            squashed(rows).unwrap_or_else(|| (rows.as_bytes().to_vec(), found(rows).collect()));
        let grid = Grid::new(&bytes, &lines);
        let legend = Legend::of(legend);
        let mut found: Vec<(usize, Missing)> = Vec::new();
        let mut note = |index: usize, column: usize, line: usize, terrain: u8| {
            let pick = self.pick(index);
            if pick.exact || pick.count == 0 {
                return;
            }
            if let Some((_, seen)) = found.iter_mut().find(|(at, _)| *at == index) {
                seen.count += 1;
                return;
            }
            let drawn = self.tiles[pick.first as usize];
            let key = self.written(index);
            let terrain = terrain as char;
            found.push((index, Missing { key, terrain, column, line, count: 1, drawn }));
        };
        match self.matching {
            Match::Corners => {
                for line in 0..=grid.count {
                    for column in 0..=grid.widest {
                        let corners = grid.corners(self, &legend, column as isize, line as isize);
                        let Some(&first) = corners.iter().find(|&&corner| corner != 0) else { continue };
                        note(self.corner_index(corners), column, line, self.chars[usize::from(first) - 1]);
                    }
                }
            }
            _ => {
                for line in 0..grid.count {
                    for column in 0..grid.width(line) {
                        let terrain = grid.terrain(self, &legend, column as isize, line as isize);
                        if terrain == 0 {
                            continue;
                        }
                        let mask = grid.mask(self, &legend, terrain, column as isize, line as isize);
                        let index = (usize::from(terrain) - 1) * 256 + usize::from(mask);
                        note(index, column, line, self.chars[usize::from(terrain) - 1]);
                    }
                }
            }
        }
        found.into_iter().map(|(_, missing)| missing).collect()
    }

    /// An arrangement written as a key is, its lines joined by `/`.
    fn written(&self, index: usize) -> String {
        let char_of = |terrain: usize| if terrain == 0 { '.' } else { self.chars[terrain - 1] as char };
        match self.matching {
            Match::Corners => {
                let base = self.chars.len() + 1;
                let [a, b, c, d] = [0, 1, 2, 3].map(|at| char_of((index / base.pow(at as u32)) % base));
                format!("{a}{b}/{c}{d}")
            }
            matching => {
                let middle = char_of(index / 256 + 1);
                let mask = read(matching, (index % 256) as u8);
                let at = |bit: u8| {
                    let corner = matches!(bit, NW | NE | SW | SE);
                    if corner && matching == Match::Sides {
                        '?'
                    } else if mask & bit != 0 {
                        middle
                    } else {
                        '.'
                    }
                };
                format!(
                    "{}{}{}/{}{middle}{}/{}{}{}",
                    at(NW),
                    at(N),
                    at(NE),
                    at(W),
                    at(E),
                    at(SW),
                    at(S),
                    at(SE)
                )
            }
        }
    }
}

/// A whole number from a place, the same on every machine: which of an arrangement's
/// variations it draws. `x` and `y` are a cell's column and its row from the map's
/// bottom (a point's, for a corner set), so a line added at the top moves nothing.
pub(crate) fn spread(x: i32, y: i32) -> u32 {
    let mut hash = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x2C1B_3C6D);
    hash ^ (hash >> 12)
}

/// Where each line of a text starts and ends, as `str::lines` cuts it.
fn found(text: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    let from = text.as_ptr() as usize;
    text.lines().map(move |line| {
        let start = line.as_ptr() as usize - from;
        (start, start + line.len())
    })
}

/// A map's text read a character a byte, and where its lines are in it.
pub(crate) type Squashed = (Vec<u8>, Vec<(usize, usize)>);

/// A map's text as a set reads it, a character a byte, when it has characters past ASCII:
/// each of those is one byte that is no terrain (a terrain is ASCII), so a column is a
/// character, as the map is drawn. None for a text of ASCII, which is read as it is.
pub(crate) fn squashed(rows: &str) -> Option<Squashed> {
    if rows.is_ascii() {
        return None;
    }
    let (mut bytes, mut lines) = (Vec::with_capacity(rows.len()), Vec::new());
    for line in rows.lines() {
        let start = bytes.len();
        bytes.extend(line.chars().map(|char| if char.is_ascii() { char as u8 } else { 0x80 }));
        lines.push((start, bytes.len()));
    }
    Some((bytes, lines))
}

/// Which bytes a map's legend draws as tiles: those are never a terrain.
pub(crate) struct Legend([bool; 256]);

impl Legend {
    pub(crate) fn of(legend: &str) -> Self {
        let mut tiles = [false; 256];
        legend.bytes().for_each(|byte| tiles[usize::from(byte)] = true);
        Self(tiles)
    }
}

/// A map's characters, read with the edge rule: past the map's edge, its edge cells.
pub(crate) struct Grid<'a> {
    rows: &'a [u8],
    lines: &'a [(usize, usize)],
    pub(crate) count: usize,
    pub(crate) widest: usize,
}

impl<'a> Grid<'a> {
    pub(crate) fn new(rows: &'a [u8], lines: &'a [(usize, usize)]) -> Self {
        let widest = lines.iter().map(|(start, end)| end - start).max().unwrap_or(0);
        Self { rows, lines, count: lines.len(), widest }
    }

    /// How many characters a line has.
    fn width(&self, line: usize) -> usize {
        let (start, end) = self.lines[line];
        end - start
    }

    /// The byte at a column and line, the map going on past its edges as its edge cells;
    /// 0 past a shorter line's end, or in a map of no cells.
    fn byte(&self, column: isize, line: isize) -> u8 {
        if self.count == 0 || self.widest == 0 {
            return 0;
        }
        let line = line.clamp(0, self.count as isize - 1) as usize;
        let column = column.clamp(0, self.widest as isize - 1) as usize;
        let (start, end) = self.lines[line];
        if start + column < end {
            self.rows[start + column]
        } else {
            0
        }
    }

    /// The terrain at a column and line: 0 for a tile of the legend or no terrain.
    pub(crate) fn terrain(&self, set: &Terrain, legend: &Legend, column: isize, line: isize) -> u8 {
        let byte = self.byte(column, line);
        if legend.0[usize::from(byte)] {
            0
        } else {
            set.terrain_of(byte)
        }
    }

    /// Which of a cell's eight neighbours are `terrain`.
    pub(crate) fn mask(&self, set: &Terrain, legend: &Legend, terrain: u8, column: isize, line: isize) -> u8 {
        ROUND.iter().fold(0, |mask, &(bit, across, down)| {
            match self.terrain(set, legend, column + across, line + down) == terrain {
                true => mask | bit,
                false => mask,
            }
        })
    }

    /// The terrains of the four cells round the point at the top-left corner of the cell
    /// at `column` and `line`: top-left, top-right, bottom-left, bottom-right.
    pub(crate) fn corners(&self, set: &Terrain, legend: &Legend, column: isize, line: isize) -> [u8; 4] {
        let at = |across: isize, down: isize| self.terrain(set, legend, column + across, line + down);
        [at(-1, -1), at(0, -1), at(-1, 0), at(0, 0)]
    }
}

/// A key: its cell of the picture, the line of the keys it starts on, its characters in
/// reading order.
type Block = ((u16, u16), usize, Vec<u8>);

/// The keys' blocks: side by side with one space between, block rows with one empty
/// line between, `-` for a cell that is no terrain tile.
fn blocks(matching: Match, keys: &str) -> Result<Vec<Block>, TerrainError> {
    let side = matching.side();
    let at = |line: usize, problem: String| TerrainError { line: Some(line), problem };
    let lines: Vec<&str> = keys.lines().collect();
    // Block rows: runs of lines that are not empty.
    let mut rows: Vec<(usize, Vec<&str>)> = Vec::new();
    let mut empty_before = true;
    for (number, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            if empty_before && !rows.is_empty() {
                return Err(at(number, "has two empty lines in a row: one goes between block rows, and a row of the picture with no terrain tile is written as lines of `-`.".to_owned()));
            }
            empty_before = true;
            continue;
        }
        if empty_before {
            rows.push((number, Vec::new()));
        }
        empty_before = false;
        rows.last_mut().expect("a row was begun").1.push(line);
    }
    let mut found = Vec::new();
    for (row, (start, group)) in rows.iter().enumerate() {
        if group.len() != side {
            let problem = format!(
                "has a block row of {} lines: a key of a `{}` set is {side} lines high, and one empty line goes between block rows.",
                group.len(),
                matching.word()
            );
            return Err(at(*start, problem));
        }
        let mut counts = Vec::new();
        for (offset, line) in group.iter().enumerate() {
            let bytes = line.as_bytes();
            let fits = (bytes.len() + 1) % (side + 1) == 0
                && (1..=(bytes.len() + 1) / (side + 1))
                    .all(|block| block * (side + 1) > bytes.len() || bytes[block * (side + 1) - 1] == b' ');
            if !fits {
                let problem = format!(
                    "has `{line}`: the keys of a `{}` set are blocks of {side} characters with one space between them, `-` for a cell that is no terrain tile.",
                    matching.word()
                );
                return Err(at(start + offset, problem));
            }
            counts.push((bytes.len() + 1) / (side + 1));
        }
        let most = counts.iter().copied().max().unwrap_or(0);
        for column in 0..most {
            if let Some(short) = counts.iter().position(|&count| count <= column) {
                let problem = format!("has block {} of its row cut off: write all {side} of its lines, or `-` for a cell that is no terrain tile.", column + 1);
                return Err(at(start + short, problem));
            }
            let chars: Vec<u8> = group
                .iter()
                .flat_map(|line| &line.as_bytes()[column * (side + 1)..][..side])
                .copied()
                .collect();
            if chars.iter().all(|&byte| byte == b'-') {
                continue;
            }
            let shown =
                group.iter().map(|line| &line[column * (side + 1)..][..side]).collect::<Vec<_>>().join("/");
            let wrong = |problem: &str| {
                Err(at(
                    *start,
                    format!("has the block `{shown}` (block {} of its row): {problem}", column + 1),
                ))
            };
            if let Some(&byte) = chars.iter().find(|&&byte| byte != b'.' && !is_char(byte)) {
                let what = if byte == b'-' {
                    "`-` only fills a whole block"
                } else {
                    "a key holds terrain characters (printable, but space, `.` and `-`) and `.`"
                };
                return wrong(&format!("`{}` is not one: {what}.", byte as char));
            }
            match matching {
                Match::Corners if chars.iter().all(|&byte| byte == b'.') => {
                    return wrong("a corner key needs a terrain at one corner at least: a point with none draws nothing.");
                }
                Match::Corners => {}
                _ => {
                    let middle = chars[4];
                    if middle == b'.' {
                        return wrong("its middle is the terrain the tile is for, and cannot be `.`.");
                    }
                    if let Some(&other) = chars.iter().find(|&&byte| byte != b'.' && byte != middle) {
                        return wrong(&format!(
                            "a neighbour is `{}`: in a `{}` set a neighbour is the middle's terrain or `.`.",
                            other as char,
                            matching.word()
                        ));
                    }
                }
            }
            found.push(((column as u16, row as u16), *start, chars));
        }
    }
    Ok(found)
}

impl crate::Renderer {
    /// Gives the renderer the game's terrain sets, each with the path of the picture it
    /// is drawn on (`[terrains]` in the project): a map that draws that picture draws a
    /// character of the set by its neighbours. In place of any given before.
    pub fn set_terrains(&mut self, sets: Vec<(String, Terrain)>) {
        self.terrains = sets.into_iter().map(|(image, set)| (plain(&image), set)).collect();
        self.picked.clear();
    }

    /// The terrain set of the picture at `image`, when it has one.
    pub fn terrain(&self, image: &str) -> Option<&Terrain> {
        set_of(&self.terrains, image)
    }
}

/// The terrain sets of a game, each by the path of the picture it is drawn on.
pub(crate) type Sets = [(String, Terrain)];

/// The set of `sets` (each named by its picture's path made [`plain`]) drawn on the picture
/// at `image`, however a map spells that path: `art/meadow.png`, `./art/meadow.png`,
/// `art\meadow.png` and `art/x/../meadow.png` are one picture. A path already plain, which
/// every one but such a spelling is, is compared as it is, with nothing made.
pub(crate) fn set_of<'a>(sets: &'a Sets, image: &str) -> Option<&'a Terrain> {
    let named = |image: &str| sets.iter().find(|(name, _)| name == image).map(|(_, set)| set);
    let spelled = image.contains('\\') || image.split('/').any(|part| matches!(part, "" | "." | ".."));
    match spelled {
        true => named(&plain(image)),
        false => named(image),
    }
}

/// A picture's path from the project's folder with `/` between its parts and none empty,
/// `.` or undone by a `..` after it.
fn plain(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

#[cfg(test)]
#[path = "terrain_tests.rs"]
mod tests;
