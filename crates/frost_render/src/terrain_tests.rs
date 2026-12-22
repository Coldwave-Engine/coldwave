use super::*;

/// The keys of a set whose blocks are `keys` (each its lines), `across` a row, laid
/// out as the picture: blocks side by side with a space, block rows with an empty line.
fn sheet(keys: &[Vec<String>], across: usize) -> String {
    let rows: Vec<String> = keys
        .chunks(across)
        .map(|row| {
            (0..row[0].len())
                .map(|line| row.iter().map(|key| key[line].as_str()).collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect();
    rows.join("\n\n")
}

/// A 3 by 3 key of terrain `t` with the neighbours in `mask` the same.
fn cell_key(t: char, mask: u8) -> Vec<String> {
    let at = |bit: u8| if mask & bit != 0 { t } else { '.' };
    vec![
        format!("{}{}{}", at(NW), at(N), at(NE)),
        format!("{}{t}{}", at(W), at(E)),
        format!("{}{}{}", at(SW), at(S), at(SE)),
    ]
}

/// The 47 arrangements of a blob set (and the 16 of a sides set), in the order of their numbers.
fn arrangements(matching: Match) -> Vec<u8> {
    let mut seen: Vec<u8> = (0..=255u8).map(|mask| read(matching, mask)).collect();
    seen.sort_unstable();
    seen.dedup();
    seen
}

fn place(index: usize, across: usize) -> (u16, u16) {
    ((index % across) as u16, (index / across) as u16)
}

#[test]
fn a_blob_set_has_47_arrangements_and_a_sides_set_16() {
    assert_eq!(arrangements(Match::Both).len(), 47);
    assert_eq!(arrangements(Match::Sides).len(), 16);
}

#[test]
fn every_one_of_256_neighbourhoods_finds_its_tile_of_a_47_tile_set() {
    let masks = arrangements(Match::Both);
    let keys = sheet(&masks.iter().map(|&mask| cell_key('g', mask)).collect::<Vec<_>>(), 8);
    let set = Terrain::read("both", &keys).unwrap();
    for raw in 0..=255u8 {
        let want = place(masks.iter().position(|&mask| mask == read(Match::Both, raw)).unwrap(), 8);
        assert_eq!(set.cell(1, raw, 3, 4), Some(want), "neighbours {raw:08b}");
        assert!(set.pick(usize::from(raw)).exact);
    }
    // Every key drawn as its arrangement, so nothing a map has is missing.
    assert!(set.missing("ggg\ng.g\nggg\n.g.", "").is_empty());
}

#[test]
fn every_one_of_256_neighbourhoods_finds_its_tile_of_a_16_tile_sides_set() {
    let masks = arrangements(Match::Sides);
    // Corners drawn every which way: a sides set does not read them.
    let keys: Vec<_> = masks
        .iter()
        .enumerate()
        .map(|(at, &mask)| cell_key('w', mask | if at % 2 == 0 { NW | SE } else { 0 }))
        .collect();
    let set = Terrain::read("sides", &sheet(&keys, 4)).unwrap();
    for raw in 0..=255u8 {
        let want = place(masks.iter().position(|&mask| mask == raw & (N | E | S | W)).unwrap(), 4);
        assert_eq!(set.cell(1, raw, 0, 0), Some(want), "neighbours {raw:08b}");
    }
}

/// A corner key: top-left, top-right, bottom-left, bottom-right.
fn corner_key(corners: [char; 4]) -> Vec<String> {
    vec![format!("{}{}", corners[0], corners[1]), format!("{}{}", corners[2], corners[3])]
}

#[test]
fn every_one_of_16_corner_arrangements_finds_its_tile_and_none_draws_nothing() {
    // Laid out as a 4 by 4 sheet with the empty tile first: `--`.
    let mut keys = vec![vec!["--".to_owned(), "--".to_owned()]];
    for bits in 1..16 {
        let at = |bit: u8| if bits & bit != 0 { 'g' } else { '.' };
        keys.push(corner_key([at(8), at(4), at(2), at(1)]));
    }
    let set = Terrain::read("corners", &sheet(&keys, 4)).unwrap();
    assert_eq!(set.corner([0; 4], 0, 0), None, "a point with no terrain draws nothing");
    for bits in 1..16u8 {
        let corners = [8, 4, 2, 1].map(|bit| u8::from(bits & bit != 0));
        assert_eq!(set.corner(corners, 5, 5), Some(place(usize::from(bits), 4)), "{bits:04b}");
    }
}

#[test]
fn two_terrains_meeting_at_a_point_pick_the_tile_for_that_mix() {
    // Every one of the 3^4 arrangements of grass, water and none but none alone.
    let mut keys = Vec::new();
    for index in 1..81usize {
        let corner = |at: u32| ['.', 'g', 'w'][(index / 3usize.pow(at)) % 3];
        keys.push(corner_key([corner(0), corner(1), corner(2), corner(3)]));
    }
    let set = Terrain::read("corners", &sheet(&keys, 9)).unwrap();
    // The keys first name `g`, then `w`: their numbers are 1 and 2, as `corner` counts.
    assert_eq!(set.terrains().collect::<String>(), "gw");
    for index in 1..81usize {
        let corners = [0, 1, 2, 3].map(|at| ((index / 3usize.pow(at)) % 3) as u8);
        assert_eq!(set.corner(corners, 0, 0), Some(place(index - 1, 9)));
    }
}

#[test]
fn a_map_s_neighbours_come_from_its_characters_with_the_edge_running_on() {
    let rows = "gg.\ngDg\n.g";
    let lines: Vec<_> = found(rows).collect();
    let grid = Grid::new(rows.as_bytes(), &lines);
    let set = Terrain::read("both", &sheet(&[cell_key('g', 0)], 1)).unwrap();
    let legend = Legend::of("D");
    assert_eq!((grid.count, grid.widest), (3, 3));
    // The legend's D is no terrain; past a short line's end is nothing.
    assert_eq!(grid.terrain(&set, &legend, 1, 1), 0);
    assert_eq!(grid.terrain(&set, &legend, 2, 2), 0);
    // Past the edge: the edge cell. Above the top-left `g` is `g`, left of it `g`.
    assert_eq!(grid.terrain(&set, &legend, -1, -1), 1);
    assert_eq!(grid.terrain(&set, &legend, 0, -5), 1);
    assert_eq!(grid.terrain(&set, &legend, 9, 0), 0, "right of the top line's `.`");
    // The top-left cell: its neighbours off the map are itself and its row; only the
    // D below-right is not `g`.
    assert_eq!(grid.mask(&set, &legend, 1, 0, 0), NW | N | NE | W | E | SW | S);
    // The point at the top-left of the middle cell: g g / g D(none).
    assert_eq!(grid.corners(&set, &legend, 1, 1), [1, 1, 1, 0]);
    // A map of no cells has nothing anywhere.
    let none = Grid::new(b"", &[]);
    assert_eq!(none.terrain(&set, &legend, 0, 0), 0);
}

#[test]
fn a_missing_arrangement_draws_the_nearest_key_and_check_names_it() {
    // A set of only the middle tile (all eight the same) and the lone tile (none).
    let keys = sheet(&[cell_key('g', 255), cell_key('g', 0)], 2);
    let set = Terrain::read("both", &keys).unwrap();
    // One neighbour off from all eight: the middle; one on from none: the lone tile.
    assert_eq!(set.cell(1, !N, 0, 0), Some((0, 0)));
    assert_eq!(set.cell(1, E, 0, 0), Some((1, 0)));
    // Four sides and no corner: four from each, so the first in the picture.
    assert_eq!(set.cell(1, N | E | S | W, 0, 0), Some((0, 0)));
    let missing = set.missing("...\n.gg\n.gg", "");
    assert_eq!(missing.len(), 3, "{missing:?}");
    assert_eq!(missing[0].key, ".../.gg/.gg");
    assert_eq!((missing[0].terrain, missing[0].column, missing[0].line, missing[0].count), ('g', 1, 1, 1));
    // The bottom-right cell runs on past the edge: all eight its own, which is keyed.
    assert!(missing.iter().all(|one| !(one.column == 2 && one.line == 2)));
    // The tile drawn meanwhile is the one the draw picks.
    assert_eq!(missing[0].drawn, set.cell(1, E | SE | S, 0, 0).unwrap());
}

#[test]
fn a_corner_set_says_its_missing_points() {
    let set = Terrain::read("corners", "gg\ngg").unwrap();
    let missing = set.missing("..\n.g", "");
    // The point between the four cells is ./.g: missing; the bottom-right points run
    // on past the edge as `g`s, and the points round the top-left `.` have none.
    assert_eq!(missing[0].key, "../.g");
    assert_eq!((missing[0].column, missing[0].line), (1, 1));
    assert_eq!(missing[0].drawn, (0, 0));
    assert_eq!(missing.iter().map(|one| one.count).sum::<usize>(), 3, "{missing:?}");
}

#[test]
fn several_tiles_with_one_key_are_variations_picked_by_the_place_alone() {
    let keys = sheet(&[cell_key('g', 0), cell_key('g', 0), cell_key('g', 0)], 3);
    let set = Terrain::read("both", &keys).unwrap();
    let picked: Vec<_> = (0..64).map(|x| set.cell(1, 0, x, 7).unwrap().0).collect();
    for tile in 0..3 {
        assert!(picked.contains(&tile), "{picked:?}");
    }
    // The same place, the same tile; fixed numbers, so every machine draws these.
    assert_eq!(picked, (0..64).map(|x| set.cell(1, 0, x, 7).unwrap().0).collect::<Vec<_>>());
    assert_eq!(
        [spread(0, 0), spread(1, 0), spread(0, 1), spread(-3, 9)],
        [0, 3_356_328_931, 4_131_033_727, 1_353_008_005]
    );
}

#[test]
fn keys_are_read_as_laid_out_and_refused_with_their_line() {
    // A row of the picture with no terrain tile, then a key in its second column.
    let set = Terrain::read(
        "both",
        "--- ---\n--- ---\n--- ---\n\n--- .g.\n    ggg\n--- ...".replace("    ", "--- ").as_str(),
    )
    .unwrap();
    assert_eq!(set.furthest(), (1, 1));
    assert_eq!(set.matching(), Match::Both);
    // Leading and trailing empty lines are nothing; blocks missing at the end of all
    // a row's lines are no tiles.
    assert!(Terrain::read("both", "\n.g.\nggg\n...\n").is_ok());
    let refused = |matching: &str, keys: &str| Terrain::read(matching, keys).unwrap_err();
    assert!(refused("blob", "gg\ngg").problem.contains("\"corners\""));
    assert!(refused("both", "").problem.contains("no key"));
    assert_eq!(refused("both", "ggg\nggg").line, Some(0), "a row of two lines");
    assert_eq!(refused("corners", "gg\ngg\n\n\ngg\ngg").line, Some(3), "two empty lines");
    assert_eq!(refused("corners", "gg  gg\ngg  gg").line, Some(0), "two spaces");
    assert_eq!(refused("corners", "gg gg\ngg").line, Some(1), "a block cut off");
    assert!(refused("corners", "..\n..").problem.contains("one corner"));
    assert!(refused("corners", "g-\ngg").problem.contains("whole block"));
    assert!(Terrain::read("both", "...\n.?.\n...").is_ok(), "any graphic character is a terrain");
    assert!(refused("both", "...\n...\n...").problem.contains("middle"));
    assert!(refused("both", "w..\n.g.\n...").problem.contains("neighbour is `w`"));
    assert!(refused("both", "...\n.g.\n.\u{7f}.").problem.contains("not one"));
    let nine: Vec<_> = "abcdefghi".chars().map(|t| cell_key(t, 0)).collect();
    let error = refused("both", &sheet(&nine, 9));
    assert!(error.problem.contains("ninth"), "{error:?}");
}

/// What a map draws: each quad's place, size and part of the picture.
fn drawn(rows: &str, legend: &str, set: Option<&Terrain>) -> Vec<[f32; 8]> {
    let lines: Vec<_> = found(rows).collect();
    let mut kept = crate::picked::Kept::default();
    let entity = frost_core::World::new().spawn();
    let picked = set.map(|set| kept.of(entity, ("tiles.png", set), rows, &lines, legend));
    // A picture of 4 by 4 cells of 16 units.
    let sheet = crate::tilemap::Sheet {
        image: 1,
        width: 64,
        height: 64,
        spread: (64, 64),
        tile: 16,
        tall: 0,
        terrain: picked,
    };
    let mut quads = Vec::new();
    let all = [-1e6, -1e6, 1e6, 1e6];
    crate::tilemap::laid(rows, &lines, legend, sheet, all, |quad| {
        quads.push([quad.x, quad.y, quad.w, quad.h, quad.uv[0], quad.uv[1], quad.uv[2], quad.uv[3]])
    });
    quads
}

#[test]
fn a_map_with_no_terrain_character_draws_as_it_did() {
    let set = Terrain::read("both", &sheet(&[cell_key('g', 0)], 1)).unwrap();
    let rows = "#=.^\n.C..\n####";
    assert_eq!(drawn(rows, "#=^", Some(&set)), drawn(rows, "#=^", None));
    // A character of the legend is the legend's tile, terrain or not.
    assert_eq!(drawn("g", "g", Some(&set)), drawn("g", "g", None));
}

#[test]
fn a_terrain_cell_draws_its_keyed_tile_beside_the_legend_s() {
    // Cell 0 of the picture is the legend's `D`; the terrain's lone tile is cell 1, its
    // tile with a neighbour to the east cell 2, to the west cell 3.
    let keys = "--- ... ... ...\n--- .g. .gg gg.\n--- ... ... ...";
    let set = Terrain::read("both", keys).unwrap();
    let quads = drawn("Dgg.g", "D", Some(&set));
    let cells: Vec<f32> = quads.iter().map(|quad| quad[4] * 4.0).collect();
    // The last `g` is at the map's right edge, which runs on: east of it is `g`.
    assert_eq!(cells, [0.0, 2.0, 3.0, 2.0], "{quads:?}");
    // With a cell beyond it it is alone.
    let alone: Vec<f32> = drawn("Dgg.g.", "D", Some(&set)).iter().map(|quad| quad[4] * 4.0).collect();
    assert_eq!(alone, [0.0, 2.0, 3.0, 1.0]);
    // Each where its character is, one tile a cell.
    assert_eq!(quads.iter().map(|quad| quad[0]).collect::<Vec<_>>(), [8.0, 24.0, 40.0, 72.0]);
}

#[test]
fn a_corner_set_draws_on_the_points_cut_to_the_map() {
    // One key, every corner `g`, at cell (1, 0).
    let set = Terrain::read("corners", "-- gg\n-- gg").unwrap();
    // One cell: its four corners each draw a quarter of the tile, inside the cell.
    let quads = drawn("g", "", Some(&set));
    assert_eq!(quads.len(), 4, "{quads:?}");
    let mut covered = 0.0;
    for [x, y, w, h, u0, v0, u1, v1] in &quads {
        assert_eq!((*w, *h), (8.0, 8.0));
        assert!(
            (0.0..=16.0).contains(&(x - w / 2.0))
                && x + w / 2.0 <= 16.0
                && y - h / 2.0 >= 0.0
                && y + h / 2.0 <= 16.0
        );
        assert_eq!((u1 - u0, v1 - v0), (0.125, 0.125), "a quarter of a cell of a picture of four");
        covered += w * h;
    }
    assert_eq!(covered, 256.0);
    // Two by two: nine points; the middle one whole, the edges' halves, the corners' quarters.
    let quads = drawn("gg\ngg", "", Some(&set));
    let mut sizes: Vec<(f32, f32)> = quads.iter().map(|quad| (quad[2], quad[3])).collect();
    sizes.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(sizes.iter().filter(|size| **size == (16.0, 16.0)).count(), 1);
    assert_eq!(sizes.iter().filter(|size| **size == (8.0, 8.0)).count(), 4);
    assert_eq!(quads.len(), 9);
    assert_eq!(quads.iter().map(|quad| quad[2] * quad[3]).sum::<f32>(), 32.0 * 32.0, "the map exactly");
    // A cell of the legend beside it draws in its own place, after the points.
    let quads = drawn("gD", "D", Some(&set));
    assert_eq!(quads.last().unwrap()[..4], [24.0, 8.0, 16.0, 16.0]);
}

#[test]
fn a_map_past_ascii_picks_its_terrain_by_characters() {
    // Cell 0 is the legend's tile; the terrain's lone tile cell 1, with a neighbour east 2,
    // west 3. Each character past ASCII is one cell, as `.` is: no terrain.
    let set = Terrain::read("both", "--- ... ... ...\n--- .g. .gg gg.\n--- ... ... ...").unwrap();
    let plain = drawn("Dgg.g.\n..g...", "D", Some(&set));
    assert_eq!(drawn("Dgg\u{e9}g\u{6c34}\n..g\u{1f332}..", "D", Some(&set)), plain);
    assert_eq!(set.missing("gg\u{6c34}g", ""), set.missing("gg.g", ""));
    // Written past ASCII after it was kept, and back: as picked afresh.
    let mut kept = crate::picked::Kept::default();
    let entity = frost_core::World::new().spawn();
    for text in ["g.g\ngg.", "g\u{e9}g\ngg.", "g.g\ngg\u{e9}", "g.g\ngg."] {
        let lines: Vec<_> = found(text).collect();
        let now = kept.of(entity, ("t.png", &set), text, &lines, "").cells.clone();
        let afresh =
            crate::picked::Kept::default().of(entity, ("t.png", &set), text, &lines, "").cells.clone();
        assert_eq!(now, afresh, "{text}");
        kept.drawn();
    }
}

#[test]
fn a_set_whose_first_key_names_every_corner_the_same_has_it() {
    let set = Terrain::read("corners", "ss ss\nss sw").unwrap();
    assert_eq!(set.corner([1, 1, 1, 1], 0, 0), Some((0, 0)));
    assert!(set.missing("ss\nss", "").is_empty());
}

#[test]
fn kept_tiles_after_any_write_are_the_tiles_picked_afresh() {
    let masks = arrangements(Match::Both);
    let both =
        Terrain::read("both", &sheet(&masks.iter().map(|&mask| cell_key('g', mask)).collect::<Vec<_>>(), 8));
    let pairs: Vec<_> = (0..16u8)
        .map(|bits| match bits {
            0 => vec!["--".to_owned(), "--".to_owned()],
            _ => corner_key([8, 4, 2, 1].map(|bit| if bits & bit != 0 { 'g' } else { '.' })),
        })
        .collect();
    let corners = Terrain::read("corners", &sheet(&pairs, 4)).unwrap();
    for set in [&both.unwrap(), &corners] {
        let mut rows = "g.gg.g\n.gggg.\ngg..gg\n.g.g.g\n".to_owned();
        let mut kept = crate::picked::Kept::default();
        let entity = frost_core::World::new().spawn();
        // Each write: a cell flipped, a line made longer (the map wider), a line cut short,
        // the first and the last line changed, two lines at once, and a legend's character.
        let writes: [&dyn Fn(&mut String); 8] = [
            &|rows| rows.replace_range(9..10, "g"),
            &|rows| rows.replace_range(0..1, "."),
            &|rows| rows.replace_range(rows.len() - 2..rows.len() - 1, "."),
            &|rows| rows.insert_str(6, "gg"),
            &|rows| {
                rows.replace_range(rows.find("\ngg..").unwrap() + 1..rows.find("\ngg..").unwrap() + 3, "")
            },
            &|rows| rows.replace_range(rows.len() - 3..rows.len() - 1, "gg"),
            &|rows| rows.replace_range(0..rows.find('\n').unwrap(), "g#gggggg"),
            &|rows| *rows = rows.replace(".\n", "g\n"),
        ];
        for (version, write) in writes.iter().enumerate() {
            let lines: Vec<_> = found(&rows).collect();
            let kept_now = kept.of(entity, ("t.png", set), &rows, &lines, "#").cells.clone();
            kept.drawn();
            let mut fresh = crate::picked::Kept::default();
            let afresh = fresh.of(entity, ("t.png", set), &rows, &lines, "#").cells.clone();
            assert_eq!(kept_now, afresh, "{:?} after write {version}:\n{rows}", set.matching());
            write(&mut rows);
        }
    }
}

/// The kept tiles live beside the world, not in it: whatever puts another world (or another
/// moment of one) under the renderer, a put-back snapshot, a seek, a scene loaded again, a
/// script reloaded, a moment drawn aside and then the game again, hands it maps whose text
/// and entities need not follow any write. Each draw here is held to a pick afresh.
#[test]
fn kept_tiles_are_picked_afresh_whatever_world_is_drawn() {
    let masks = arrangements(Match::Both);
    let both =
        Terrain::read("both", &sheet(&masks.iter().map(|&mask| cell_key('g', mask)).collect::<Vec<_>>(), 8));
    let both = both.unwrap();
    let corners = Terrain::read("corners", "gg g. .g ..\ngg .g g. gg").unwrap();
    let mut world = frost_core::World::new();
    let (first, second) = (world.spawn(), world.spawn());
    world.despawn(first);
    // Another entity in the first one's slot: another generation, so another key.
    let again = world.spawn();
    assert_ne!(again, first);
    let a = "gg..\n.gg.\n..gg\n";
    let b = "....\n.gg.\n....\n";
    // Each picture: the maps it draws, (entity, picture, set, text, legend).
    type Map<'a> = (frost_core::Entity, &'a str, &'a Terrain, &'a str, &'a str);
    let pictures: Vec<Vec<Map>> = vec![
        vec![(first, "m.png", &both, a, "")],
        // A moment drawn aside (a seek, `{step}`, `{from}`) then the game again: other text
        // under the same entity, then the first text back.
        vec![(first, "m.png", &both, b, "")],
        vec![(first, "m.png", &both, a, "")],
        // The entity gone and another in its slot with other text, and two maps on one picture.
        vec![(again, "m.png", &both, b, ""), (second, "m.png", &both, a, "")],
        // The same entity drawing another picture with another set, then another legend.
        vec![(again, "c.png", &corners, a, ""), (second, "m.png", &both, a, "g")],
        // A scene loaded again: every map as it was first.
        vec![(first, "m.png", &both, a, "")],
    ];
    let mut kept = crate::picked::Kept::default();
    for (at, maps) in pictures.iter().enumerate() {
        for &(entity, image, set, text, legend) in maps {
            let lines: Vec<_> = found(text).collect();
            let now = kept.of(entity, (image, set), text, &lines, legend).cells.clone();
            let mut fresh = crate::picked::Kept::default();
            let afresh = fresh.of(entity, (image, set), text, &lines, legend).cells.clone();
            assert_eq!(now, afresh, "picture {at}, {image}, legend {legend:?}:\n{text}");
        }
        kept.drawn();
    }
}

/// What laying a map out costs, counted by hand: `FROST_LAYOUT_KIND` (`tiles`, the legend's
/// tile on three cells in five with no set; `terrain`, those cells a 47-tile set's; `corners`,
/// every cell one of a corner set's two terrains), 256 by 256 cells, laid out whole
/// `FROST_LAYOUT_ROUNDS` times; with `FROST_LAYOUT_WRITE=1` a cell of the map is changed
/// before each, as a script's write. Run the test binary under `/usr/bin/time -l` at two
/// counts of rounds: the instructions between, over the rounds, are a picture's (or a write's
/// and a picture's).
#[test]
#[ignore = "by hand: a count of instructions, read by /usr/bin/time -l"]
fn laying_a_map_out_is_counted_by_hand() {
    let kind = std::env::var("FROST_LAYOUT_KIND").unwrap_or_else(|_| "terrain".to_owned());
    let rounds: usize = std::env::var("FROST_LAYOUT_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let writes = std::env::var("FROST_LAYOUT_WRITE").is_ok_and(|on| on == "1");
    let there = |x: usize, y: usize| (x * 7 + y * 13 + (x * y) % 3) % 5 < 3;
    let (on, off) = match kind.as_str() {
        "tiles" => ('#', '.'),
        "corners" => ('w', 's'),
        _ => ('g', '.'),
    };
    let mut rows: String = (0..256)
        .map(|y| (0..256).map(|x| if there(x, y) { on } else { off }).collect::<String>() + "\n")
        .collect();
    let masks = arrangements(Match::Both);
    let both =
        Terrain::read("both", &sheet(&masks.iter().map(|&mask| cell_key('g', mask)).collect::<Vec<_>>(), 8));
    let pairs: Vec<_> = (0..16u8)
        .map(|bits| corner_key([8, 4, 2, 1].map(|bit| if bits & bit != 0 { 'w' } else { 's' })))
        .collect();
    let corners = Terrain::read("corners", &sheet(&pairs, 4)).unwrap();
    let both = both.unwrap();
    let set = match kind.as_str() {
        "tiles" => None,
        "corners" => Some(&corners),
        _ => Some(&both),
    };
    let lines: Vec<_> = found(&rows).collect();
    let mut kept = crate::picked::Kept::default();
    let entity = frost_core::World::new().spawn();
    let mut sum = 0.0f32;
    for round in 0..rounds {
        if writes {
            // One cell of the middle line, on and off by turns: what `kit.put` writes.
            let at = 128 * 257 + 128;
            let now = if round % 2 == 0 { off } else { on };
            rows.replace_range(at..at + 1, &now.to_string());
        }
        let picked = set.map(|set| kept.of(entity, ("tiles.png", set), &rows, &lines, "#"));
        let sheet = crate::tilemap::Sheet {
            image: 1,
            width: 128,
            height: 96,
            spread: (128, 96),
            tile: 16,
            tall: 0,
            terrain: picked,
        };
        crate::tilemap::laid(&rows, &lines, "#", sheet, [-1e6, -1e6, 1e6, 1e6], |quad| sum += quad.uv[0]);
        kept.drawn();
    }
    println!("{kind}: {rounds} rounds, writes {writes}, {sum}");
}

#[test]
fn a_map_spelling_the_picture_s_path_otherwise_finds_its_set() {
    let set = Terrain::read("corners", "gg\ngg").unwrap();
    let sets = vec![(plain("./art//meadow.png"), set)];
    assert_eq!(sets[0].0, "art/meadow.png", "the project's spelling made plain");
    for spelled in
        ["art/meadow.png", "./art/meadow.png", "art\\meadow.png", "art/x/../meadow.png", "art//meadow.png"]
    {
        assert!(set_of(&sets, spelled).is_some(), "{spelled}");
    }
    for other in ["meadow.png", "art/meadow.PNG", "../art/meadow.png", "art/x/meadow.png"] {
        assert!(set_of(&sets, other).is_none(), "{other}");
    }
}
