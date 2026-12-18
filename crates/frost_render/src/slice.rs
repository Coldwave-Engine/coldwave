//! A sprite cut in nine: corners that keep their size, edges that stretch one way and a
//! middle that stretches both, so one small picture frames a panel of any size.

/// One of the nine pieces, placed from the sprite's centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cell {
    /// The piece's centre, in units right of and above the sprite's centre.
    pub offset: (f32, f32),
    /// Its width and height, in units.
    pub size: (f32, f32),
    /// The part of the image it shows: left, top, right, bottom, as fractions.
    pub uv: [f32; 4],
}

/// What is cut: a part of an image, and how it is shown.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cut {
    /// The width and height the whole sprite is drawn at, in units.
    pub size: (f32, f32),
    /// The part of the image the sprite shows: left, top, width, height, in pixels.
    pub part: [f32; 4],
    /// The image's width and height on the device, in pixels ([`crate::pictures::Picture::spread`]).
    pub image: (f32, f32),
    /// How many pixels of the part's left, right, top and bottom are borders. A border
    /// is drawn one unit a pixel; borders wider together than the sprite are shrunk to
    /// share it.
    pub borders: [f32; 4],
    /// Whether the sprite is mirrored left to right, and top to bottom.
    pub flip: (bool, bool),
}

/// Calls `emit` with each piece that has a size, row by row from the top left.
pub(crate) fn cells(cut: Cut, mut emit: impl FnMut(Cell)) {
    let [left, top, w, h] = cut.part;
    let [l, r, t, b] = cut.borders.map(|border| border.max(0.0));
    // Borders never overlap inside the picture.
    let (l, r) = (l.min(w), r.min((w - l).max(0.0)));
    let (t, b) = (t.min(h), b.min((h - t).max(0.0)));
    let line = |near: f32, far: f32, start: f32, length: f32, whole: f32, shown: f32, flip: bool| {
        let fit = if near + far > shown && near + far > 0.0 { shown / (near + far) } else { 1.0 };
        let mut marks = [start, start + near, start + length - far, start + length].map(|at| at / whole);
        let (mut first, mut last) = (near * fit, far * fit);
        if flip {
            marks.reverse();
            std::mem::swap(&mut first, &mut last);
        }
        ([-shown / 2.0, -shown / 2.0 + first, shown / 2.0 - last, shown / 2.0], marks)
    };
    let (xs, us) = line(l, r, left, w, cut.image.0, cut.size.0, cut.flip.0);
    // Down the picture is down the sprite: the first row is the top one, at +y.
    let (ys, vs) = line(t, b, top, h, cut.image.1, cut.size.1, cut.flip.1);
    for row in 0..3 {
        for column in 0..3 {
            let size = (xs[column + 1] - xs[column], ys[row + 1] - ys[row]);
            if size.0 > 0.0 && size.1 > 0.0 {
                emit(Cell {
                    offset: ((xs[column] + xs[column + 1]) / 2.0, -(ys[row] + ys[row + 1]) / 2.0),
                    size,
                    uv: [us[column], vs[row], us[column + 1], vs[row + 1]],
                });
            }
        }
    }
}

/// The middle of a part of a picture cut to a box's shape, so that the picture fills the
/// box without being stretched (`Sprite.cover`). A box without a size keeps the part.
pub(crate) fn covered([left, top, w, h]: [f32; 4], (box_w, box_h): (f32, f32)) -> [f32; 4] {
    if box_w <= 0.0 || box_h <= 0.0 || w <= 0.0 || h <= 0.0 {
        return [left, top, w, h];
    }
    let fits = w / h;
    let wants = box_w / box_h;
    if fits > wants {
        let cut = h * wants;
        [left + (w - cut) / 2.0, top, cut, h]
    } else {
        let cut = w / wants;
        [left, top + (h - cut) / 2.0, w, cut]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(cut: Cut) -> Vec<Cell> {
        let mut found = Vec::new();
        cells(cut, |cell| found.push(cell));
        found
    }

    /// A 16 by 16 picture with borders of 4, shown 40 wide and 24 high.
    const PANEL: Cut = Cut {
        size: (40.0, 24.0),
        part: [0.0, 0.0, 16.0, 16.0],
        image: (16.0, 16.0),
        borders: [4.0; 4],
        flip: (false, false),
    };

    #[test]
    fn corners_keep_their_size_edges_stretch_one_way_and_the_middle_both() {
        let found = all(PANEL);
        assert_eq!(found.len(), 9);
        let (corner, top, middle) = (found[0], found[1], found[4]);
        assert_eq!(corner, Cell { offset: (-18.0, 10.0), size: (4.0, 4.0), uv: [0.0, 0.0, 0.25, 0.25] });
        assert_eq!(top, Cell { offset: (0.0, 10.0), size: (32.0, 4.0), uv: [0.25, 0.0, 0.75, 0.25] });
        assert_eq!(middle, Cell { offset: (0.0, 0.0), size: (32.0, 16.0), uv: [0.25, 0.25, 0.75, 0.75] });
        assert_eq!(found[8].offset, (18.0, -10.0), "the last is the bottom right corner");
        let area: f32 = found.iter().map(|cell| cell.size.0 * cell.size.1).sum();
        assert_eq!(area, 40.0 * 24.0, "the nine cover the sprite and no more");
    }

    #[test]
    fn a_part_of_a_sheet_unequal_borders_and_none() {
        // The right half of a 32 by 16 sheet; 2 on the left, 6 on the right, none above.
        let cut = Cut {
            part: [16.0, 0.0, 16.0, 16.0],
            image: (32.0, 16.0),
            borders: [2.0, 6.0, 0.0, 4.0],
            ..PANEL
        };
        let found = all(cut);
        assert_eq!(found.len(), 6, "no top border: two rows");
        assert_eq!(found[0], Cell { offset: (-19.0, 2.0), size: (2.0, 20.0), uv: [0.5, 0.0, 0.5625, 0.75] });
        assert_eq!(found[2].uv, [0.8125, 0.0, 1.0, 0.75]);
        // No borders at all is the one quad a plain sprite is.
        let plain = all(Cut { borders: [0.0; 4], ..PANEL });
        assert_eq!(plain, [Cell { offset: (0.0, 0.0), size: (40.0, 24.0), uv: [0.0, 0.0, 1.0, 1.0] }]);
    }

    #[test]
    fn a_flip_mirrors_the_pieces_and_borders_too_wide_share_the_sprite() {
        let cut = Cut { borders: [2.0, 6.0, 4.0, 4.0], flip: (true, false), ..PANEL };
        let found = all(cut);
        // The picture's right border, 6 wide, is now on the left, mirrored.
        assert_eq!(found[0], Cell { offset: (-17.0, 10.0), size: (6.0, 4.0), uv: [1.0, 0.0, 0.625, 0.25] });
        assert_eq!(found[2].size, (2.0, 4.0));

        // 4 and 4 of border in a sprite 6 wide: 3 each, and no middle column.
        let narrow = all(Cut { size: (6.0, 24.0), ..PANEL });
        assert_eq!(narrow.len(), 6);
        assert_eq!((narrow[0].size, narrow[1].size), ((3.0, 4.0), (3.0, 4.0)));
        // Borders larger than the picture cannot overlap in it.
        let greedy = all(Cut { borders: [12.0, 12.0, 0.0, 0.0], ..PANEL });
        assert_eq!(greedy.iter().map(|cell| cell.uv[2]).fold(0.0, f32::max), 1.0);
        assert!(greedy.iter().all(|cell| cell.uv[0] <= cell.uv[2]));
    }
}
