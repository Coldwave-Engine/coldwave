//! Streaming residency is deterministic world state, including pending work.
use frost_core::{Cell, Data, DataKey, Schema, Stream, Value, World};

fn grid() -> (World, Stream) {
    let mut w = World::new();
    let t =
        w.declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0))).unwrap();
    let mut cells = Vec::new();
    for x in -2..=2 {
        let e = w.spawn();
        w.insert(e, t).unwrap();
        w.set(e, t, "x", Value::F32(x as f32 * 64.0 + 1.0)).unwrap();
        cells.push(Cell { at: [x, 0], things: vec![(format!("thing{x}"), frost_core::stream_row(&w, e))] });
        w.despawn(e);
    }
    let e = w.spawn();
    w.insert(e, t).unwrap();
    w.name(e, "follow").unwrap();
    let grid = Stream { size: 64.0, load: 1, drop: 2, followers: vec!["follow".into()], budget: 1, cells };
    grid.reset(&mut w);
    (w, grid)
}

#[test]
fn budget_hysteresis_negative_coordinates_and_hold_are_deterministic() {
    let (mut w, g) = grid();
    let a = g.step(&mut w).unwrap();
    assert_eq!(a.entered, 1);
    assert!(!a.ready);
    let kept = w.clone();
    let mut sums = Vec::new();
    for _ in 0..3 {
        let r = g.step(&mut w).unwrap();
        assert!(r.entered <= 1);
        sums.push(w.checksum());
    }
    assert!(frost_core::stream_loaded(&w, -0.1, 0.0).unwrap());
    w = kept;
    for sum in sums {
        g.step(&mut w).unwrap();
        assert_eq!(w.checksum(), sum);
    }
    let e = w.named("follow").unwrap();
    let t = w.component("Transform").unwrap();
    w.set(e, t, "x", Value::F32(65.0)).unwrap();
    g.step(&mut w).unwrap();
    assert!(frost_core::stream_loaded(&w, -1.0, 0.0).unwrap(), "drop radius retains -1");
    w.set(e, t, "x", Value::F32(129.0)).unwrap();
    g.step(&mut w).unwrap();
    assert!(!frost_core::stream_loaded(&w, -1.0, 0.0).unwrap());
    frost_core::stream_hold(&mut w, -1.0, 0.0, true).unwrap();
    g.step(&mut w).unwrap();
    assert!(frost_core::stream_loaded(&w, -1.0, 0.0).unwrap());
    assert!(frost_core::stream_hold(&mut w, 9999.0, 0.0, true).unwrap_err().contains("E0579"));
    assert!(frost_core::stream_loaded(&w, f64::NAN, 0.0).is_err());
    assert!(matches!(frost_core::stream_state(&w), Some(Data::Table(_))));
}

/// A world for [`grid`]'s cells whose `Mesh` has, or has not, a field the engine added
/// later; each cell's thing has a Mesh too, its `file` written.
fn meshes(added: bool) -> (World, Stream) {
    let mut w = World::new();
    let t =
        w.declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0))).unwrap();
    let mut mesh = Schema::new("Mesh").field("file", Value::Str(String::new()));
    if added {
        mesh = mesh.field("far", Value::F32(0.0)).added("far");
    }
    let m = w.declare(mesh).unwrap();
    let mut cells = Vec::new();
    for x in -3..=3 {
        let e = w.spawn();
        w.insert(e, t).unwrap();
        w.insert(e, m).unwrap();
        w.set(e, t, "x", Value::F32(x as f32 * 64.0 + 1.0)).unwrap();
        w.set(e, m, "file", Value::Str(format!("art/{x}.glb"))).unwrap();
        cells.push(Cell { at: [x, 0], things: vec![(format!("thing{x}"), frost_core::stream_row(&w, e))] });
        w.despawn(e);
    }
    let e = w.spawn();
    w.insert(e, t).unwrap();
    w.name(e, "follow").unwrap();
    let grid = Stream { size: 64.0, load: 1, drop: 1, followers: vec!["follow".into()], budget: 3, cells };
    grid.reset(&mut w);
    (w, grid)
}

/// The follower walks right and back, so cells leave (their things saved as rows in the
/// world's state, which its checksum covers) and come in again from those rows.
fn walk(w: &mut World, g: &Stream) -> Vec<u64> {
    let e = w.named("follow").unwrap();
    let t = w.component("Transform").unwrap();
    let mut sums = Vec::new();
    for x in [0.0, 70.0, 140.0, 210.0, 140.0, 70.0, 0.0, -70.0, -140.0, 0.0] {
        w.set(e, t, "x", Value::F32(x)).unwrap();
        for _ in 0..3 {
            g.step(w).unwrap();
        }
        sums.push(w.checksum());
    }
    sums
}

/// The promise of [`Schema::added`] holds for a streamed game: an engine component that
/// gains a field holding its default moves none of its checksums, the rows of cells that
/// left included.
#[test]
fn a_field_added_at_its_default_moves_no_streamed_checksum() {
    let (mut before, g) = meshes(false);
    let (mut after, h) = meshes(true);
    let saved = |w: &World| format!("{:?}", frost_core::stream_state(w));
    let (old, new) = (walk(&mut before, &g), walk(&mut after, &h));
    assert!(saved(&before).contains("art/2.glb"), "a cell left and its thing was saved");
    assert_eq!(old, new);
    assert_eq!(saved(&before), saved(&after));
}

/// A row an older engine saved has every field, the added ones at their default; it comes
/// in as the same thing as the row saved now, with nothing of the run moved after.
#[test]
fn a_row_saved_with_every_field_by_an_older_engine_enters_the_same() {
    let (mut w, g) = meshes(true);
    let m = w.component("Mesh").unwrap();
    // The thing of cell 3, as the engine before this one wrote it: `far` and all.
    let mut full = g.clone();
    for (_, row) in &mut full.cells.iter_mut().flat_map(|cell| cell.things.iter_mut()) {
        if let Data::Table(parts) = row {
            for (part, fields) in parts.iter_mut() {
                if let (true, Data::Table(fields)) = (*part == DataKey::Text("Mesh".into()), fields) {
                    fields.push((DataKey::Text("far".into()), Data::Number(0.0)));
                }
            }
        }
    }
    let mut old = w.clone();
    assert_eq!(walk(&mut w, &g), walk(&mut old, &full));
    let thing = |w: &World| {
        let e = w.named("thing0").unwrap();
        (w.get(e, m, "file").unwrap(), w.get(e, m, "far").unwrap())
    };
    assert_eq!(thing(&w), thing(&old));
    assert_eq!(thing(&old), (Value::Str("art/0.glb".into()), Value::F32(0.0)));
    // Written to, the field is saved and comes back.
    let e = w.named("thing0").unwrap();
    w.set(e, m, "far", Value::F32(30.0)).unwrap();
    assert!(
        matches!(frost_core::stream_row(&w, e), Data::Table(ref parts) if format!("{parts:?}").contains("far"))
    );
}
