//! Tilemaps: a grid of characters turned into one quad a tile.

use frost_core::{ComponentId, Entity, World};
use frost_gfx::{Color, Quad};

use crate::flipbook::Known;
use crate::Renderer;

/// What the maps of a world are drawn with: the world, and the parts of the renderer they
/// read, borrowed apart from the batch they are drawn into.
pub(crate) struct Maps<'a> {
    pub(crate) world: &'a World,
    /// `Tilemap`, `Transform` and `Screen`.
    pub(crate) ids: (ComponentId, ComponentId, ComponentId),
    /// Where each thing is drawn, by its row of `Transform`.
    pub(crate) places: (crate::placed::Coords<'a>, crate::placed::Coords<'a>),
    /// The pictures, the atlases' frames and the clips.
    pub(crate) known: Known<'a>,
    /// The seconds of the step drawn: what a map's clips show the frame of.
    pub(crate) clock: f32,
    /// Where the lines of every map's `rows` and `turns` are.
    pub(crate) lines: (&'a Lines, &'a Lines),
    pub(crate) kinds: &'a mut Kinds,
    /// The terrain sets, by picture.
    #[cfg(feature = "terrain")]
    pub(crate) sets: &'a crate::terrain::Sets,
    /// Every terrain map's tiles.
    #[cfg(feature = "terrain")]
    pub(crate) picked: &'a mut crate::picked::Kept,
}

/// What is seen: its centre, and how far it reaches from it across and up.
pub(crate) type Seen = ((f32, f32), (f32, f32));

/// Gives `push` the tiles of each map that can be seen, with the map's layer and entity. A
/// map on the screen is seen through the frame itself (`frame`), any other through the
/// camera (`seen`); each is drawn `grown` times larger about its place.
pub(crate) fn draw(
    maps: Maps<'_>,
    (frame, seen): (Seen, Seen),
    grown: &dyn Fn(Entity) -> (f32, f32),
    push: &mut impl FnMut(i32, Entity, Quad),
) {
    const DECLARED: &str = "Renderer::new declared this field with this type";
    let Maps {
        world, ids: (tilemap, transform, screen), places: (xs, ys), known, clock, lines, kinds, ..
    } = maps;
    #[cfg(feature = "terrain")]
    let (sets, picked) = (maps.sets, maps.picked);
    let words = |field| world.column_str(tilemap, field).expect(DECLARED);
    let whole = |field| world.column_i32(tilemap, field).expect(DECLARED);
    let (names, legends, rows, turns) = (words("image"), words("legend"), words("rows"), words("turns"));
    let clips = words("clips");
    let (tiles, layers, talls) = (whole("tile"), whole("layer"), whole("tile_h"));
    for (row, entity) in world.entities(tilemap).enumerate() {
        let Some(at) = world.row(entity, transform) else { continue };
        let Some(&image) = known.named.get(names[row].as_str()) else { continue };
        let picture = &known.pictures[image as usize];
        let (centre, reach) = match world.row(entity, screen) {
            Some(_) => frame,
            None => seen,
        };
        let text = lines.0.of(row, &rows[row]);
        let sheet = Sheet {
            image,
            width: picture.width,
            height: picture.height,
            spread: picture.spread(),
            tile: tiles.at(row),
            tall: talls.at(row),
            #[cfg(feature = "terrain")]
            terrain: crate::terrain::set_of(sets, &names[row])
                .map(|set| picked.of(entity, (&names[row], set), text.text, text.lines, &legends[row])),
            #[cfg(not(feature = "terrain"))]
            terrain: std::marker::PhantomData,
        };
        // The view in the map's own units: a map drawn scaled about its place shows the
        // part of its grid that the view, scaled back, covers.
        let by = grown(entity);
        if by.0 == 0.0 || by.1 == 0.0 {
            continue;
        }
        let back = |seen: f32, at: f32, by: f32| at + (seen - at) / by;
        let (left, right) =
            (back(centre.0 - reach.0, xs.at(at), by.0), back(centre.0 + reach.0, xs.at(at), by.0));
        let (bottom, top) =
            (back(centre.1 - reach.1, ys.at(at), by.1), back(centre.1 + reach.1, ys.at(at), by.1));
        let window = [left.min(right), bottom.min(top), left.max(right), bottom.max(top)];
        // Each character of its clips shows its clip's frame of the step, on the map's
        // picture when the clip names none.
        let playing = entries(&clips[row]).filter_map(Result::ok).filter_map(|(char, clip)| {
            let face = known.clip(&names[row], clip, clock)?;
            Some((char, Look { image: face.at, uv: face.uv }))
        });
        kinds.read(&legends[row], &sheet, playing);
        let map = (text, lines.1.of(row, &turns[row]));
        layout(map, kinds, sheet, ((xs.at(at), ys.at(at)), by), window, |quad| {
            push(layers.at(row), entity, quad)
        });
    }
}

/// The entries of a map's `clips`, parted by commas: each a character, `=` and the name of a
/// clip, with spaces round them, or the entry as written when it is not.
pub(crate) fn entries(clips: &str) -> impl Iterator<Item = Result<(char, &str), &str>> {
    clips.split(',').map(str::trim).filter(|entry| !entry.is_empty()).map(|entry| {
        let mut chars = entry.chars();
        let char = chars.next().filter(|char| *char != '=');
        let clip =
            chars.as_str().trim_start().strip_prefix('=').map(str::trim).filter(|clip| !clip.is_empty());
        char.zip(clip).ok_or(entry)
    })
}

impl Renderer {
    /// The first map of `world` whose `clips` has an entry that is not a character, `=` and
    /// a clip this renderer was given ([`Renderer::set_flipbook`]): its entity and the
    /// entry, and whether it was written as one (a clip it does not have) or not.
    pub fn missing_tile_clip<'a>(&self, world: &'a World) -> Option<(Entity, &'a str, bool)> {
        let clips = world.column_str(self.tilemap, "clips").expect("Renderer::new declared this field");
        world.entities(self.tilemap).zip(clips).find_map(|(entity, clips)| {
            entries(clips).find_map(|entry| match entry {
                Ok((_, clip)) => (!self.flipbooks.contains_key(clip)).then_some((entity, clip, true)),
                Err(entry) => Some((entity, entry, false)),
            })
        })
    }

    /// The first map of `world` that plays a clip of atlas frames one of which its atlas
    /// keeps turned or trimmed: its entity, the clip and the frame. A tile is drawn over its
    /// cell whole, a frame's whole picture to the cell, so such a frame cannot be one.
    pub fn unwhole_tile_clip<'a>(&'a self, world: &'a World) -> Option<(Entity, &'a str, &'a str)> {
        let clips = world.column_str(self.tilemap, "clips").expect("Renderer::new declared this field");
        let images = world.column_str(self.tilemap, "image").expect("Renderer::new declared this field");
        world.entities(self.tilemap).zip(clips.iter().zip(images)).find_map(|(entity, (clips, image))| {
            entries(clips).filter_map(Result::ok).find_map(|(_, clip)| {
                let book = self.flipbooks.get_key_value(clip)?;
                let atlas = if book.1.image.is_empty() { image.as_str() } else { book.1.image.as_str() };
                let frame = book.1.frames.iter().find_map(|leaf| match leaf {
                    crate::Leaf::Frame(name) => {
                        let (framed, _) = self.frames.paged(atlas, name)?;
                        let whole = !framed.turned && framed.source == [0, 0, framed.rect[2], framed.rect[3]];
                        (!whole).then_some(name.as_str())
                    }
                    crate::Leaf::Part(_) => None,
                })?;
                Some((entity, book.0.as_str(), frame))
            })
        })
    }

    /// The names of the clips it was given, in order.
    pub fn flipbook_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.flipbooks.keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    /// The bits of the step's clock when a map of `world` plays a clip, else 0: what a
    /// batch kept from one frame to the next is drawn at ([`crate::kept`]).
    pub(crate) fn tiles_clock(&self, world: &World) -> u32 {
        let clips = world.column_str(self.tilemap, "clips").expect("Renderer::new declared this field");
        match clips.iter().any(|clips| !clips.is_empty()) {
            true => self.clock.to_bits(),
            false => 0,
        }
    }
}

/// The picture a map's tiles are cut from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sheet<'a> {
    /// The picture's place among the pictures of a draw.
    pub(crate) image: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Its size on the device, which a cell is a share of (`Picture::spread`).
    pub(crate) spread: (u32, u32),
    /// The width of a cell in image pixels and of a tile in world units.
    pub(crate) tile: i32,
    /// The height of both; 0 is the same as the width.
    pub(crate) tall: i32,
    /// The map's terrain tiles, when its picture has a set: what its characters call for.
    #[cfg(feature = "terrain")]
    pub(crate) terrain: Option<&'a crate::picked::Picked>,
    #[cfg(not(feature = "terrain"))]
    pub(crate) terrain: std::marker::PhantomData<&'a ()>,
}

impl Sheet<'_> {
    /// Its cells across and down, and a tile's width and height: no cells when the size
    /// of one fits nothing.
    fn cells(&self) -> (u32, u32, f32, f32) {
        let tall = if self.tall == 0 { self.tile } else { self.tall };
        let across = if self.tile > 0 { self.width / self.tile as u32 } else { 0 };
        let down = if tall > 0 { self.height / tall as u32 } else { 0 };
        (across, down, self.tile as f32, tall as f32)
    }

    /// What its cell at `column` and `row` (of the picture) shows.
    fn look(&self, column: u32, row: u32) -> Look {
        let (_, _, side, rise) = self.cells();
        let (u, v) = (side / self.spread.0 as f32, rise / self.spread.1 as f32);
        let (x, y) = (column as f32, row as f32);
        Look { image: self.image, uv: [x * u, y * v, (x + 1.0) * u, (y + 1.0) * v] }
    }
}

/// What a tile shows: a picture, by its place among the pictures of a draw, and the part
/// of it (left, top, right, bottom, from 0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) image: u32,
    pub(crate) uv: [f32; 4],
}

/// What each character of one map draws: its clips' frames, then its legend's cells.
/// Filled again for each map a picture draws, into the room the last one left.
#[derive(Debug)]
pub(crate) struct Kinds {
    ascii: [Option<Look>; 128],
    /// The characters past ASCII, by character.
    other: Vec<(char, Look)>,
}

impl Default for Kinds {
    fn default() -> Self {
        Self { ascii: [None; 128], other: Vec::new() }
    }
}

impl Kinds {
    /// Makes them a map's: each of `clips` (a character and the frame it shows now) first,
    /// then the legend, its first character the picture's first cell and so on, counted
    /// along the picture's rows. The first look a character is given counts, and a place in
    /// the legend past the last cell of the picture draws nothing.
    pub(crate) fn read(
        &mut self,
        legend: &str,
        sheet: &Sheet<'_>,
        clips: impl Iterator<Item = (char, Look)>,
    ) {
        self.ascii = [None; 128];
        self.other.clear();
        for (char, look) in clips {
            self.give(char, look);
        }
        let (across, down, ..) = sheet.cells();
        let cells = across as usize * down as usize;
        for (cell, char) in legend.chars().enumerate().take(cells) {
            self.give(char, sheet.look(cell as u32 % across, cell as u32 / across));
        }
        // A stable sort keeps the first given of a character first, and that one is kept.
        self.other.sort_by_key(|(char, _)| *char);
        self.other.dedup_by_key(|(char, _)| *char);
    }

    fn give(&mut self, char: char, look: Look) {
        match self.ascii.get_mut(char as usize) {
            Some(slot) => {
                slot.get_or_insert(look);
            }
            None => self.other.push((char, look)),
        }
    }

    /// What `char` draws, if anything.
    pub(crate) fn of(&self, char: char) -> Option<Look> {
        match self.ascii.get(char as usize) {
            Some(look) => *look,
            None => self.other.binary_search_by_key(&char, |(char, _)| *char).ok().map(|at| self.other[at].1),
        }
    }
}

/// Where the lines of every map's text are, kept from one draw to the next: finding them
/// reads the whole text, and a large map is mostly out of view. One for its `rows`, one
/// for its `turns`.
#[derive(Debug, Default)]
pub(crate) struct Lines {
    /// The version of the column the lines were found in.
    of: Option<u64>,
    /// For each map, as the world keeps them: where each line starts and ends.
    maps: Vec<Vec<(usize, usize)>>,
    /// For each map, whether its text is all ASCII: a character a byte, so a column is
    /// found without reading the line up to it.
    plain: Vec<bool>,
}

impl Lines {
    /// Makes the lines those of `rows`, every map's text as the world keeps them, at
    /// `version` of that column ([`frost_core::World::version`]): nothing is read while
    /// the version is the one the lines were found at.
    pub(crate) fn keep(&mut self, version: u64, rows: &[String]) {
        if self.of == Some(version) {
            return;
        }
        self.maps.resize_with(rows.len(), Vec::new);
        self.plain.clear();
        for (lines, text) in self.maps.iter_mut().zip(rows) {
            lines.clear();
            lines.extend(found(text));
            self.plain.push(text.is_ascii());
        }
        self.of = Some(version);
    }

    /// The text of the map in a row of the component, `text`, with its lines.
    pub(crate) fn of<'a>(&'a self, row: usize, text: &'a str) -> Text<'a> {
        Text { text, lines: &self.maps[row], plain: self.plain[row] }
    }
}

/// A map's text and where its lines are ([`Lines::of`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Text<'a> {
    pub(crate) text: &'a str,
    pub(crate) lines: &'a [(usize, usize)],
    /// Whether the text is all ASCII.
    pub(crate) plain: bool,
}

impl<'a> Text<'a> {
    /// The characters of its line `line` in the columns `from..to`, each with its column:
    /// a line of ASCII is cut where they start, any other read from its start. None past
    /// its last line.
    fn columns(self, line: usize, from: usize, to: usize) -> impl Iterator<Item = (usize, char)> + 'a {
        let text = self.lines.get(line).map_or("", |&(start, end)| &self.text[start..end]);
        let start = if self.plain { from.min(text.len()) } else { 0 };
        let chars = text[start..].chars().enumerate().map(move |(at, char)| (start + at, char));
        chars.skip(from - start).take(to.saturating_sub(from))
    }
}

/// Where each line of a text starts and ends, as `str::lines` cuts it.
fn found(text: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    let from = text.as_ptr() as usize;
    text.lines().map(move |line| {
        let start = line.as_ptr() as usize - from;
        (start, start + line.len())
    })
}

/// How a cell's `turns` character turns its tile: `1` to `3` that many quarter turns
/// anticlockwise, `4` to `7` mirrored left to right and then turned by that less 4; any
/// other character, as drawn. Mirrored, the turn in radians, and whether it is on its side.
fn turn(char: char) -> (bool, f32, bool) {
    match char.to_digit(8) {
        Some(turn) => (turn >= 4, (turn % 4) as f32 * std::f32::consts::FRAC_PI_2, turn % 2 == 1),
        None => (false, 0.0, false),
    }
}

/// A map's `quad` drawn `by` times larger about `at`, its place: a tile on its side is as
/// much wider as the map is taller.
fn grow(quad: Quad, at: (f32, f32), by: (f32, f32), side: bool) -> Quad {
    if by == (1.0, 1.0) {
        return quad;
    }
    let (w, h) = if side { (by.1, by.0) } else { by };
    Quad {
        x: at.0 + (quad.x - at.0) * by.0,
        y: at.1 + (quad.y - at.1) * by.1,
        w: quad.w * w,
        h: quad.h * h,
        ..quad
    }
}

/// Gives `push` a quad for every tile of `rows` that `kinds` or the terrain draws and that
/// touches `window` (left, bottom, right, top, in the map's units), mirrored and turned as
/// `turns` says of its cell, and drawn `by` times larger about `origin`, the bottom-left
/// corner of the grid. The last line of `rows` is its bottom row, a character a column.
pub(crate) fn layout(
    (rows, turns): (Text<'_>, Text<'_>),
    kinds: &Kinds,
    sheet: Sheet<'_>,
    (origin, by): ((f32, f32), (f32, f32)),
    window: [f32; 4],
    mut push: impl FnMut(Quad),
) {
    let (across, down, side, rise) = sheet.cells();
    if across == 0 || down == 0 {
        return;
    }
    // A cell turned a quarter is drawn as wide as a cell is tall: one just out of the
    // window may show over its edge, so a map with turns asks with that much to spare.
    let spare = if turns.lines.is_empty() { 0.0 } else { (side - rise).abs() / 2.0 };
    let [left, bottom, right, top] =
        [window[0] - spare, window[1] - spare, window[2] + spare, window[3] + spare];
    // The columns that touch the window, the same for every row.
    let first = ((left - origin.0) / side).floor().max(0.0) as usize;
    let last = ((right - origin.0) / side).ceil().max(0.0) as usize;
    // The rows that can touch the window, counted from the bottom with one to spare
    // each way for the rounding: which of them do is asked of each, below.
    let count = rows.lines.len();
    let above = ((top - origin.1) / rise).ceil().max(0.0) as usize;
    let below = ((bottom - origin.1) / rise).floor().max(0.0) as usize;
    let range = count.saturating_sub(above.saturating_add(2))..count.saturating_sub(below.saturating_sub(1));
    // A map whose picture has a corner set: its tiles on the points between cells.
    #[cfg(feature = "terrain")]
    if let Some(picked) = sheet.terrain.filter(|picked| picked.corners) {
        points(picked, (across, down, side, rise), &sheet, origin, window, &mut |quad| {
            push(grow(quad, origin, by, false))
        });
    }
    for line in range {
        let floor = origin.1 + (count - 1 - line) as f32 * rise;
        if floor >= top || floor + rise <= bottom {
            continue;
        }
        let mut turned = turns.columns(line, first, last);
        for (column, char) in rows.columns(line, first, last) {
            let turn = turned.next().map_or((false, 0.0, false), |(_, char)| turn(char));
            let look = match kinds.of(char) {
                Some(look) => look,
                // A terrain's cell: the tile its neighbours call for (`terrain.rs`).
                #[cfg(feature = "terrain")]
                None => {
                    let Some(picked) = sheet.terrain.filter(|picked| !picked.corners) else { continue };
                    let tile = picked.at(column, line);
                    let (x, y) = (tile & 0xffff, tile >> 16);
                    if tile == crate::picked::NONE || x >= across || y >= down {
                        continue;
                    }
                    sheet.look(x, y)
                }
                #[cfg(not(feature = "terrain"))]
                None => continue,
            };
            let [l, t, r, b] = look.uv;
            let quad = Quad {
                image: Some(look.image),
                uv: if turn.0 { [r, t, l, b] } else { look.uv },
                rotation: turn.1,
                ..Quad::flat(
                    origin.0 + (column as f32 + 0.5) * side,
                    floor + rise / 2.0,
                    side,
                    rise,
                    Color::rgb(0xffffff),
                )
            };
            push(grow(quad, origin, by, turn.2));
        }
    }
}

/// A corner set's tiles (`match = "corners"`): one on each point where four cells meet
/// that has a terrain at a corner, centred on the point and cut to the map, so the map
/// covers its cells exactly; `cells` is the picture's columns and rows and a tile's width
/// and height.
#[cfg(feature = "terrain")]
fn points(
    picked: &crate::picked::Picked,
    cells: (u32, u32, f32, f32),
    sheet: &Sheet<'_>,
    origin: (f32, f32),
    window: [f32; 4],
    push: &mut impl FnMut(Quad),
) {
    let (across, down, side, rise) = cells;
    let (u, v, image) = (side / sheet.spread.0 as f32, rise / sheet.spread.1 as f32, sheet.image);
    let [left, bottom, right, top] = window;
    let (wide, high) = (picked.widest, picked.count);
    let map = [origin.0, origin.1, origin.0 + wide as f32 * side, origin.1 + high as f32 * rise];
    // The points that can touch the window, with one to spare each way; whether each does
    // is asked of it below. A point's line is the line below it, counted from the top.
    let first = ((left - origin.0) / side - 1.0).floor().max(0.0) as usize;
    let last = (((right - origin.0) / side + 1.0).ceil().max(0.0) as usize).min(wide);
    let lowest = ((bottom - origin.1) / rise - 1.0).floor().max(0.0) as usize;
    let highest = (((top - origin.1) / rise + 1.0).ceil().max(0.0) as usize).min(high);
    for up in (lowest..=highest).rev() {
        let line = high - up;
        let y = origin.1 + up as f32 * rise;
        let (y0, y1) = ((y - rise / 2.0).max(map[1]), (y + rise / 2.0).min(map[3]));
        if y0 >= y1 || y0 >= top || y1 <= bottom {
            continue;
        }
        for column in first..=last {
            let x = origin.0 + column as f32 * side;
            let (x0, x1) = ((x - side / 2.0).max(map[0]), (x + side / 2.0).min(map[2]));
            if x0 >= x1 || x0 >= right || x1 <= left {
                continue;
            }
            let tile = picked.at(column, line);
            let (cell_x, cell_y) = (tile & 0xffff, tile >> 16);
            if tile == crate::picked::NONE || cell_x >= across || cell_y >= down {
                continue;
            }
            // The part of the tile inside the map: halves and quarters, exact in floats.
            let (cell_x, cell_y) = (cell_x as f32, cell_y as f32);
            let (from_left, from_top) = ((x0 - (x - side / 2.0)) / side, ((y + rise / 2.0) - y1) / rise);
            let (to_left, to_top) = ((x1 - (x - side / 2.0)) / side, ((y + rise / 2.0) - y0) / rise);
            push(Quad {
                image: Some(image),
                uv: [
                    (cell_x + from_left) * u,
                    (cell_y + from_top) * v,
                    (cell_x + to_left) * u,
                    (cell_y + to_top) * v,
                ],
                ..Quad::flat((x0 + x1) / 2.0, (y0 + y1) / 2.0, x1 - x0, y1 - y0, Color::rgb(0xffffff))
            });
        }
    }
}

/// [`layout`] of a map at the origin, unturned and unscaled, drawn from `legend` alone.
#[cfg(test)]
pub(crate) fn laid(
    rows: &str,
    lines: &[(usize, usize)],
    legend: &str,
    sheet: Sheet<'_>,
    window: [f32; 4],
    push: impl FnMut(Quad),
) {
    let mut kinds = Kinds::default();
    kinds.read(legend, &sheet, std::iter::empty());
    let map =
        (Text { text: rows, lines, plain: rows.is_ascii() }, Text { text: "", lines: &[], plain: true });
    layout(map, &kinds, sheet, ((0.0, 0.0), (1.0, 1.0)), window, push);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: Sheet = Sheet {
        image: 3,
        width: 32,
        height: 16,
        spread: (32, 16),
        tile: 16,
        tall: 0,
        #[cfg(feature = "terrain")]
        terrain: None,
        #[cfg(not(feature = "terrain"))]
        terrain: std::marker::PhantomData,
    };
    const ALL: [f32; 4] = [-1e6, -1e6, 1e6, 1e6];

    /// The quads of a map of `rows` turned as `turns` says, drawn from `legend`.
    fn drawn(
        rows: &str,
        turns: &str,
        legend: &str,
        sheet: Sheet,
        origin: (f32, f32),
        window: [f32; 4],
    ) -> Vec<Quad> {
        let (lines, turned): (Vec<_>, Vec<_>) = (found(rows).collect(), found(turns).collect());
        fn text<'a>(text: &'a str, lines: &'a [(usize, usize)]) -> Text<'a> {
            Text { text, lines, plain: text.is_ascii() }
        }
        let mut kinds = Kinds::default();
        kinds.read(legend, &sheet, std::iter::empty());
        let mut quads = Vec::new();
        let map = (text(rows, &lines), text(turns, &turned));
        layout(map, &kinds, sheet, (origin, (1.0, 1.0)), window, |quad| quads.push(quad));
        quads
    }

    fn centres(rows: &str, legend: &str, sheet: Sheet, window: [f32; 4]) -> Vec<(f32, f32)> {
        let at = |quads: Vec<Quad>| quads.into_iter().map(|quad| (quad.x, quad.y)).collect::<Vec<_>>();
        let seen = at(drawn(rows, "", legend, sheet, (0.0, 0.0), window));
        // Every row asked, as before the rows out of view were stepped over: the same.
        let mut all = Vec::new();
        for (line, text) in rows.lines().enumerate() {
            let up = (rows.lines().count() - 1 - line) as f32
                * if sheet.tall == 0 { sheet.tile } else { sheet.tall } as f32;
            all.extend(at(drawn(text, "", legend, sheet, (0.0, up), window)));
        }
        assert_eq!(seen, all);
        seen
    }

    #[test]
    fn rows_may_differ_in_length_and_the_window_cuts_rows_and_columns() {
        let rows = "#\n\n###\n##";
        // Four lines: the top one is row 3 from the bottom, the empty one draws nothing.
        assert_eq!(
            centres(rows, "#", SHEET, ALL),
            [(8.0, 56.0), (8.0, 24.0), (24.0, 24.0), (40.0, 24.0), (8.0, 8.0), (24.0, 8.0)]
        );
        // A window over the second column of the two lower rows only. A tile that only
        // touches the window's edge is outside it.
        assert_eq!(centres(rows, "#", SHEET, [16.0, 0.0, 32.0, 32.0]), [(24.0, 24.0), (24.0, 8.0)]);
        assert_eq!(centres(rows, "#", SHEET, [20.0, 4.0, 21.0, 5.0]), [(24.0, 8.0)]);
        assert!(centres(rows, "#", SHEET, [-64.0, 0.0, 0.0, 64.0]).is_empty(), "left of the map");
        // A line break of either kind ends a row.
        assert_eq!(centres("#\r\n#\r\n", "#", SHEET, ALL), [(8.0, 24.0), (8.0, 8.0)]);
    }

    #[test]
    fn a_legend_longer_than_the_picture_and_a_cell_size_that_fits_nothing_draw_nothing() {
        // Two cells in the picture: the third character of the legend has none.
        assert_eq!(centres("abc", "abc", SHEET, ALL), [(8.0, 8.0), (24.0, 8.0)]);
        assert_eq!(
            centres("aa", "aa", SHEET, ALL).len(),
            2,
            "a character twice in the legend is its first place"
        );
        for tile in [0, -16, 64] {
            assert!(centres("a", "a", Sheet { tile, ..SHEET }, ALL).is_empty(), "{tile}");
        }
        assert!(centres("a", "a", Sheet { tall: -8, ..SHEET }, ALL).is_empty());
    }

    #[test]
    fn tiles_need_not_be_square() {
        // Cells 16 wide and 8 tall: the picture holds two rows of two, and a row of the
        // map is 8 units high.
        let wide = Sheet { tall: 8, ..SHEET };
        let quads: Vec<_> = drawn("ab\ncd", "", "abcd", wide, (0.0, 0.0), ALL)
            .into_iter()
            .map(|quad| (quad.x, quad.y, quad.w, quad.h, quad.uv))
            .collect();
        assert_eq!(
            quads,
            [
                (8.0, 12.0, 16.0, 8.0, [0.0, 0.0, 0.5, 0.5]),
                (24.0, 12.0, 16.0, 8.0, [0.5, 0.0, 1.0, 0.5]),
                (8.0, 4.0, 16.0, 8.0, [0.0, 0.5, 0.5, 1.0]),
                (24.0, 4.0, 16.0, 8.0, [0.5, 0.5, 1.0, 1.0]),
            ]
        );
        // The window cuts rows by their own height.
        assert_eq!(centres("ab\ncd", "abcd", wide, [0.0, 8.0, 16.0, 16.0]), [(8.0, 12.0)]);
    }

    #[test]
    fn a_window_anywhere_over_a_tall_map_finds_the_rows_a_look_at_every_row_finds() {
        let rows = "ab\n".repeat(300);
        for (bottom, top) in [
            (-50.0, -1.0),
            (-8.0, 8.0),
            (0.0, 16.0),
            (15.9, 16.1),
            (1000.5, 1100.0),
            (4790.0, 4801.0),
            (4800.0, 9e9),
            (-1e9, 1e9),
        ] {
            centres(&rows, "ab", SHEET, [0.0, bottom, 32.0, top]);
        }
        assert_eq!(
            centres(&rows, "ab", SHEET, [0.0, 1000.5, 16.0, 1030.0]),
            [(8.0, 1032.0), (8.0, 1016.0), (8.0, 1000.0)]
        );
    }

    #[test]
    fn lines_are_found_again_only_when_the_rows_are_another_version() {
        let mut lines = Lines::default();
        lines.keep(7, &["ab\r\ncd\n".to_owned(), String::new(), "x\u{e9}".to_owned()]);
        let of = |row| lines.of(row, "").lines.to_vec();
        assert_eq!((of(0), of(1), of(2)), (vec![(0, 2), (4, 6)], vec![], vec![(0, 3)]));
        assert_eq!((lines.of(0, "").plain, lines.of(2, "").plain), (true, false), "a character past ASCII");
        lines.keep(7, &["never read".to_owned()]);
        assert_eq!(lines.of(2, "").lines, [(0, 3)]);
        lines.keep(8, &["one".to_owned()]);
        assert_eq!(lines.of(0, "").lines, [(0, 3)]);
    }

    #[test]
    fn a_legend_and_rows_past_ascii_draw_a_character_a_cell() {
        // A picture of 8 by 2 cells of 4 pixels: sixteen kinds, half of them past ASCII.
        let sheet = Sheet { width: 32, height: 8, spread: (32, 8), tile: 4, ..SHEET };
        let legend = "ab\u{e9}\u{3b1}\u{3b2}cd\u{1f332}\u{4e00}efgh\u{5c71}\u{6c34}\u{706b}";
        let cell = |quad: &Quad| ((quad.uv[0] * 8.0) as u32 + 8 * (quad.uv[1] * 2.0) as u32, quad.x as u32);
        let cells: Vec<_> = drawn("\u{6c34}a\u{3b1}x\u{1f332}\u{706b}", "", legend, sheet, (0.0, 0.0), ALL)
            .iter()
            .map(cell)
            .collect();
        // Each in its own column, whatever its length in bytes; `x` is not in the legend.
        assert_eq!(cells, [(14, 2), (0, 6), (3, 10), (7, 18), (15, 22)]);
        // A window cuts a line past ASCII by its characters too.
        let cut: Vec<_> = drawn(
            "\u{6c34}a\u{3b1}x\u{1f332}\u{706b}",
            "",
            legend,
            sheet,
            (0.0, 0.0),
            [5.0, -1.0, 15.0, 1.0],
        )
        .iter()
        .map(cell)
        .collect();
        assert_eq!(cut, [(0, 6), (3, 10)]);
        // The first place of a character counts, past ASCII as in it.
        let twice: Vec<_> =
            drawn("\u{3b1}", "", "\u{3b1}\u{3b1}a", sheet, (0.0, 0.0), ALL).iter().map(cell).collect();
        assert_eq!(twice, [(0, 2)]);
    }

    #[test]
    fn turns_mirror_and_turn_a_cell_and_any_other_character_leaves_it() {
        let turns = "01234567.x";
        let quads = drawn("##########", turns, "#", SHEET, (0.0, 0.0), ALL);
        let quarter = std::f32::consts::FRAC_PI_2;
        let (plain, mirrored) = ([0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.0, 1.0]);
        let seen: Vec<_> = quads.iter().map(|quad| (quad.uv, quad.rotation)).collect();
        assert_eq!(
            seen,
            [
                (plain, 0.0),
                (plain, quarter),
                (plain, 2.0 * quarter),
                (plain, 3.0 * quarter),
                (mirrored, 0.0),
                (mirrored, quarter),
                (mirrored, 2.0 * quarter),
                (mirrored, 3.0 * quarter),
                (plain, 0.0),
                (plain, 0.0),
            ]
        );
        // A turns line shorter than its row leaves the rest; a window keeps each in its cell.
        let short = drawn("###", "4", "#", SHEET, (0.0, 0.0), ALL);
        assert_eq!(short.iter().map(|quad| quad.uv).collect::<Vec<_>>(), [mirrored, plain, plain]);
        let cut = drawn("###", "\u{e9}24", "#", SHEET, (0.0, 0.0), [20.0, 0.0, 48.0, 16.0]);
        assert_eq!(
            cut.iter().map(|quad| (quad.x, quad.rotation)).collect::<Vec<_>>(),
            [(24.0, 2.0 * quarter), (40.0, 0.0)]
        );
        assert_eq!(cut[1].uv, mirrored);
    }

    #[test]
    fn a_tall_cell_turned_a_quarter_is_drawn_where_it_shows_past_its_cell() {
        // Cells 16 wide and 32 tall; the second turned a quarter, 32 wide about x = 24.
        let tall = Sheet { tall: 32, height: 32, spread: (32, 32), ..SHEET };
        let window = [0.0, 0.0, 12.0, 32.0];
        assert_eq!(drawn("##", "", "#", tall, (0.0, 0.0), window).len(), 1, "unturned: its cell alone");
        let turned = drawn("##", ".1", "#", tall, (0.0, 0.0), window);
        assert_eq!(turned.len(), 2, "turned, it reaches x = 8, in the window");
        assert_eq!((turned[1].x, turned[1].w, turned[1].h), (24.0, 16.0, 32.0));
    }

    #[test]
    fn a_map_s_clips_are_read_as_written_and_the_rest_named() {
        let read: Vec<_> = entries(" ~ = water,*=torch, , bad, =x, a=, \u{6c34}= well ").collect();
        assert_eq!(
            read,
            [
                Ok(('~', "water")),
                Ok(('*', "torch")),
                Err("bad"),
                Err("=x"),
                Err("a="),
                Ok(('\u{6c34}', "well"))
            ]
        );
    }

    #[test]
    fn a_character_of_a_clip_shows_its_frame_of_the_step_turned_as_its_cell_says() {
        use frost_core::Value;
        let mut world = World::new();
        let mut r = Renderer::new(&mut world).unwrap();
        // Two cells of 16: the clip plays one then the other, two frames a second.
        r.set_image("tiles.png", 32, 16, vec![255; 32 * 16 * 4]).unwrap();
        let frames = vec![crate::Leaf::Part([0, 0, 16, 16]), crate::Leaf::Part([16, 0, 16, 16])];
        r.set_flipbook("water", crate::Flipbook { image: String::new(), frames, fps: 2.0, looped: true });
        let map = world.spawn();
        world.insert(map, r.transform).unwrap();
        world.insert(map, r.tilemap).unwrap();
        let text = |value: &str| Value::Str(value.to_owned());
        // `~` plays the clip, and is in the legend too: the clip counts. `#` is the legend's.
        for (field, value) in
            [("image", "tiles.png"), ("legend", "~#"), ("rows", "~#~"), ("clips", "~ = water")]
        {
            world.set(map, r.tilemap, field, text(value)).unwrap();
        }
        world.set(map, r.tilemap, "turns", text("..4")).unwrap();
        let view = frost_gfx::Camera { left: 0.0, right: 64.0, bottom: 0.0, top: 32.0 };
        let (first, second) = ([0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 1.0, 1.0]);
        let mirrored = |[l, t, r, b]: [f32; 4]| [r, t, l, b];
        let seen = |r: &mut Renderer, world: &World, clock: f32| {
            r.set_clock(clock);
            r.batch(world, view);
            r.quads.iter().map(|quad| quad.uv).collect::<Vec<_>>()
        };
        assert_eq!(seen(&mut r, &world, 0.0), [first, second, mirrored(first)]);
        // Half a second on, the world as it was: the second frame, and not the batch kept.
        assert_eq!(seen(&mut r, &world, 0.5), [second, second, mirrored(second)]);
        assert_eq!(seen(&mut r, &world, 1.25), [first, second, mirrored(first)], "round again");
        assert_eq!(r.missing_tile_clip(&world), None);
        world.set(map, r.tilemap, "clips", text("~ = water, * = lava")).unwrap();
        assert_eq!(r.missing_tile_clip(&world), Some((map, "lava", true)));
        world.set(map, r.tilemap, "clips", text("~water")).unwrap();
        assert_eq!(r.missing_tile_clip(&world), Some((map, "~water", false)));
        // A clip the map does not draw by: its character draws its legend's cell.
        assert_eq!(seen(&mut r, &world, 0.5), [first, second, mirrored(first)]);
        assert_eq!(r.flipbook_names(), ["water"]);
    }

    /// A tile draws a frame whole over its cell: a clip of atlas frames one of which the
    /// atlas keeps turned or trimmed is found as the game loads, not drawn askew.
    #[test]
    fn a_clip_of_a_turned_or_trimmed_atlas_frame_is_no_tile_s() {
        use crate::{Flipbook, Framed, Leaf};
        let mut world = World::new();
        let mut r = Renderer::new(&mut world).unwrap();
        let map = world.spawn();
        world.insert(map, r.tilemap).unwrap();
        for (field, value) in [("image", "tiles"), ("rows", "~"), ("clips", "~ = flow")] {
            world.set(map, r.tilemap, field, frost_core::Value::Str(value.to_owned())).unwrap();
        }
        let frames = vec![Leaf::Frame("a".into()), Leaf::Frame("b".into())];
        r.set_flipbook("flow", Flipbook { image: String::new(), frames, fps: 2.0, looped: true });
        let atlas = |b: Framed| [("a".to_owned(), Framed::whole([0, 0, 16, 16])), ("b".to_owned(), b)];
        r.set_frames("tiles", atlas(Framed::whole([16, 0, 16, 16])));
        assert_eq!(r.unwhole_tile_clip(&world), None, "whole frames are tiles");
        r.set_frames("tiles", atlas(Framed { turned: true, ..Framed::whole([16, 0, 16, 16]) }));
        assert_eq!(r.unwhole_tile_clip(&world), Some((map, "flow", "b")), "turned");
        r.set_frames("tiles", atlas(Framed { source: [2, 0, 16, 16], ..Framed::whole([16, 0, 14, 16]) }));
        assert_eq!(r.unwhole_tile_clip(&world), Some((map, "flow", "b")), "trimmed");
    }
}
