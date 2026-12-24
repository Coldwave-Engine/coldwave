use super::*;

/// A 2D world with an emitter called "e" at (10, 20) with `look`.
fn made(look: &[(&str, Value)]) -> (World, Entity) {
    let mut world = World::new();
    world.declare(crate::Space::Two.transform()).unwrap();
    world.declare(emitter_schema()).unwrap();
    world.declare(burst_schema()).unwrap();
    let emitter = world.spawn();
    world.name(emitter, "e").unwrap();
    let (transform, part) = (world.component("Transform").unwrap(), world.component(EMITTER).unwrap());
    world.insert(emitter, transform).unwrap();
    world.insert(emitter, part).unwrap();
    world.set(emitter, transform, "x", Value::F32(10.0)).unwrap();
    world.set(emitter, transform, "y", Value::F32(20.0)).unwrap();
    for (field, value) in look {
        world.set(emitter, part, field, value.clone()).unwrap();
    }
    (world, emitter)
}

fn text(words: &str) -> Value {
    Value::Str(words.to_owned())
}

/// Ages every burst by `steps` sixtieths of a second.
fn steps(world: &mut World, steps: usize) {
    for _ in 0..steps {
        age(world, 1.0 / 60.0).unwrap();
    }
}

#[test]
fn a_plain_speck_flies_as_it_always_did_to_the_bit() {
    let (mut world, emitter) = made(&[("gravity", Value::F32(-30.0)), ("seed", Value::I32(7))]);
    emit(&mut world, emitter, 5.0).unwrap();
    steps(&mut world, 20);
    let burst = world.component(BURST).unwrap();
    let made = world.entities(burst).next().unwrap();
    let time = number(&world, made, burst, "time");
    for (i, speck) in specks(&world, false).list.iter().enumerate() {
        // The first closed form, written out as it was.
        let n = i as u64;
        let (a, c) = (hashed(7, n, 1), hashed(7, n, 3));
        let fast = 3.0 * (0.5 + 0.5 * c);
        let tilt = (30.0 * (2.0 * a - 1.0)).to_radians();
        let way = [libm::sin(tilt), libm::cos(tilt)];
        let x = (10.0 + way[0] * fast * time + 0.0) as f32;
        let y = (20.0 + way[1] * fast * time + -30.0 * time * time / 2.0) as f32;
        assert_eq!([speck.at[0].to_bits(), speck.at[1].to_bits()], [x.to_bits(), y.to_bits()], "speck {i}");
        assert_eq!((speck.turn, speck.trail), (0.0, None));
    }
}

#[test]
fn a_rate_lets_specks_go_each_step_and_carries_the_part_it_owes() {
    let (mut world, emitter) = made(&[("rate", Value::F32(45.0)), ("life", Value::F32(10.0))]);
    let part = world.component(EMITTER).unwrap();
    steps(&mut world, 10);
    // 45 a second is three quarters of a speck a step: 7 let go in 10 steps, half owed.
    assert_eq!(world.get(emitter, part, "fired").unwrap(), Value::I32(7));
    let Value::F32(owed) = world.get(emitter, part, "owed").unwrap() else { panic!("a number") };
    assert!((owed - 0.5).abs() < 1e-4, "{owed}");
    assert_eq!(specks(&world, false).list.len(), 7);
    // Past the most alive at once, it lets go only what there is room for.
    world.set(emitter, part, "rate", Value::F32(60.0 * 20_000.0)).unwrap();
    steps(&mut world, 1);
    assert_eq!(specks(&world, false).list.len() as i64, MOST_SPECKS);
}

#[test]
fn shapes_set_specks_off_where_they_say() {
    for (shape, check) in [
        ("ring", (|x: f64, y: f64| ((x * x + y * y).sqrt() - 15.0).abs() < 1e-3) as fn(f64, f64) -> bool),
        ("circle", |x, y| (x * x + y * y).sqrt() <= 15.0 + 1e-3),
        ("box", |x, y| x.abs() <= 15.0 + 1e-3 && y.abs() <= 4.0 + 1e-3),
        ("line", |x, y| x.abs() <= 15.0 + 1e-3 && y == 0.0),
    ] {
        let look = [
            ("shape", text(shape)),
            ("w", Value::F32(30.0)),
            ("h", Value::F32(8.0)),
            ("speed", Value::F32(0.0)),
        ];
        let (mut world, emitter) = made(&look);
        emit(&mut world, emitter, 50.0).unwrap();
        let specks = specks(&world, false).list;
        assert!(
            specks.iter().all(|s| check(f64::from(s.at[0]) - 10.0, f64::from(s.at[1]) - 20.0)),
            "{shape}"
        );
        let spread: std::collections::HashSet<u32> = specks.iter().map(|s| s.at[0].to_bits()).collect();
        assert!(spread.len() > 40, "{shape}: the specks are spread over it");
    }
    let (mut world, emitter) = made(&[("shape", text("star"))]);
    assert!(emit(&mut world, emitter, 1.0).unwrap_err().starts_with("E0563"));
    let (mut world, emitter) = made(&[("sizes", text("1 two"))]);
    assert!(emit(&mut world, emitter, 1.0).unwrap_err().contains("`two`"));
}

#[test]
fn drag_slows_a_vortex_turns_and_a_pull_draws_in() {
    // Out of a ring at 30 across with no launch, turned 90 degrees a second: after half a
    // second each is 45 degrees round, as far out.
    let look = [
        ("shape", text("ring")),
        ("w", Value::F32(30.0)),
        ("speed", Value::F32(0.0)),
        ("vortex", Value::F32(90.0)),
    ];
    let (mut world, emitter) = made(&look);
    emit(&mut world, emitter, 8.0).unwrap();
    let before = specks(&world, false).list;
    steps(&mut world, 30);
    for (was, now) in before.iter().zip(specks(&world, false).list) {
        let angle = |s: &Speck| libm::atan2(f64::from(s.at[1]) - 20.0, f64::from(s.at[0]) - 10.0);
        let far = (f64::from(now.at[0]) - 10.0).hypot(f64::from(now.at[1]) - 20.0);
        let turned = (angle(&now) - angle(was)).rem_euclid(std::f64::consts::TAU);
        assert!(
            (far - 15.0).abs() < 1e-3 && (turned - std::f64::consts::FRAC_PI_4).abs() < 1e-3,
            "{far} {turned}"
        );
    }
    // Drag: a speck launched at 100 units a second against a drag of 5 stops short of 20.
    let (mut world, emitter) = made(&[
        ("speed", Value::F32(100.0)),
        ("drag", Value::F32(5.0)),
        ("spread", Value::F32(0.0)),
        ("life", Value::F32(5.0)),
    ]);
    emit(&mut world, emitter, 1.0).unwrap();
    steps(&mut world, 240);
    let y = f64::from(specks(&world, false).list[0].at[1]) - 20.0;
    assert!(y > 9.0 && y < 20.0, "{y}");
    // A pull from a ring draws a still speck in.
    let look = [
        ("shape", text("ring")),
        ("w", Value::F32(40.0)),
        ("speed", Value::F32(0.0)),
        ("radial", Value::F32(-20.0)),
        ("life", Value::F32(2.0)),
    ];
    let (mut world, emitter) = made(&look);
    emit(&mut world, emitter, 1.0).unwrap();
    steps(&mut world, 60);
    let s = specks(&world, false).list[0];
    let far = (f64::from(s.at[0]) - 10.0).hypot(f64::from(s.at[1]) - 20.0);
    assert!((far - 10.0).abs() < 0.2, "20 out, pulled in 10 in a second: {far}");
}

#[test]
fn curves_spin_and_trails_follow_a_speck_s_life() {
    let look = [
        ("sizes", text("2 6 0")),
        ("colors", text("0xff0000 0x0000ff")),
        ("alphas", text("0 1")),
        ("spin", Value::F32(360.0)),
        ("trail", Value::F32(0.1)),
        ("life", Value::F32(2.0)),
    ];
    let (mut world, emitter) = made(&look);
    emit(&mut world, emitter, 3.0).unwrap();
    steps(&mut world, 30);
    let all = specks(&world, false);
    let s = all.list[0];
    // A quarter of its life: halfway from the first size key to the second.
    assert!((s.size - 4.0).abs() < 1e-4 && (s.opacity - 0.25).abs() < 1e-4, "{s:?}");
    assert_eq!(s.color, [191, 0, 64]);
    // Half a second at between 180 and 360 degrees a second, either way.
    assert!((90f32.to_radians()..=180f32.to_radians() + 1e-4).contains(&s.turn.abs()), "{}", s.turn);
    let trail = &all.trails[s.trail.unwrap() as usize..][..TRAIL_POINTS];
    assert_eq!(trail[TRAIL_POINTS - 1], s.at, "a trail ends at its speck");
    assert!(trail[0] != s.at);
    assert_eq!(all.trails.len(), 3 * TRAIL_POINTS);
}

#[test]
fn a_sheet_shows_the_cell_a_speck_s_life_has_come_to() {
    let (mut world, emitter) = made(&[("cells_across", Value::I32(4)), ("cells_down", Value::I32(2))]);
    emit(&mut world, emitter, 1.0).unwrap();
    assert_eq!(specks(&world, true).list[0].sheet, [0.0, 0.0, 0.25, 0.5]);
    // Six tenths of a life: the fifth of eight cells, the first of the second row.
    steps(&mut world, 36);
    assert_eq!(specks(&world, true).list[0].sheet, [0.0, 0.5, 0.25, 0.5]);
    let (mut world, emitter) = made(&[]);
    emit(&mut world, emitter, 1.0).unwrap();
    assert_eq!(specks(&world, false).list[0].sheet, [0.0, 0.0, 1.0, 1.0], "a sheet of one: the whole");
}

#[test]
fn a_frame_of_specks_is_filled_into_the_room_the_last_had_and_is_the_same() {
    let look = [("sizes", text("2 6 0")), ("trail", Value::F32(0.1)), ("depth_fade", Value::F32(0.5))];
    let (mut world, emitter) = made(&look);
    emit(&mut world, emitter, 40.0).unwrap();
    steps(&mut world, 10);
    emit(&mut world, emitter, 30.0).unwrap();
    let mut kept = Specks::default();
    kept.fill(&world, true);
    let room = (kept.list.capacity(), kept.trails.capacity());
    steps(&mut world, 5);
    kept.fill(&world, true);
    assert_eq!(kept.list, specks(&world, true).list, "the same specks either way");
    assert_eq!(kept.trails, specks(&world, true).trails);
    assert_eq!((kept.list.capacity(), kept.trails.capacity()), room, "no more room asked for");
    assert!(kept.list.iter().all(|speck| speck.depth_fade == 0.5), "each burst keeps its emitter's");
}

#[test]
fn depth_fade_is_added_so_a_world_that_never_sets_it_keeps_its_checksum() {
    let (mut world, emitter) = made(&[]);
    emit(&mut world, emitter, 3.0).unwrap();
    let before = world.checksum();
    let part = world.component(EMITTER).unwrap();
    world.set(emitter, part, "depth_fade", Value::F32(0.5)).unwrap();
    assert_ne!(world.checksum(), before);
    world.set(emitter, part, "depth_fade", Value::F32(0.0)).unwrap();
    assert_eq!(world.checksum(), before, "set and put back is as never set");
}

#[test]
fn the_material_numbers_are_added_so_a_world_that_never_sets_them_keeps_its_checksum() {
    let (mut world, emitter) = made(&[]);
    emit(&mut world, emitter, 3.0).unwrap();
    let before = world.checksum();
    let part = world.component(EMITTER).unwrap();
    for (field, set, default) in [
        ("glow", 2.5, 1.0),
        ("core", 1.0, 0.0),
        ("shade", 0.6, 0.0),
        ("erode", 0.2, 0.0),
        ("erode_end", 0.9, 0.0),
        ("lit", 1.0, 0.0),
    ] {
        world.set(emitter, part, field, Value::F32(set)).unwrap();
        assert_ne!(world.checksum(), before, "{field}");
        world.set(emitter, part, field, Value::F32(default)).unwrap();
        assert_eq!(world.checksum(), before, "{field} set and put back is as never set");
    }
}

#[test]
fn a_speck_carries_its_glow_core_and_shade_and_erodes_over_its_life_only_from_a_sheet() {
    let (mut world, emitter) = made(&[("glow", Value::F32(2.5)), ("life", Value::F32(2.0))]);
    emit(&mut world, emitter, 2.0).unwrap();
    steps(&mut world, 30);
    let speck = specks(&world, true).list[0];
    assert_eq!(
        (speck.glow, speck.core, speck.shade, speck.erode),
        (2.5, 0.0, 0.0, None),
        "a picture of colour"
    );
    let look = [
        ("life", Value::F32(2.0)),
        ("core", Value::F32(1.0)),
        ("shade", Value::F32(0.5)),
        ("erode", Value::F32(0.2)),
        ("erode_end", Value::F32(0.8)),
    ];
    let (mut world, emitter) = made(&look);
    emit(&mut world, emitter, 2.0).unwrap();
    steps(&mut world, 60);
    let speck = specks(&world, true).list[0];
    assert_eq!((speck.glow, speck.core, speck.shade), (1.0, 1.0, 0.5));
    let erode = speck.erode.expect("an effect sheet");
    assert!((erode - 0.5).abs() < 1e-3, "halfway through its life, halfway from 0.2 to 0.8: {erode}");
}

#[test]
fn a_speck_facing_its_velocity_carries_where_it_was_stretch_seconds_before() {
    let look = [
        ("face", Value::Str("velocity".to_owned())),
        ("stretch", Value::F32(0.1)),
        ("speed", Value::F32(10.0)),
        ("spread", Value::F32(0.0)),
        ("life", Value::F32(2.0)),
    ];
    let (mut world, emitter) = made(&look);
    emit(&mut world, emitter, 1.0).unwrap();
    steps(&mut world, 30);
    let speck = specks(&world, true).list[0];
    assert_eq!(speck.face, Face::Velocity);
    let gone: f32 = (0..3).map(|i| (speck.at[i] - speck.from[i]).powi(2)).sum::<f32>().sqrt();
    assert!((0.5..=1.0).contains(&gone), "a tenth of a second at half to all of 10 a second: {gone}");
    let (mut world, emitter) = made(&[("face", Value::Str("ground".to_owned()))]);
    emit(&mut world, emitter, 1.0).unwrap();
    steps(&mut world, 10);
    let speck = specks(&world, true).list[0];
    assert_eq!((speck.face, speck.from), (Face::Ground, speck.at), "any other face is where it is");
    let (mut world, emitter) = made(&[("face", Value::Str("sideways".to_owned()))]);
    let refused = emit(&mut world, emitter, 1.0).unwrap_err();
    assert!(refused.starts_with("E0563") && refused.contains("\"velocity\""), "{refused}");
}

#[test]
fn a_preset_writes_its_fields_first_and_what_is_written_after_it_changes_it() {
    let (mut world, emitter) = made(&[]);
    let part = world.component(EMITTER).unwrap();
    let schema = world.schema(part);
    let names: Vec<_> = presets::PRESETS.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, presets::NAMES, "the words are the presets, in their order");
    for (name, given) in presets::PRESETS {
        for (field, value) in *given {
            let at = schema.field_index(field).unwrap_or_else(|| panic!("{name}: no field {field}"));
            assert_eq!(
                schema.fields()[at].default.field_type(),
                value.value().field_type(),
                "{name}.{field}"
            );
        }
    }
    world.set(emitter, part, "preset", Value::Str("fire".to_owned())).unwrap();
    world.set(emitter, part, "glow", Value::F32(1.5)).unwrap();
    assert_eq!(world.get(emitter, part, "frame"), Ok(Value::Str("flame".to_owned())));
    assert_eq!(world.get(emitter, part, "glow"), Ok(Value::F32(1.5)), "written after: changed");
    assert_eq!(world.get(emitter, part, "preset"), Ok(Value::Str("fire".to_owned())));
    let refused = world.set(emitter, part, "preset", Value::Str("fir".to_owned())).unwrap_err();
    assert_eq!(refused.code(), "E0007");
    assert!(
        refused.to_string().contains("\"fire\"") && refused.to_string().contains("dissolve"),
        "{refused}"
    );
    assert_eq!(
        world.get(emitter, part, "preset"),
        Ok(Value::Str("fire".to_owned())),
        "a refusal writes nothing"
    );
    // Another preset written after it is that preset alone: nothing of the fire is left
    // that it does not give.
    let (mut fresh, alone) = made(&[]);
    fresh.set(alone, part, "preset", Value::Str("impact".to_owned())).unwrap();
    world.set(emitter, part, "preset", Value::Str("impact".to_owned())).unwrap();
    for field in world.schema(part).fields() {
        let name = &field.name;
        assert_eq!(world.get(emitter, part, name), fresh.get(alone, part, name), "{name}");
    }
}

#[test]
fn every_preset_lets_specks_go_that_are_drawn_from_the_engine_s_sheet() {
    for name in presets::NAMES {
        let (mut world, emitter) = made(&[("preset", Value::Str(name.to_owned()))]);
        emit(&mut world, emitter, 3.0).unwrap_or_else(|error| panic!("{name}: {error}"));
        steps(&mut world, 6);
        let list = specks(&world, true).list;
        assert!(!list.is_empty() && list.iter().all(|speck| speck.size > 0.0), "{name}");
    }
}

/// A flash let go by what a player holds is that player's, as what lets it go is.
#[test]
fn a_burst_is_for_whom_its_emitter_is() {
    let (mut world, emitter) = made(&[]);
    let whose = world.declare(crate::for_schema()).unwrap();
    let parent = world.declare(crate::parent_schema()).unwrap();
    let sees = |world: &World, thing| [0, 1].map(|player| world.eyes(crate::PlayerId(player)).see(thing));
    let shared = emit(&mut world, emitter, 1.0).unwrap();
    assert!(!world.has(shared, whose), "an emitter for everyone writes no `For`");
    let hands = world.spawn();
    world.name(hands, "hands").unwrap();
    world.insert(hands, whose).unwrap();
    world.set(hands, whose, "player", Value::I32(1)).unwrap();
    world.insert(emitter, parent).unwrap();
    world.set(emitter, parent, "of", text("hands")).unwrap();
    let flash = emit(&mut world, emitter, 1.0).unwrap();
    assert_eq!((sees(&world, flash), sees(&world, shared)), ([false, true], [true, true]));
}
