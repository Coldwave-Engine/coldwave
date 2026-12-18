//! The outlines of cells: a tilemap's solid tiles, a picture's pixels whose alpha is half or
//! more. One way for both: each side of a solid cell that faces a cell that is not, joined
//! into loops with the solid cells on the left (the outside of a block anticlockwise, a hole
//! clockwise), corners where a loop goes straight on left out, so a wall of forty tiles is
//! four edges. A picture's loops are then simplified to at most [`MOST`] edges.

use std::collections::HashMap;

/// A corner of the grid, in whole cells: `(0, 0)` the bottom-left corner of the bottom-left
/// cell, y up.
pub(crate) type Corner = [i32; 2];

/// The most edges a picture's outline keeps.
pub(crate) const MOST: usize = 32;

/// The loops round the solid cells of a grid `columns` wide and `rows` tall, row 0 at the
/// bottom. Two blocks that touch only at a corner are two loops. One order for one grid.
pub(crate) fn loops(columns: i32, rows: i32, solid: &dyn Fn(i32, i32) -> bool) -> Vec<Vec<Corner>> {
    let at = |c: i32, r: i32| c >= 0 && r >= 0 && c < columns && r < rows && solid(c, r);
    // Each side of a solid cell that faces one that is not, walked with the cell on the left.
    let mut edges: Vec<(Corner, Corner)> = Vec::new();
    for r in 0..rows {
        for c in (0..columns).filter(|&c| at(c, r)) {
            let sides = [
                (at(c, r - 1), [c, r], [c + 1, r]),
                (at(c + 1, r), [c + 1, r], [c + 1, r + 1]),
                (at(c, r + 1), [c + 1, r + 1], [c, r + 1]),
                (at(c - 1, r), [c, r + 1], [c, r]),
            ];
            edges.extend(sides.into_iter().filter(|(covered, ..)| !covered).map(|(_, from, to)| (from, to)));
        }
    }
    let mut from: HashMap<Corner, Vec<usize>> = HashMap::new();
    for (i, (start, _)) in edges.iter().enumerate() {
        from.entry(*start).or_default().push(i);
    }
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
            let (start, end) = edges[at];
            corners.push(start);
            let way = [end[0] - start[0], end[1] - start[1]];
            // At a corner two blocks share, the left turn: the blocks stay apart.
            let left = [-way[1], way[0]];
            let next = from.get(&end).and_then(|out| {
                let turn = |i: &&usize| {
                    let (a, b) = edges[**i];
                    let to = [b[0] - a[0], b[1] - a[1]];
                    if to == left {
                        0
                    } else if to == way {
                        1
                    } else {
                        2
                    }
                };
                out.iter().filter(|i| !used[**i]).min_by_key(turn).copied()
            });
            match next {
                Some(next) => at = next,
                None => break,
            }
        }
        loops.push(straightened(corners));
    }
    loops
}

/// A loop without the corners where it goes straight on.
fn straightened(corners: Vec<Corner>) -> Vec<Corner> {
    let n = corners.len();
    (0..n)
        .filter(|&i| {
            let (a, b, c) = (corners[(i + n - 1) % n], corners[i], corners[(i + 1) % n]);
            cross([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]) != 0
        })
        .map(|i| corners[i])
        .collect()
}

fn cross(a: [i32; 2], b: [i32; 2]) -> i64 {
    i64::from(a[0]) * i64::from(b[1]) - i64::from(a[1]) * i64::from(b[0])
}

/// Twice the loop's area, anticlockwise above 0.
pub(crate) fn area(corners: &[Corner]) -> i64 {
    let n = corners.len();
    (0..n).map(|i| cross(corners[i], corners[(i + 1) % n])).sum()
}

/// `loops` with at most [`MOST`] edges in all: each simplified (Douglas-Peucker in whole
/// numbers) within half a cell, then a cell, two, ... until they fit, a loop of fewer than
/// three corners left out, and the smallest loops left out when even then they do not.
pub(crate) fn simplified(loops: &[Vec<Corner>]) -> Vec<Vec<Corner>> {
    // Within 2^k / 2 cells: a corner kept when its squared distance times 4 is past 4^k
    // times the squared length of the line it is off.
    for k in 0..16u32 {
        let mut made: Vec<Vec<Corner>> =
            loops.iter().map(|corners| kept(corners, k)).filter(|corners| corners.len() >= 3).collect();
        if made.iter().map(Vec::len).sum::<usize>() <= MOST || k == 15 {
            made.sort_by_key(|corners| std::cmp::Reverse(area(corners).abs()));
            let mut room = MOST;
            made.retain(|corners| {
                let fits = corners.len() <= room;
                room -= if fits { corners.len() } else { 0 };
                fits
            });
            return made;
        }
    }
    Vec::new()
}

/// One loop simplified within 2^k / 2 cells.
fn kept(corners: &[Corner], k: u32) -> Vec<Corner> {
    let n = corners.len();
    if n <= 3 {
        return corners.to_vec();
    }
    // Two corners every outline keeps: the first and the furthest from it.
    let far = (1..n)
        .max_by_key(|&i| {
            let d = [corners[i][0] - corners[0][0], corners[i][1] - corners[0][1]];
            (i64::from(d[0]).pow(2) + i64::from(d[1]).pow(2), std::cmp::Reverse(i))
        })
        .unwrap_or(1);
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[far] = true;
    let mut stack = vec![(0, far), (far, n)];
    while let Some((a, b)) = stack.pop() {
        let (p, q) = (corners[a], corners[b % n]);
        let line = [q[0] - p[0], q[1] - p[1]];
        let length = i128::from(line[0]).pow(2) + i128::from(line[1]).pow(2);
        let mut worst: Option<(i128, usize)> = None;
        for (i, corner) in corners.iter().enumerate().take(b).skip(a + 1) {
            let off = [corner[0] - p[0], corner[1] - p[1]];
            let d = i128::from(cross(line, off)).pow(2);
            if worst.is_none_or(|(most, _)| d > most) {
                worst = Some((d, i));
            }
        }
        if let Some((d, i)) = worst {
            if d * 4 > (1i128 << (2 * k)) * length {
                keep[i] = true;
                stack.push((a, i));
                stack.push((i, b));
            }
        }
    }
    corners.iter().zip(keep).filter(|(_, kept)| *kept).map(|(corner, _)| *corner).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(lines: &[&str]) -> Vec<Vec<Corner>> {
        let rows: Vec<&[u8]> = lines.iter().rev().map(|line| line.as_bytes()).collect();
        let columns = rows.iter().map(|row| row.len()).max().unwrap_or(0) as i32;
        loops(columns, rows.len() as i32, &|c, r| rows[r as usize].get(c as usize) == Some(&b'#'))
    }

    #[test]
    fn a_wall_of_tiles_is_four_edges() {
        let loops = grid(&["########################################"]);
        assert_eq!(loops, vec![vec![[0, 0], [40, 0], [40, 1], [0, 1]]]);
        assert!(area(&loops[0]) > 0, "anticlockwise");
    }

    #[test]
    fn a_hole_runs_clockwise_and_blocks_that_touch_at_a_corner_are_two() {
        let ring = grid(&["###", "#.#", "###"]);
        assert_eq!(ring.len(), 2);
        assert!(area(&ring[0]) > 0 && area(&ring[1]) < 0);
        let corner = grid(&[".#", "#."]);
        assert_eq!(corner.len(), 2);
        assert!(corner.iter().all(|corners| corners.len() == 4));
    }

    #[test]
    fn a_round_outline_keeps_at_most_32_edges_and_its_shape() {
        // A disc of radius 20 pixels: its stairs are hundreds of corners.
        let disc = loops(40, 40, &|c, r| (2 * c + 1 - 40).pow(2) + (2 * r + 1 - 40).pow(2) <= 40 * 40);
        assert!(disc[0].len() > 32);
        let kept = simplified(&disc);
        assert_eq!(kept.len(), 1);
        assert!(kept[0].len() <= MOST && kept[0].len() >= 8, "{}", kept[0].len());
        assert!(area(&kept[0]) > 0);
        // A square stays its four corners.
        assert_eq!(simplified(&grid(&["##", "##"])), vec![vec![[0, 0], [2, 0], [2, 2], [0, 2]]]);
    }

    #[test]
    fn many_specks_keep_the_largest_within_the_edges() {
        let specks: Vec<String> = (0..20).map(|_| "#.".repeat(20)).collect();
        let mut lines: Vec<&str> = specks.iter().map(String::as_str).collect();
        let block = "##########";
        lines.extend(["", block, block, block]);
        let kept = simplified(&grid(&lines));
        assert!(kept.iter().map(Vec::len).sum::<usize>() <= MOST);
        assert_eq!(area(&kept[0]), 60, "the block of 30 cells first");
    }
}
