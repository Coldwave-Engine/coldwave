use frost_core::{NavAsk, NavPath};

use super::flat::{Flat, Obstacle};
use super::{clear, Ground, Nav, NavSettings, Search, Tile, SIDE};

/// A map drawn in text, `#` closed, its top row first and its lower left cell `(0, 0)`.
/// Everything off the map is closed.
struct Drawn(Vec<Vec<bool>>);

impl Drawn {
    fn new(rows: &[&str]) -> Self {
        Self(rows.iter().rev().map(|row| row.bytes().map(|cell| cell == b'#').collect()).collect())
    }

    fn closed(&self, x: i32, y: i32) -> bool {
        let row = usize::try_from(y).ok().and_then(|y| self.0.get(y));
        row.zip(usize::try_from(x).ok()).and_then(|(row, x)| row.get(x)).copied().unwrap_or(true)
    }
}

impl Ground for Drawn {
    fn bake(&self, tx: i32, ty: i32) -> Tile {
        let mut tile = Tile::default();
        for y in 0..SIDE {
            for x in (0..SIDE).filter(|x| self.closed(tx * SIDE + x, ty * SIDE + y)) {
                tile.0[y as usize] |= 1 << x;
            }
        }
        tile
    }
}

fn nav(cell: f32, radius: f32, budget: u32) -> Nav {
    Nav::new(NavSettings { cell, radius, budget })
}

fn ask(from: [f32; 2], to: [f32; 2]) -> NavAsk {
    NavAsk { id: 1, from: [from[0], from[1], 0.0], to: [to[0], to[1], 0.0] }
}

fn flat(path: &NavPath) -> Vec<(f32, f32)> {
    path.points.iter().map(|p| (p[0], p[1])).collect()
}

#[test]
fn a_way_goes_round_a_wall_and_cuts_no_corner() {
    let map = Drawn::new(&[
        ".......", //
        "...#...", //
        "...#...", //
        "...#...", //
        ".......",
    ]);
    let mut grid = super::Grid::default();
    let way = Search::default().find(&mut grid, &map, (1, 2), (5, 2), 1000);
    assert!(way.reached);
    assert_eq!(way.cells.first(), Some(&(1, 2)));
    assert_eq!(way.cells.last(), Some(&(5, 2)));
    for pair in way.cells.windows(2) {
        let (dx, dy) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
        assert!(dx.abs() <= 1 && dy.abs() <= 1 && (dx, dy) != (0, 0));
        assert!(!map.closed(pair[1].0, pair[1].1));
        // A slanted step has both cells beside it open.
        assert!(!map.closed(pair[0].0 + dx, pair[0].1) && !map.closed(pair[0].0, pair[0].1 + dy));
    }
    // Up beside the wall, over its end and down again.
    assert_eq!(way.cells.len(), 7);
    // The same search again gives the same cells and looks at as many.
    let again = Search::default().find(&mut super::Grid::default(), &map, (1, 2), (5, 2), 1000);
    assert_eq!((again.cells, again.looked), (way.cells, way.looked));
}

#[test]
fn a_goal_that_cannot_be_reached_gives_the_way_to_the_nearest_cell() {
    let map = Drawn::new(&[
        "..#...", //
        "..#.#.", //
        "..#...",
    ]);
    let mut grid = super::Grid::default();
    let way = Search::default().find(&mut grid, &map, (0, 1), (5, 1), 1000);
    assert!(!way.reached);
    assert_eq!(way.cells.last(), Some(&(1, 1)));
    // A budget too small for the whole way gives the part of it found.
    let open = Drawn::new(&["............"]);
    let short = Search::default().find(&mut super::Grid::default(), &open, (0, 0), (11, 0), 4);
    assert!(!short.reached);
    assert_eq!((short.looked, short.cells.last()), (4, Some(&(3, 0))));
}

#[test]
fn a_line_is_clear_only_through_open_cells() {
    let map = Drawn::new(&[
        "....", //
        ".#..", //
        "....",
    ]);
    let mut grid = super::Grid::default();
    let mid = |x: i64, y: i64| (x * 256 + 128, y * 256 + 128);
    assert!(clear(&mut grid, &map, mid(0, 0), mid(3, 0)));
    assert!(clear(&mut grid, &map, mid(0, 0), mid(0, 2)));
    assert!(!clear(&mut grid, &map, mid(0, 1), mid(3, 1)));
    assert!(!clear(&mut grid, &map, mid(0, 0), mid(2, 2)));
    // Through the corner the closed cell shares with three open ones: not clear.
    assert!(!clear(&mut grid, &map, mid(0, 2), mid(2, 0)));
    assert!(!clear(&mut grid, &map, (256, 3 * 256 - 1), (3 * 256 - 1, 256)));
    // Either way along a line gives the same answer.
    assert!(clear(&mut grid, &map, mid(3, 0), mid(0, 0)));
    assert!(!clear(&mut grid, &map, mid(2, 2), mid(0, 0)));
    // Off the map is closed.
    assert!(!clear(&mut grid, &map, mid(0, 0), mid(-1, 0)));
}

#[test]
fn a_path_is_pulled_straight_and_keeps_the_places_asked() {
    let map = Drawn::new(&[
        "........", //
        "...#....", //
        "...#....", //
        "........",
    ]);
    let mut nav = nav(10.0, 0.0, 1000);
    // Along the bottom row: nothing between, so the two places asked and no more.
    let (path, looked) = nav.path(&map, &ask([3.0, 4.0], [76.0, 8.0]));
    assert!(!path.partial && looked >= 8);
    assert_eq!(flat(&path), [(3.0, 4.0), (76.0, 8.0)]);
    // Across the wall: the path turns at cell middles and ends where asked.
    let (path, _) = nav.path(&map, &ask([15.0, 15.0], [55.0, 25.0]));
    assert!(!path.partial);
    let points = flat(&path);
    assert_eq!((points[0], points[points.len() - 1]), ((15.0, 15.0), (55.0, 25.0)));
    assert!(points.len() >= 3 && points.len() <= 4, "{points:?}");
    for at in &points[1..points.len() - 1] {
        assert_eq!(((at.0 - 5.0) % 10.0, (at.1 - 5.0) % 10.0), (0.0, 0.0), "{points:?}");
    }
    // A place inside the wall is answered from the open cell nearest it.
    let (path, _) = nav.path(&map, &ask([35.0, 15.0], [5.0, 5.0]));
    assert!(!path.partial);
    assert_eq!(flat(&path)[0], (35.0, 15.0));
    assert_eq!(flat(&path)[1], (35.0, 5.0));
    // A goal inside the wall is reached at the open cell nearest it.
    let (path, _) = nav.path(&map, &ask([5.0, 5.0], [35.0, 25.0]));
    assert!(!path.partial);
    assert_eq!(flat(&path).last(), Some(&(45.0, 25.0)));
    // A place with nothing open near it: no path.
    let walled = Drawn::new(&["#"]);
    let (path, looked) = nav.path(&walled, &ask([-500.0, -500.0], [5.0, 5.0]));
    assert_eq!((path.partial, path.points.len(), looked), (true, 0, 1));
}

fn flat_of(cell: f32, radius: f32) -> Flat {
    let mut flat = Flat::default();
    (flat.cell, flat.radius) = (cell, radius);
    flat
}

fn tile_of(flat: &Flat, x: i32, y: i32) -> bool {
    let tile = flat.bake(x.div_euclid(SIDE), y.div_euclid(SIDE));
    tile.0[y.rem_euclid(SIDE) as usize] >> x.rem_euclid(SIDE) & 1 == 1
}

fn boxed(x0: f32, y0: f32, x1: f32, y1: f32) -> Obstacle {
    Obstacle::Round(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], 0.0)
}

#[test]
fn a_box_closes_the_cells_it_covers_and_those_within_the_radius() {
    let mut held = flat_of(8.0, 0.0);
    // A box over cells 2 to 3 across and 1 up, its sides on lines of the grid.
    held.take(vec![(0, boxed(16.0, 8.0, 32.0, 16.0))]);
    let closed: Vec<(i32, i32)> =
        (0..4).flat_map(|y| (0..6).map(move |x| (x, y))).filter(|&(x, y)| tile_of(&held, x, y)).collect();
    assert_eq!(closed, [(2, 1), (3, 1)]);
    // With a radius of half a cell, the ring of cells round it is closed too.
    held.radius = 4.0;
    let closed =
        (0..4).flat_map(|y| (0..6).map(move |x| (x, y))).filter(|&(x, y)| tile_of(&held, x, y)).count();
    assert_eq!(closed, 12);
    // A thin wall inside a cell closes it, with no radius at all.
    let mut thin = flat_of(8.0, 0.0);
    thin.take(vec![(0, boxed(3.0, -40.0, 4.0, 40.0))]);
    assert!(tile_of(&thin, 0, 0) && tile_of(&thin, 0, -5) && !tile_of(&thin, 1, 0) && !tile_of(&thin, -1, 0));
    // A turned box, a circle and a capsule.
    let mut shapes = flat_of(8.0, 0.0);
    shapes.take(vec![
        (0, Obstacle::Round(vec![[20.0, 0.0], [40.0, 20.0], [20.0, 40.0], [0.0, 20.0]], 0.0)),
        (1, Obstacle::Round(vec![[100.0, 20.0]], 10.0)),
        (3, Obstacle::Round(vec![[200.0, 4.0], [240.0, 4.0]], 2.0)),
    ]);
    assert!(tile_of(&shapes, 2, 2) && !tile_of(&shapes, 0, 0) && !tile_of(&shapes, 4, 4));
    assert!(tile_of(&shapes, 12, 2) && tile_of(&shapes, 11, 1) && !tile_of(&shapes, 10, 0));
    assert!((25..30).all(|x| tile_of(&shapes, x, 0)) && !tile_of(&shapes, 27, 1) && !tile_of(&shapes, 31, 0));
}

#[test]
fn a_tilemap_closes_its_solid_tiles_and_a_change_names_only_where_it_changed() {
    let rows = |text: &[&str]| -> Vec<Vec<bool>> {
        text.iter().rev().map(|row| row.bytes().map(|tile| tile == b'#').collect()).collect()
    };
    let map = |text: &[&str]| Obstacle::Tiles([100.0, 0.0], [16.0, 16.0], rows(text));
    let mut held = flat_of(8.0, 0.0);
    let all = held.take(vec![(4, map(&["#.#", "..."]))]);
    assert_eq!(all, [[100.0, 0.0, 148.0, 32.0]]);
    // The tile at the top left is 100 to 116 across: it covers part of cells 12 to 14, 2 and 3 up.
    assert!(
        tile_of(&held, 12, 2) && tile_of(&held, 13, 3) && !tile_of(&held, 15, 2) && !tile_of(&held, 12, 1)
    );
    assert!(tile_of(&held, 16, 2) && !tile_of(&held, 19, 2));
    // The same map again: nothing changed. One tile opened: its box alone.
    assert!(held.take(vec![(4, map(&["#.#", "..."]))]).is_empty());
    assert_eq!(held.take(vec![(4, map(&["#..", "..."]))]), [[132.0, 16.0, 148.0, 32.0]]);
    assert!(!tile_of(&held, 16, 2));
    // Gone: the whole of it.
    assert_eq!(held.take(Vec::new()), [[100.0, 0.0, 148.0, 32.0]]);
    // With a radius, the cells beside a solid tile close.
    let mut wide = flat_of(8.0, 8.0);
    wide.take(vec![(0, map(&["#"]))]);
    assert!(
        tile_of(&wide, 11, 0) && tile_of(&wide, 14, 0) && tile_of(&wide, 12, 2) && !tile_of(&wide, 10, 0)
    );
    assert!(!tile_of(&wide, 12, 3) && !tile_of(&wide, 16, 0), "exactly the radius away is open");
}

/// A map 400 by 400 cells (3,200 units a side at 8 a cell): a tilemap of 200 by 200 tiles
/// with one tile in six solid, by a fixed rule, and 300 turned boxes.
fn large() -> Flat {
    let mut seed = 0x2545_f491u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let rows: Vec<Vec<bool>> = (0..200).map(|_| (0..200).map(|_| next() % 6 == 0).collect()).collect();
    let mut standing = vec![(0, Obstacle::Tiles([0.0, 0.0], [16.0, 16.0], rows))];
    for slot in 1..=300 {
        let (x, y) = ((next() % 3200) as f32, (next() % 3200) as f32);
        let (w, h) = ((8 + next() % 40) as f32, (8 + next() % 40) as f32);
        let (sin, cos) = ((slot as f32 * 0.37).sin(), (slot as f32 * 0.37).cos());
        let corner = |dx: f32, dy: f32| [x + dx * cos - dy * sin, y + dx * sin + dy * cos];
        standing.push((
            slot,
            Obstacle::Round(vec![corner(-w, -h), corner(w, -h), corner(w, h), corner(-w, h)], 0.0),
        ));
    }
    let mut flat = flat_of(8.0, 4.0);
    flat.take(standing);
    flat
}

/// Measures, and holds nothing: `cargo test --release -p frost_physics --lib nav::tests::costs
/// -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run by hand"]
fn costs() {
    use std::time::Instant;
    let flat = large();
    let started = Instant::now();
    let mut closed = 0u32;
    let mut slowest = 0.0f64;
    for ty in 0..13 {
        for tx in 0..13 {
            let one = Instant::now();
            closed += flat.bake(tx, ty).0.iter().map(|row| row.count_ones()).sum::<u32>();
            slowest = slowest.max(one.elapsed().as_secs_f64() * 1e3);
        }
    }
    let all = started.elapsed().as_secs_f64() * 1e3;
    println!("bake: 169 tiles in {all:.2} ms, {:.3} ms a tile, the slowest {slowest:.3} ms; {closed} of 173056 cells closed", all / 169.0);
    for budget in [2048u32, 1 << 20] {
        let mut nav = nav(8.0, 4.0, budget);
        for (name, to) in [("across", [3180.0, 3180.0]), ("near", [400.0, 300.0])] {
            let asked = ask([12.0, 12.0], to);
            let cold = Instant::now();
            let (path, looked) = nav.path(&flat, &asked);
            let cold = cold.elapsed().as_secs_f64() * 1e3;
            let warm = Instant::now();
            for _ in 0..20 {
                nav.path(&flat, &asked);
            }
            let warm = warm.elapsed().as_secs_f64() * 1e3 / 20.0;
            println!(
                "path {name}, budget {budget}: {looked} cells looked at, {} points, partial {}: {cold:.3} ms with its tiles baked on the way ({} tiles so far), {warm:.3} ms after",
                path.points.len(),
                path.partial,
                nav.grid.baked
            );
        }
    }
}
