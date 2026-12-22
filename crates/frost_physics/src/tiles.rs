//! A tilemap's solid tiles as a few outlines instead of a box a tile.
//!
//! A row of tiles as separate boxes has a seam at every tile, and a box or a character
//! sliding along it catches on the seams. The outline of the whole solid region has
//! none, and is a handful of points where the boxes would be thousands.
//!
//! Everything here is whole numbers of tiles: corner `(0, 0)` is the bottom-left corner
//! of the map's bottom-left tile, x grows to the right and y up.

/// A corner of the tile grid.
pub(crate) type Corner = (i32, i32);

/// The map as a grid, bottom row first: which tiles are of the wanted kind.
struct Grid {
    rows: Vec<Vec<bool>>,
}

impl Grid {
    /// Reads `rows` (one line a row, the top row first, a character a tile) and marks the
    /// tiles whose character is in `wanted`.
    fn read(rows: &str, wanted: &str) -> Self {
        let mut rows: Vec<Vec<bool>> =
            rows.lines().map(|line| line.chars().map(|tile| wanted.contains(tile)).collect()).collect();
        rows.reverse();
        Self { rows }
    }

    fn at(&self, column: i32, row: i32) -> bool {
        let line = usize::try_from(row).ok().and_then(|row| self.rows.get(row));
        line.zip(usize::try_from(column).ok())
            .and_then(|(line, column)| line.get(column))
            .copied()
            .unwrap_or(false)
    }
}

/// The outlines of the tiles of `rows` whose character is in `solid`: closed loops of
/// corners with the solid tiles on the left of the way round, so the outside of a block
/// runs anticlockwise and the edge of a hole in it clockwise. Corners where an outline
/// goes straight on are left out. Two blocks that touch only at a corner are two loops.
/// The loops come in one fixed order for one map.
pub(crate) fn outlines(rows: &str, solid: &str) -> Vec<Vec<Corner>> {
    let grid = Grid::read(rows, solid);
    // Every side of a solid tile that faces a tile that is not, walked with the solid
    // tile on the left.
    let mut edges: Vec<(Corner, Corner)> = Vec::new();
    for (row, line) in grid.rows.iter().enumerate() {
        for column in (0..line.len()).filter(|&column| line[column]) {
            let (c, r) = (column as i32, row as i32);
            let sides = [
                (grid.at(c, r - 1), (c, r), (c + 1, r)),
                (grid.at(c + 1, r), (c + 1, r), (c + 1, r + 1)),
                (grid.at(c, r + 1), (c + 1, r + 1), (c, r + 1)),
                (grid.at(c - 1, r), (c, r + 1), (c, r)),
            ];
            edges.extend(sides.into_iter().filter(|(covered, ..)| !covered).map(|(_, from, to)| (from, to)));
        }
    }
    edges.sort_unstable();
    let mut used = vec![false; edges.len()];
    let mut loops = Vec::new();
    for first in 0..edges.len() {
        if used[first] {
            continue;
        }
        let mut corners = Vec::new();
        let mut at = first;
        loop {
            used[at] = true;
            let (from, to) = edges[at];
            let heading = (to.0 - from.0, to.1 - from.1);
            // A corner where the outline goes straight on adds nothing.
            let straight = corners
                .last()
                .is_some_and(|&last: &Corner| (from.0 - last.0) * heading.1 == (from.1 - last.1) * heading.0);
            if !straight {
                corners.push(from);
            }
            // Where two blocks touch at a corner two edges leave it: the one to the left
            // keeps this loop round its own block.
            let left = (to.0 - heading.1, to.1 + heading.0);
            let start = edges.partition_point(|edge| edge.0 < to);
            let leaving = (start..edges.len()).take_while(|&next| edges[next].0 == to);
            let next = leaving.clone().find(|&next| edges[next].1 == left).or_else(|| leaving.clone().next());
            match next.filter(|&next| !used[next]) {
                Some(next) => at = next,
                None => break,
            }
        }
        // The loop closes on its first corner; if it runs straight through it, drop it.
        if let [first, second, .., last] = corners[..] {
            if (first.0 - last.0) * (second.1 - first.1) == (first.1 - last.1) * (second.0 - first.0) {
                corners.remove(0);
            }
        }
        loops.push(corners);
    }
    loops
}

/// The tops of the tiles of `rows` whose character is in `wanted`, each run of them in
/// a row as one line from its left end to its right end.
pub(crate) fn tops(rows: &str, wanted: &str) -> Vec<(Corner, Corner)> {
    let grid = Grid::read(rows, wanted);
    let mut lines = Vec::new();
    for (row, line) in grid.rows.iter().enumerate() {
        let mut column = 0;
        while column < line.len() {
            let start = column;
            while column < line.len() && line[column] {
                column += 1;
            }
            if column > start {
                lines.push(((start as i32, row as i32 + 1), (column as i32, row as i32 + 1)));
            }
            column += 1;
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twice the area inside a loop: positive when it runs anticlockwise.
    fn area(corners: &[Corner]) -> i32 {
        (0..corners.len())
            .map(|at| {
                let (a, b) = (corners[at], corners[(at + 1) % corners.len()]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum()
    }

    #[test]
    fn a_floor_of_many_tiles_is_one_rectangle_of_four_corners() {
        let loops = outlines("......\n######\n######", "#");
        assert_eq!(loops, [vec![(0, 0), (6, 0), (6, 2), (0, 2)]]);
        assert_eq!(area(&loops[0]), 24, "anticlockwise, twelve tiles");
    }

    #[test]
    fn a_step_shape_keeps_only_the_corners_where_it_turns() {
        let loops = outlines("#..\n##.\n###", "#");
        assert_eq!(loops, [vec![(0, 0), (3, 0), (3, 1), (2, 1), (2, 2), (1, 2), (1, 3), (0, 3)]]);
    }

    #[test]
    fn a_hole_is_a_loop_of_its_own_that_runs_the_other_way() {
        let loops = outlines("###\n#.#\n###", "#");
        assert_eq!(loops.len(), 2);
        assert_eq!((area(&loops[0]), area(&loops[1])), (18, -2), "the block, then the hole in it");
        assert_eq!(loops[1].len(), 4);
    }

    #[test]
    fn blocks_that_touch_at_a_corner_are_two_loops() {
        let loops = outlines("#.\n.#", "#");
        assert_eq!(loops.len(), 2);
        assert!(loops.iter().all(|corners| corners.len() == 4 && area(corners) == 2), "{loops:?}");
    }

    #[test]
    fn only_the_named_characters_are_solid_and_short_rows_end_where_they_end() {
        assert_eq!(outlines("ab\n#", "#"), [vec![(0, 0), (1, 0), (1, 1), (0, 1)]]);
        assert_eq!(outlines("ab\n#", "ab#").len(), 1);
        assert!(outlines("ab\n#", "").is_empty());
        assert!(outlines("", "#").is_empty());
    }

    #[test]
    fn a_character_past_ascii_is_one_tile() {
        // Each of these is two to four bytes, and one column.
        assert_eq!(
            outlines("\u{e9}\u{6c34}#\u{1f332}", "\u{6c34}\u{1f332}"),
            [vec![(1, 0), (2, 0), (2, 1), (1, 1)], vec![(3, 0), (4, 0), (4, 1), (3, 1)]]
        );
        assert_eq!(tops("\u{3b1}\u{3b1}.\u{3b1}", "\u{3b1}"), [((0, 1), (2, 1)), ((3, 1), (4, 1))]);
    }

    #[test]
    fn every_outline_closes_and_no_edge_is_walked_twice() {
        let map = "#..##..#\n.##..##.\n########\n#.#.#.#.\n";
        let loops = outlines(map, "#");
        // Each loop's corners alternate between a move along x and a move along y.
        for corners in &loops {
            assert!(corners.len() >= 4 && corners.len() % 2 == 0, "{corners:?}");
            for at in 0..corners.len() {
                let (a, b) = (corners[at], corners[(at + 1) % corners.len()]);
                assert!((a.0 == b.0) != (a.1 == b.1), "{a:?} to {b:?} in {corners:?}");
            }
        }
        // Outlines minus holes cover exactly the solid tiles.
        let solid = map.bytes().filter(|&tile| tile == b'#').count() as i32;
        assert_eq!(loops.iter().map(|corners| area(corners)).sum::<i32>(), 2 * solid);
    }

    #[test]
    fn a_run_of_platform_tiles_is_one_line_along_its_top() {
        assert_eq!(tops("--.-\n....", "-"), [((0, 2), (2, 2)), ((3, 2), (4, 2))]);
        assert!(tops("##", "-").is_empty());
    }
}
