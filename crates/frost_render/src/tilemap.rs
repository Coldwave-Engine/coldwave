//! Tilemaps: a grid of characters turned into one quad a tile.

use frost_gfx::{Color, Quad};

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

/// Where the lines of every map's `rows` are in its text, kept from one draw to the
/// next: finding them reads the whole text, and a large map is mostly out of view.
#[derive(Debug, Default)]
pub(crate) struct Lines {
    /// The version of the `rows` column the lines were found in.
    of: Option<u64>,
    /// For each map, as the world keeps them: where each line starts and ends.
    maps: Vec<Vec<(usize, usize)>>,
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
        for (lines, text) in self.maps.iter_mut().zip(rows) {
            lines.clear();
            lines.extend(found(text));
        }
        self.of = Some(version);
    }

    /// The lines of the map in a row of the component.
    pub(crate) fn of(&self, row: usize) -> &[(usize, usize)] {
        &self.maps[row]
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

/// Gives `push` a quad for every tile of `rows` that `legend` names and that touches
/// `window` (left, bottom, right, top, in the map's units). `origin` is the bottom-left
/// corner of the grid; the last line of `rows` is its bottom row, and `lines` is where
/// each line of it is ([`Lines`]). A character is looked up by its byte, so the legend
/// and the rows are ASCII.
pub(crate) fn layout(
    rows: &str,
    lines: &[(usize, usize)],
    legend: &str,
    sheet: Sheet<'_>,
    origin: (f32, f32),
    window: [f32; 4],
    mut push: impl FnMut(Quad),
) {
    let tall = if sheet.tall == 0 { sheet.tile } else { sheet.tall };
    let across = if sheet.tile > 0 { sheet.width / sheet.tile as u32 } else { 0 };
    let down = if tall > 0 { sheet.height / tall as u32 } else { 0 };
    if across == 0 || down == 0 {
        return;
    }
    // The cell each byte draws. The first place a character has in the legend counts,
    // and a place past the last cell of the picture draws nothing.
    let mut cells = [None; 256];
    for (cell, byte) in legend.bytes().enumerate().take((across * down) as usize) {
        cells[usize::from(byte)].get_or_insert(cell as u32);
    }
    let (side, rise) = (sheet.tile as f32, tall as f32);
    let (u, v) = (side / sheet.spread.0 as f32, rise / sheet.spread.1 as f32);
    let [left, bottom, right, top] = window;
    // The columns that touch the window, the same for every row.
    let first = ((left - origin.0) / side).floor().max(0.0) as usize;
    let last = ((right - origin.0) / side).ceil().max(0.0) as usize;
    // The rows that can touch the window, counted from the bottom with one to spare
    // each way for the rounding: which of them do is asked of each, below.
    let count = lines.len();
    let above = ((top - origin.1) / rise).ceil().max(0.0) as usize;
    let below = ((bottom - origin.1) / rise).floor().max(0.0) as usize;
    let range = count.saturating_sub(above.saturating_add(2))..count.saturating_sub(below.saturating_sub(1));
    // A map whose picture has a corner set: its tiles on the points between cells.
    #[cfg(feature = "terrain")]
    if let Some(picked) = sheet.terrain.filter(|picked| picked.corners) {
        points(picked, (across, down, side, rise, u, v, sheet.image), origin, window, &mut push);
    }
    for line in range {
        let floor = origin.1 + (count - 1 - line) as f32 * rise;
        if floor >= top || floor + rise <= bottom {
            continue;
        }
        let (start, end) = lines[line];
        let text = &rows.as_bytes()[start..end];
        for column in first..last.min(text.len()) {
            let (cell_x, cell_y) = match cells[usize::from(text[column])] {
                Some(cell) => ((cell % across) as f32, (cell / across) as f32),
                // A terrain's cell: the tile its neighbours call for (`terrain.rs`).
                #[cfg(feature = "terrain")]
                None => {
                    let Some(picked) = sheet.terrain.filter(|picked| !picked.corners) else { continue };
                    let tile = picked.at(column, line);
                    let (x, y) = (tile & 0xffff, tile >> 16);
                    if tile == crate::picked::NONE || x >= across || y >= down {
                        continue;
                    }
                    (x as f32, y as f32)
                }
                #[cfg(not(feature = "terrain"))]
                None => continue,
            };
            push(Quad {
                image: Some(sheet.image),
                uv: [cell_x * u, cell_y * v, (cell_x + 1.0) * u, (cell_y + 1.0) * v],
                ..Quad::flat(
                    origin.0 + (column as f32 + 0.5) * side,
                    floor + rise / 2.0,
                    side,
                    rise,
                    Color::rgb(0xffffff),
                )
            });
        }
    }
}

/// A corner set's tiles (`match = "corners"`): one on each point where four cells meet
/// that has a terrain at a corner, centred on the point and cut to the map, so the map
/// covers its cells exactly; `sheet` is the picture's columns and rows, a tile's width and
/// height, a cell's share of the picture across and down, and the picture's place.
#[cfg(feature = "terrain")]
fn points(
    picked: &crate::picked::Picked,
    sheet: (u32, u32, f32, f32, f32, f32, u32),
    origin: (f32, f32),
    window: [f32; 4],
    push: &mut impl FnMut(Quad),
) {
    let (across, down, side, rise, u, v, image) = sheet;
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

    fn centres(rows: &str, legend: &str, sheet: Sheet, window: [f32; 4]) -> Vec<(f32, f32)> {
        let mut seen = Vec::new();
        let lines: Vec<_> = found(rows).collect();
        layout(rows, &lines, legend, sheet, (0.0, 0.0), window, |quad| seen.push((quad.x, quad.y)));
        // Every row asked, as before the rows out of view were stepped over: the same.
        let mut all = Vec::new();
        for (line, text) in rows.lines().enumerate() {
            let one: Vec<_> = found(text).collect();
            let up = (rows.lines().count() - 1 - line) as f32
                * if sheet.tall == 0 { sheet.tile } else { sheet.tall } as f32;
            layout(text, &one, legend, sheet, (0.0, up), window, |quad| all.push((quad.x, quad.y)));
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
        let mut quads = Vec::new();
        let lines: Vec<_> = found("ab\ncd").collect();
        layout("ab\ncd", &lines, "abcd", wide, (0.0, 0.0), ALL, |quad| {
            quads.push((quad.x, quad.y, quad.w, quad.h, quad.uv))
        });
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
        lines.keep(7, &["ab\r\ncd\n".to_owned(), String::new(), "x".to_owned()]);
        assert_eq!((lines.of(0), lines.of(1), lines.of(2)), (&[(0, 2), (4, 6)][..], &[][..], &[(0, 1)][..]));
        lines.keep(7, &["never read".to_owned()]);
        assert_eq!(lines.of(2), [(0, 1)]);
        lines.keep(8, &["one".to_owned()]);
        assert_eq!(lines.of(0), [(0, 3)]);
    }
}
