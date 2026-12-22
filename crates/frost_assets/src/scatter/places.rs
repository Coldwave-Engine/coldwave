//! A scatter kind's places as written: a text file a kind names (`places = "trees.places"`),
//! a line a place, numbers with spaces between them, in the scatter's frame:
//!
//! ```text
//! # x y z, then how it is turned (x y z w), then its size (one number, or along x y z)
//! 12.5 3.02 -40
//! 13.75 3.1 -41.5  0 0.7071 0 0.7071
//! 20 2.9 -38  0 0 0 1  1.4
//! 21 2.95 -36.5  0 0.3827 0 0.9239  1.2 1.6 1.2
//! ```
//!
//! Three numbers stand a model upright at its own size; seven turn it; eight size it too,
//! evenly; ten along each of its axes. A `#` starts a comment, an empty line is skipped.
//! The file's order is the author's: the cook puts the places in cell order itself (a sort
//! that keeps the order of places within a cell), so any order gives a table that draws.

use super::Placed;

/// The places `source` lists, in the order of cells `cell` metres a side: rows from -z,
/// each from -x, and within a cell as written.
pub(super) fn read(source: &[u8], cell: f64) -> Result<Vec<Placed>, String> {
    let text = std::str::from_utf8(source).map_err(|_| "it is not UTF-8 text".to_owned())?;
    let mut placed = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let wrong = |what: &str| format!("line {}: {what}", at + 1);
        let mut numbers = [0.0f32; 10];
        let mut count = 0;
        for word in line.split_ascii_whitespace() {
            let number = word.parse::<f32>().ok().filter(|number| number.is_finite());
            let number = number.ok_or_else(|| wrong(&format!("`{word}` is not a number")))?;
            *numbers.get_mut(count).ok_or_else(|| wrong(HOW))? = number;
            count += 1;
        }
        let [x, y, z, qx, qy, qz, qw, sx, sy, sz] = numbers;
        let (turn, scale) = match count {
            3 => ([0.0, 0.0, 0.0, 1.0], [1.0; 3]),
            7 => ([qx, qy, qz, qw], [1.0; 3]),
            8 => ([qx, qy, qz, qw], [sx; 3]),
            10 => ([qx, qy, qz, qw], [sx, sy, sz]),
            _ => return Err(wrong(HOW)),
        };
        // A turn is made one long, as a scene's is; none long turns nothing.
        let long = turn.iter().map(|c| f64::from(*c) * f64::from(*c)).sum::<f64>().sqrt();
        if long < 1e-6 {
            return Err(wrong("its turn (x y z w) is all zeros: 0 0 0 1 turns nothing"));
        }
        if scale.iter().any(|side| *side <= 0.0) {
            return Err(wrong("a size is not above 0"));
        }
        let turn = turn.map(|c| (f64::from(c) / long) as f32);
        placed.push(Placed { at: [x, y, z], turn, scale });
    }
    let cell_of = |place: &Placed| {
        ((f64::from(place.at[2]) / cell).floor() as i64, (f64::from(place.at[0]) / cell).floor() as i64)
    };
    placed.sort_by_key(cell_of);
    Ok(placed)
}

/// What a line holds.
const HOW: &str =
    "a place is 3 numbers (x y z), 7 (then its turn, x y z w), 8 (then its size) or 10 (its size along x y z)";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_a_place_and_the_cook_puts_them_in_cell_order() {
        let text = "# trees\n20 1 20\n\n-3 2 -40  0 1 0 1  # turned half round\n21 1 20  0 0 0 2  1.5\n-3 0 -41  0 0 0 1  1 2 3\n";
        let placed = read(text.as_bytes(), 16.0).unwrap();
        let at: Vec<[f32; 3]> = placed.iter().map(|place| place.at).collect();
        // The cell at -z first, its two as written; then the cell at +z, its two as written.
        assert_eq!(at, [[-3.0, 2.0, -40.0], [-3.0, 0.0, -41.0], [20.0, 1.0, 20.0], [21.0, 1.0, 20.0]]);
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert!((placed[0].turn[1] - half).abs() < 1e-6 && (placed[0].turn[3] - half).abs() < 1e-6);
        assert_eq!(placed[1].scale, [1.0, 2.0, 3.0]);
        assert_eq!((placed[2].turn, placed[2].scale), ([0.0, 0.0, 0.0, 1.0], [1.0; 3]));
        assert_eq!((placed[3].turn, placed[3].scale), ([0.0, 0.0, 0.0, 1.0], [1.5; 3]));
    }

    #[test]
    fn a_line_that_is_not_a_place_is_refused_by_its_number() {
        for (text, said) in [
            ("1 2 3\n1 2\n", "line 2: a place is 3 numbers"),
            ("1 2 3 4\n", "line 1: a place is 3 numbers"),
            ("1 2 3 0 0 0 1 1 1 1 1\n", "line 1: a place is 3 numbers"),
            ("1 two 3\n", "line 1: `two` is not a number"),
            ("1 nan 3\n", "line 1: `nan` is not a number"),
            ("1 2 3 0 0 0 0\n", "line 1: its turn"),
            ("1 2 3 0 0 0 1 0\n", "line 1: a size is not above 0"),
        ] {
            let refused = read(text.as_bytes(), 16.0).unwrap_err();
            assert!(refused.starts_with(said), "{text:?}: {refused}");
        }
    }
}
