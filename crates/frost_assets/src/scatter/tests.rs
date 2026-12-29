use super::*;

/// The meadow fixture's art folder.
fn art() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/meadow/art")
}

fn beside(name: &str) -> Result<Vec<u8>, String> {
    std::fs::read(art().join(name)).map_err(|error| format!("{name}: {error}"))
}

fn cooked(source: &str) -> Result<Scatter, String> {
    Scatter::from_bytes(&cook(source.as_bytes(), &beside)?)
}

#[test]
fn the_meadow_s_scatter_is_the_same_bytes_every_time_and_reads_back_as_it_was_written() {
    let source = std::fs::read(art().join("meadow.scatter.toml")).unwrap();
    let bytes = cook(&source, &beside).unwrap();
    assert_eq!(cook(&source, &beside).unwrap(), bytes);
    let scatter = Scatter::from_bytes(&bytes).unwrap();
    assert_eq!(scatter.to_bytes(), bytes);
    assert_eq!(scatter.kinds.len(), 8);
    // The table's hash, so the same file gives the same places on every machine and route.
    let counts: Vec<(usize, [u32; 4])> =
        scatter.kinds.iter().map(|kind| (kind.placed.len(), kind.dropped)).collect();
    assert_eq!(
        crate::sha256::sha256(&bytes)[..23],
        *"sha256:373576d88306e7a8",
        "{} places: {counts:?}",
        scatter.count()
    );
}

#[test]
fn a_place_stands_only_where_its_kind_s_rules_let_it_and_every_drop_is_counted() {
    let file = |kind: &str| format!("ground = \"hills.ground.toml\"\nseed = 3\ncell = 8\nkinds = [{kind}]\n");
    let all = cooked(&file("{ model = \"a.glb\", density = 4 }")).unwrap();
    let flat = cooked(&file("{ model = \"a.glb\", density = 4, slope = [0, 10] }")).unwrap();
    let low = cooked(&file("{ model = \"a.glb\", density = 4, height = [0, 3] }")).unwrap();
    let rock =
        cooked(&file("{ model = \"a.glb\", density = 4, layers = [\"rock.png\"], least = 0.5 }")).unwrap();
    let ground = crate::Ground::from_bytes(
        &crate::ground::cook(&beside("hills.ground.toml").unwrap(), &beside, 4).unwrap(),
    )
    .unwrap();
    let wanted = all.kinds[0].placed.len() + all.kinds[0].dropped.iter().sum::<u32>() as usize;
    for (scatter, reason) in [(&flat, 1), (&low, 2), (&rock, 3)] {
        let kind = &scatter.kinds[0];
        assert!(kind.dropped[reason] > 0 && !kind.placed.is_empty(), "{:?}", kind.dropped);
        // The same draws: every place either stands or is counted where it was dropped.
        assert_eq!(kind.placed.len() + kind.dropped.iter().sum::<u32>() as usize, wanted);
    }
    for place in &flat.kinds[0].placed {
        let (_, normal) = ground.at(place.at[0], place.at[2]).unwrap();
        assert!(normal[1] >= sin_cos(10f64.to_radians()).1 as f32 - 1e-6);
    }
    for place in &low.kinds[0].placed {
        assert!(ground.at(place.at[0], place.at[2]).unwrap().0 <= 3.0);
    }
    let rock_layer = 3;
    for place in &rock.kinds[0].placed {
        let height = ground.at(place.at[0], place.at[2]).unwrap().0;
        assert!(ground.weights(place.at[0], place.at[2], height)[rock_layer] >= 0.5);
    }
}

#[test]
fn a_kind_with_a_drift_stands_in_patches_and_one_without_stands_where_it_did() {
    let file = |kind: &str| format!("ground = \"hills.ground.toml\"\nseed = 3\ncell = 8\nkinds = [{kind}]\n");
    let all = cooked(&file("{ model = \"a.glb\", density = 4 }")).unwrap();
    let drifts = cooked(&file("{ model = \"a.glb\", density = 4, drift = 12 }")).unwrap();
    let (all, kind) = (&all.kinds[0], &drifts.kinds[0]);
    // The same draws: a place in a drift is where it was without, the others are counted.
    assert!(
        kind.dropped[3] > 0
            && kind.placed.len() * 5 > all.placed.len()
            && kind.placed.len() * 2 < all.placed.len()
    );
    assert_eq!(kind.placed.len() + kind.dropped.iter().sum::<u32>() as usize, all.placed.len());
    assert!(kind.placed.iter().all(|place| all.placed.contains(place)));
    // In patches: of the 12 m squares of the ground, many hold none and some hold many.
    let mut squares = std::collections::BTreeMap::new();
    for place in &kind.placed {
        *squares
            .entry(((place.at[0] / 12.0).floor() as i32, (place.at[2] / 12.0).floor() as i32))
            .or_insert(0) += 1;
    }
    let even = all.placed.len() / 113;
    assert!(
        squares.len() < 90 && squares.values().any(|many| *many > even * 2 / 3),
        "{} squares",
        squares.len()
    );
    assert!(cooked(&file("{ model = \"a.glb\", density = 4, drift = 0.5 }")).is_err());
}

#[test]
fn a_place_is_sunk_by_its_size_and_leans_toward_the_slope_by_its_tilt() {
    let file = |extra: &str| {
        let kind = format!("model = \"a.glb\", density = 2, scale = [2, 2], tall = [1.5, 1.5]{extra}");
        format!("ground = \"hills.ground.toml\"\nkinds = [{{ {kind} }}]\n")
    };
    let upright = cooked(&file("")).unwrap();
    let sunk = cooked(&file(", sink = 0.1")).unwrap();
    let leaning = cooked(&file(", tilt = 1")).unwrap();
    let ground = crate::Ground::from_bytes(
        &crate::ground::cook(&beside("hills.ground.toml").unwrap(), &beside, 4).unwrap(),
    )
    .unwrap();
    for ((a, b), c) in upright.kinds[0].placed.iter().zip(&sunk.kinds[0].placed).zip(&leaning.kinds[0].placed)
    {
        assert_eq!(a.scale, [2.0, 3.0, 2.0]);
        assert!((a.at[1] - b.at[1] - 0.3).abs() < 1e-4, "sunk 0.1 times 2 times 1.5");
        // Turned about up alone, and leaning: its up is the ground's normal.
        assert!(a.turn[0].abs() < 1e-6 && a.turn[2].abs() < 1e-6);
        let [x, y, z, w] = c.turn;
        let up = [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)];
        let (_, normal) = ground.at(c.at[0], c.at[2]).unwrap();
        for axis in 0..3 {
            assert!((up[axis] - normal[axis]).abs() < 1e-4, "{up:?} {normal:?}");
        }
    }
}

#[test]
fn the_angles_are_worked_out_alike_everywhere_and_close_to_the_machine_s() {
    for step in -720..=720 {
        let x = f64::from(step) * 0.0137;
        let (sine, cosine) = sin_cos(x);
        assert!((sine - x.sin()).abs() < 1e-14 && (cosine - x.cos()).abs() < 1e-14, "{x}");
    }
}

#[test]
fn a_file_that_is_not_a_scatter_says_what_is_wrong_with_it() {
    let refused = |text: &str| cooked(text).unwrap_err();
    assert!(refused("seed = 1\n").contains("ground"));
    assert!(refused("ground = \"hills.ground.toml\"\nwind = 1\nkinds = []\n").contains("`wind`"));
    let layer =
        refused("ground = \"hills.ground.toml\"\nkinds = [{ model = \"a.glb\", layers = [\"sand.png\"] }]\n");
    assert!(layer.contains("grass.png"), "{layer}");
    let range = refused("ground = \"hills.ground.toml\"\nkinds = [{ model = \"a.glb\", far = [50, 10] }]\n");
    assert!(range.contains("`far`"), "{range}");
    assert!(Scatter::from_bytes(b"VSCT").is_err());
}

#[test]
fn a_kind_s_sway_is_kept_after_the_places_and_a_table_that_sways_nothing_is_as_it_was() {
    let file = |sway: &str| {
        format!(
            "ground = \"hills.ground.toml\"\ncell = 8\nkinds = [{{ model = \"a.glb\", density = 1 }}, \
             {{ model = \"b.glb\", density = 1{sway} }}]\n"
        )
    };
    let still = cook(file("").as_bytes(), &beside).unwrap();
    let swaying = cook(file(", sway = 0.5").as_bytes(), &beside).unwrap();
    assert_eq!(swaying.len(), still.len() + 8, "a sway for each kind, after every place");
    assert_eq!(swaying[..still.len()], still[..]);
    let read = Scatter::from_bytes(&swaying).unwrap();
    assert_eq!(read.kinds.iter().map(|kind| kind.sway).collect::<Vec<_>>(), [0.0, 0.5]);
    assert_eq!(read.to_bytes(), swaying);
    assert!(Scatter::from_bytes(&still).unwrap().kinds.iter().all(|kind| kind.sway == 0.0));
    let wrong = cook(file(", sway = 9").as_bytes(), &beside).unwrap_err();
    assert!(wrong.contains("sway"), "{wrong}");
}

/// A kind's material and its own numbers are kept after the sways, in a table that has any;
/// one with none is the bytes it always was, and one that only sways too.
#[test]
fn a_kind_s_material_and_numbers_are_kept_last_and_a_table_with_none_is_as_it_was() {
    let file = |more: &str| {
        format!(
            "ground = \"hills.ground.toml\"\ncell = 8\nkinds = [{{ model = \"a.glb\", density = 1 }}, \
             {{ model = \"b.glb\", density = 1{more} }}]\n"
        )
    };
    let plain = cook(file("").as_bytes(), &beside).unwrap();
    let named = cook(file(", material = \"leaves\", p = [1, 0.5, 0, 2]").as_bytes(), &beside).unwrap();
    // A sway a kind, then a name's length and four numbers a kind, and the one name.
    assert_eq!(named.len(), plain.len() + 8 + 2 * 20 + 6);
    assert_eq!(named[..plain.len()], plain[..]);
    let read = Scatter::from_bytes(&named).unwrap();
    assert_eq!(read.kinds.iter().map(|kind| kind.material.as_str()).collect::<Vec<_>>(), ["", "leaves"]);
    assert_eq!(read.kinds[1].p, [1.0, 0.5, 0.0, 2.0]);
    assert_eq!(read.to_bytes(), named);
    let both = cook(file(", sway = 0.5, p = [0, 0, 0, 1]").as_bytes(), &beside).unwrap();
    let read = Scatter::from_bytes(&both).unwrap();
    assert_eq!((read.kinds[1].sway, read.kinds[1].p[3], read.kinds[1].material.as_str()), (0.5, 1.0, ""));
    assert!(Scatter::from_bytes(&plain).unwrap().kinds.iter().all(|kind| kind.material.is_empty()));
    let wrong = cook(file(", p = [1, 2]").as_bytes(), &beside).unwrap_err();
    assert!(wrong.contains("`p`"), "{wrong}");
    let wrong = cook(file(", material = 3").as_bytes(), &beside).unwrap_err();
    assert!(wrong.contains("`material`"), "{wrong}");
}

/// A file that would place more than `MOST` is refused having placed one more, not all of
/// them first: three kinds as dense as can be over the fields are 4.9 million places.
#[test]
fn a_scatter_past_its_most_stops_placing_and_is_refused() {
    let kind = "{ model = \"a.glb\", density = 10000 }";
    let source =
        format!("ground = \"hills.ground.toml\"\nseed = 3\ncell = 8\nkinds = [{kind}, {kind}, {kind}]\n");
    let refused = cooked(&source).unwrap_err();
    assert!(refused.contains(&format!("places {}", MOST + 1)), "{refused}");
}

/// A kind with `places` stands where its file says, beside kinds placed by seed, whose
/// places it does not move; a scatter of such kinds alone names no ground; and what a
/// kind with places may not say is refused by its name.
#[test]
fn a_kind_with_places_stands_where_its_file_says_and_moves_no_seeded_place() {
    let read = |name: &str| match name {
        "pines.places" => Ok(b"40 1 40\n-3 2.5 -9  0 1 0 0  2\n".to_vec()),
        other => beside(other),
    };
    let cooked = |text: &str| Scatter::from_bytes(&cook(text.as_bytes(), &read)?);
    let seeded = "{ model = \"a.glb\", density = 2 }";
    let placed = "{ model = \"pine.glb\", places = \"pines.places\", far = [80, 90], cast = false }";
    let alone = cooked(&format!("ground = \"hills.ground.toml\"\ncell = 8\nkinds = [{seeded}]\n")).unwrap();
    let both =
        cooked(&format!("ground = \"hills.ground.toml\"\ncell = 8\nkinds = [{seeded}, {placed}]\n")).unwrap();
    assert_eq!(both.kinds[0], alone.kinds[0], "the seeded kind is as it was");
    let pines = &both.kinds[1];
    assert_eq!((pines.far, pines.cast, pines.dropped), ([80.0, 90.0], false, [0; 4]));
    // In cell order: the one at -z first.
    assert_eq!(pines.placed.len(), 2);
    assert_eq!((pines.placed[0].at, pines.placed[0].scale), ([-3.0, 2.5, -9.0], [2.0; 3]));
    assert_eq!(pines.placed[1].at, [40.0, 1.0, 40.0]);
    // No ground: the places are the whole of it.
    let bare = cooked(&format!("cell = 8\nkinds = [{placed}]\n")).unwrap();
    assert_eq!(bare.kinds[0], *pines);
    assert_eq!(files(format!("cell = 8\nkinds = [{placed}]\n").as_bytes(), &read).unwrap(), ["pines.places"]);
    assert_eq!(places_of(format!("kinds = [{placed}]\n").as_bytes()), ["pines.places"]);

    let refused = |text: &str| cooked(text).unwrap_err();
    let rules = refused("kinds = [{ model = \"a.glb\", places = \"pines.places\", density = 2 }]\n");
    assert!(rules.contains("`density` beside `places`"), "{rules}");
    let nowhere = refused("kinds = [{ model = \"a.glb\", density = 2 }]\n");
    assert!(nowhere.contains("has no `places`") && nowhere.contains("ground"), "{nowhere}");
    let line = refused("kinds = [{ model = \"a.glb\", places = \"hills.ground.toml\" }]\n");
    assert!(line.starts_with("its places, hills.ground.toml: line "), "{line}");
}

#[test]
fn a_kind_s_impostor_is_a_part_of_the_picture_or_none_and_a_table_that_says_none_is_the_bytes_it_was() {
    let cooked = |more: &str| {
        let file = format!("cell = 16\nkinds = [{{ model = \"pine.gltf\", places = \"p.places\"{more} }}]\n");
        cook(file.as_bytes(), &|_| Ok(b"0 0 0\n4 0 2\n".to_vec()))
    };
    for size in ["-0.05", "1.01", "2", "nan", "inf", "-inf", "true", "\"0.05\""] {
        let wrong = cooked(&format!(", impostor = {size}")).unwrap_err();
        assert!(wrong.contains("`impostor`"), "{size}: {wrong}");
    }
    let plain = cooked("").unwrap();
    for (said, size) in [("0", 0.0), ("0.05", 0.05)] {
        let bytes = cooked(&format!(", impostor = {said}")).unwrap();
        let scatter = Scatter::from_bytes(&bytes).unwrap();
        assert!(bytes.starts_with(&plain) && scatter.to_bytes() == bytes);
        assert_eq!(scatter.kinds[0].impostor, Some(size));
    }
    assert_eq!(Scatter::from_bytes(&plain).unwrap().kinds[0].impostor, None);
    assert_eq!(
        files(b"cell = 16\nkinds = [{ model = \"pine.gltf\", places = \"p.places\" }]\n", &|_| Err(
            String::new()
        )),
        Ok(vec!["p.places".to_owned()])
    );
}

#[test]
fn a_kind_may_say_its_see_through_parts_write_depth_and_a_table_that_does_not_is_the_bytes_it_was() {
    let cooked = |more: &str| {
        let file =
            format!("cell = 16\nkinds = [{{ model = \"river.gltf\", places = \"p.places\"{more} }}]\n");
        cook(file.as_bytes(), &|_| Ok(b"0 0 0\n".to_vec()))
    };
    for how in ["true", "\"\"", "\"read\"", "1"] {
        let wrong = cooked(&format!(", depth = {how}")).unwrap_err();
        assert!(wrong.contains("`depth`"), "{how}: {wrong}");
    }
    let (plain, bytes) = (cooked("").unwrap(), cooked(", depth = \"write\"").unwrap());
    let scatter = Scatter::from_bytes(&bytes).unwrap();
    assert!(bytes.starts_with(&plain) && scatter.to_bytes() == bytes && scatter.kinds[0].writes_depth);
    assert!(!Scatter::from_bytes(&plain).unwrap().kinds[0].writes_depth);
    assert!(Scatter::from_bytes(&bytes[..bytes.len() - 4]).is_err());
}

#[test]
fn a_table_names_what_it_says_more_of_so_far_pictures_and_cover_are_never_taken_for_one_another() {
    let table = |kinds: &str| {
        let file = format!("ground = \"hills.ground.toml\"\nkinds = [{kinds}]\n");
        cook(file.as_bytes(), &beside).unwrap()
    };
    let grown = |table: &Scatter| table.kinds.iter().map(|kind| kind.grown.is_some()).collect::<Vec<_>>();
    let sizes = |table: &Scatter| table.kinds.iter().map(|kind| kind.impostor).collect::<Vec<_>>();
    let far = "{ model = \"pine.gltf\", density = 0.5, impostor = 0.04 }";
    let turf = "{ model = \"turf.gltf\", density = 90, grown = true, far = [20, 30] }";
    for (kinds, grows, far, word) in [
        (far.to_owned(), vec![false], vec![Some(0.04)], IMPOSTORS),
        (turf.to_owned(), vec![true], vec![None], GROWN),
        (format!("{far}, {turf}"), vec![false, true], vec![Some(0.04), None], IMPOSTORS | GROWN),
        (format!("{turf}, {far}"), vec![true, false], vec![None, Some(0.04)], IMPOSTORS | GROWN),
    ] {
        let bytes = table(&kinds);
        let read = Scatter::from_bytes(&bytes).unwrap();
        assert_eq!((grown(&read), sizes(&read)), (grows, far), "{kinds}");
        assert_eq!(read.to_bytes(), bytes, "{kinds}");
        // The word is where the table that says no more ends.
        let mut plain = read.clone();
        for kind in &mut plain.kinds {
            (kind.impostor, kind.grown) = (None, None);
            // Its material and numbers are written, as before the word.
            kind.p[3] = 1.0;
        }
        let at = plain.to_bytes().len();
        assert_eq!(bytes[at..at + 4], word.to_le_bytes(), "{kinds}");
        // One it does not know is refused, and so is a table that ends before what it names.
        let mut other = bytes.clone();
        other[at] |= 8;
        assert!(Scatter::from_bytes(&other).unwrap_err().contains("VSCT"), "{kinds}");
        assert!(Scatter::from_bytes(&bytes[..bytes.len() - 4]).is_err(), "{kinds}");
        other = bytes;
        other.extend([0; 4]);
        assert!(Scatter::from_bytes(&other).is_err(), "{kinds}: and more after it");
    }
}
