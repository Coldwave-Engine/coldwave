//! The door to a game's Fusion code as machine code (`src/fusion_native.rs`), through the
//! host that uses it: a real module made into a library by the export's own route
//! (wasm2c and this machine's C compiler), and libraries that are missing or wrong. Every
//! case is an error with a sentence, never a crash of the program that plays.
//!
//! `cargo test -p frost_script --features dotnet,fusion-native --test fusion_native`.
//! Needs wasm2c 1.0.42 (`FROST_WASM2C`, or on the path) and a C compiler; says so and
//! passes without them.
#![cfg(all(feature = "dotnet", feature = "fusion-native"))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use frost_core::{FieldType, Schema, Value, World};
use frost_script::fusion_machine::{Machine, Target};
use frost_script::{fusion, FusionHost};

/// The export's tools, or `None` after saying what is missing.
fn machine() -> Option<Machine> {
    match Machine::find(Target::Desktop, None) {
        Ok(machine) => Some(machine),
        Err(why) => {
            eprintln!("skipping the native door: {why}");
            None
        }
    }
}

fn folder(name: &str) -> PathBuf {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost-door-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("csharp")).unwrap();
    folder
}

fn library(folder: &Path) -> PathBuf {
    folder.join(frost_script::fusion_native_name())
}

/// A world with one part, `Body`, of `rows` things: `x` counts up from 0 and `vx` is 60.
fn world(rows: usize) -> World {
    let mut world = World::new();
    let body =
        world.declare(Schema::new("Body").field("x", Value::F32(0.0)).field("vx", Value::F32(60.0))).unwrap();
    for row in 0..rows {
        let thing = world.spawn();
        world.insert(thing, body).unwrap();
        world.column_f32_mut(body, "x").unwrap().set(row, row as f32);
    }
    world
}

/// The world's parts as a description names them, a `schema` line each.
fn schema(world: &World) -> String {
    let mut text = String::new();
    for component in world.components() {
        let schema = world.schema(component);
        text.push_str(&format!("schema {}", schema.name()));
        for field in schema.fields() {
            let kind = match field.default.field_type() {
                FieldType::F32 => "f32",
                FieldType::I32 => "i32",
                FieldType::F64 => "f64",
                FieldType::U32 => "u32",
                FieldType::Bool => "bool",
                FieldType::Str => "str",
            };
            text.push_str(&format!(" {}:{kind}", field.name));
        }
        text.push('\n');
    }
    text
}

/// A host for the game in `folder` whose one script is described by `description`.
fn host(folder: &Path, world: &World, description: &str) -> FusionHost {
    let mut host = FusionHost::native();
    host.at(folder);
    host.load("main.cs", &format!("{description}{}", schema(world))).unwrap();
    host
}

/// Compiles the trees `source` as a game of one script into `folder`'s library, the way
/// an export does, and gives the script's description.
fn compiled(machine: &Machine, folder: &Path, source: &str) -> String {
    // Machine code's module: its loops cut into chunks of rows, as an export makes it.
    let game = fusion::game_for("Body x:f32 vx:f32", &[("main.cs", source)], true).unwrap();
    machine.build(&game.bytes, Some(&game.owners), folder).unwrap();
    assert!(library(folder).is_file());
    game.descriptions[0].clone()
}

/// A library made of the C `source` alone: a stand-in for a door that answers wrongly.
fn stand_in(folder: &Path, source: &str) {
    let file = folder.join("door.c");
    fs::write(&file, source).unwrap();
    let shared = if std::env::consts::OS == "macos" { "-dynamiclib" } else { "-shared" };
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
    let built =
        Command::new(cc).args([shared, "-fPIC", "-o"]).arg(library(folder)).arg(&file).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
}

const STEP: &str = include_str!("fusion_oracle/step.ir");
const DESCRIBED: &str = "compiled 0\nwants Body\nkeeps \n";

#[test]
fn a_compiled_step_moves_the_world_s_columns_and_keeps_its_numbers_as_the_module_says() {
    let Some(machine) = machine() else { return };
    let folder = folder("steps");
    let description = compiled(&machine, &folder, STEP);
    assert!(
        description.starts_with("compiled 0\nwants Body\nkeeps Turns:i32 Travelled:f64\n"),
        "{description}"
    );
    // 1,001 rows: the four-row loop and its remainder.
    let mut world = world(1001);
    let body = world.component("Body").unwrap();
    let mut host = host(&folder, &world, &description);
    host.settle(&mut world).unwrap();
    let dt = 1.0f32 / 60.0;
    for _ in 0..3 {
        host.step(&mut world, dt).unwrap();
    }
    // `X += Vx * dt`, three times, in single precision as the module does it.
    for (row, x) in world.column_f32(body, "x").unwrap().iter().enumerate() {
        let mut expected = row as f32;
        for _ in 0..3 {
            expected += 60.0f32 * dt;
        }
        assert_eq!(x.to_bits(), expected.to_bits(), "row {row}");
    }
    assert!(world.column_f32(body, "vx").unwrap().iter().all(|vx| vx == 60.0));
    let kept = format!("{:?}", world.state("main.cs"));
    assert!(kept.contains("Turns") && kept.contains("3.0"), "{kept}");
    // A world that grew is lent whole the next step.
    let thing = world.spawn();
    world.insert(thing, body).unwrap();
    host.step(&mut world, dt).unwrap();
    assert_eq!(world.column_f32(body, "x").unwrap().at(1001), 60.0f32 * dt);
    fs::remove_dir_all(folder).unwrap();
}

/// The step's loop cut into chunks of 4,096 rows (`fusion/emit/wide/chunks.rs`) leaves the
/// same bits on 1, 2, 4 and 8 threads, at row counts on either side of a chunk's end, and
/// with rows that fill two threads (`PER_THREAD` in `fusion_native.rs`).
#[test]
fn a_loop_cut_into_chunks_leaves_the_same_bits_on_one_two_four_and_eight_threads() {
    let Some(machine) = machine() else { return };
    let folder = folder("threads");
    let description = compiled(&machine, &folder, STEP);
    let dt = 1.0f32 / 60.0;
    for rows in [0, 1, 4095, 4096, 4097, 3 * 4096 + 5, 100_003, 64 * 4096 + 5] {
        for threads in [1, 2, 4, 8] {
            frost_script::script_threads(threads);
            let mut world = world(rows);
            let body = world.component("Body").unwrap();
            let mut host = host(&folder, &world, &description);
            host.settle(&mut world).unwrap();
            for _ in 0..3 {
                host.step(&mut world, dt).unwrap();
            }
            for (row, x) in world.column_f32(body, "x").unwrap().iter().enumerate() {
                let mut expected = row as f32;
                for _ in 0..3 {
                    expected += 60.0f32 * dt;
                }
                assert_eq!(x.to_bits(), expected.to_bits(), "row {row} of {rows}, {threads} threads");
            }
        }
    }
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn every_not_a_number_a_step_leaves_is_the_one_and_a_column_it_only_read_is_as_it_was() {
    let Some(machine) = machine() else { return };
    // The trees as an export has them, which say what the script may write (`x`, not
    // `vx`), and as older trees were, which say nothing: then every column may be.
    let said = format!("{STEP}\n(writes Body x)\n");
    for (name, source, read_only) in [("nan", said.as_str(), true), ("nan-all", STEP, false)] {
        let folder = folder(name);
        let description = compiled(&machine, &folder, source);
        assert_eq!(description.contains("\nwrites Body Body.x\n"), read_only, "{description}");
        let mut world = world(9);
        let body = world.component("Body").unwrap();
        // With a sign, with a payload, and one the step makes itself: infinity times zero.
        let mut x = world.column_f32_mut(body, "x").unwrap();
        x.set(0, f32::from_bits(0xffc0_0000));
        x.set(1, f32::from_bits(0x7fc0_1234));
        x.set(5, f32::from_bits(0xffa0_0001));
        let mut vx = world.column_f32_mut(body, "vx").unwrap();
        vx.set(2, f32::INFINITY);
        vx.set(7, f32::from_bits(0xffc0_1234));
        let mut host = host(&folder, &world, &description);
        host.step(&mut world, 0.0).unwrap();
        let x: Vec<u32> = world.column_f32(body, "x").unwrap().iter().map(|x| x.to_bits()).collect();
        let nan = f32::NAN.to_bits();
        assert_eq!(nan, 0x7fc0_0000);
        assert_eq!([x[0], x[1], x[2], x[5], x[7]], [nan; 5], "{x:08x?}");
        assert_eq!(x[3], 3.0f32.to_bits());
        // What the step only read is not the step's to change, to the bit.
        let read = world.column_f32(body, "vx").unwrap().at(7).to_bits();
        assert_eq!(read, if read_only { 0xffc0_1234 } else { nan }, "{name}");
        fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn a_stop_names_the_script_s_line_and_leaves_what_the_step_kept_as_it_was() {
    let Some(machine) = machine() else { return };
    let folder = folder("stop");
    let source = "(struct Game (Turns i32)) \
        (fn step entry (params (value dt f32) (state g Game) (columns b (X f32 mut))) (returns) \
          (set 4 (kept g Turns) (i32 5)) \
          (set 7 (at b X (i32 99)) (f32 0x3f800000))) \
        (step step (b Body))";
    let description = compiled(&machine, &folder, source);
    let mut world = world(3);
    let mut host = host(&folder, &world, &description);
    host.settle(&mut world).unwrap();
    let before = world.checksum();
    let error = host.step(&mut world, 1.0 / 60.0).unwrap_err();
    assert_eq!((error.script(), error.line()), ("main.cs", Some(7)), "{error}");
    assert!(error.to_string().contains("invalid column index"), "{error}");
    assert_eq!(world.checksum(), before, "a stopped step keeps nothing");
    // And the player goes on: the next step stops the same way.
    assert_eq!(host.step(&mut world, 1.0 / 60.0).unwrap_err().line(), Some(7));
    fs::remove_dir_all(folder).unwrap();
}

/// A `throw` with a message stops the step on its line with the words the .NET host says of
/// it, read out of the memory the door was lent; one a `try` catches stops nothing; and a
/// stop with nothing said after one that said something says nothing.
#[test]
fn what_a_throw_says_comes_through_the_door_in_the_host_s_words() {
    let Some(machine) = machine() else { return };
    let folder = folder("said");
    // `Oops: bad` on line 5 when the first row's x is below zero; caught on line 7 when it
    // is above 100; a division by zero on line 9 when it is zero.
    let source = "(struct Game (Turns i32)) \
        (fn thrown (params (value x f32)) (returns i32) \
          (if 5 (bin lt f32 (local x) (f32 0)) ((throw 5 3 (text 004f 006f 0070 0073 003a 0020 0062 0061 0064))) ()) \
          (if 6 (bin gt f32 (local x) (f32 100)) ((throw 6 4 (text 0068 0069))) ()) \
          (return 9 (bin div i32 (i32 8) (conv f32 i32 (local x))))) \
        (fn step entry (params (value dt f32) (state g Game) (columns b (X f32 mut))) (returns) \
          (try 7 c (set 7 (kept g Turns) (call thrown (at b X (i32 0))))) \
          (if 8 (bin eq i32 (local c) (i32 4)) ((set 8 (kept g Turns) (i32 -4))) ((if 8 (bin ne i32 (local c) (i32 0)) ((rethrow 8 c)) ())))) \
        (step step (b Body))";
    let description = compiled(&machine, &folder, source);
    let mut world = world(3);
    let mut host = host(&folder, &world, &description);
    host.settle(&mut world).unwrap();
    let body = world.component("Body").unwrap();
    let mut step = |x: f32| {
        world.column_f32_mut(body, "x").unwrap().set(0, x);
        host.step(&mut world, 1.0 / 60.0).map_err(|error| (error.line(), error.to_string()))
    };
    let (line, said) = step(-1.0).unwrap_err();
    assert!(line == Some(5) && said.ends_with("Oops: bad"), "{line:?} {said}");
    step(200.0).unwrap();
    let (line, said) = step(0.0).unwrap_err();
    assert!(
        line == Some(9) && said.contains("arithmetic operation") && !said.contains("Oops"),
        "{line:?} {said}"
    );
    step(4.0).unwrap();
    fs::remove_dir_all(folder).unwrap();
}

/// A script's static fields, and the list one of them holds, go on from step to step in
/// the module's statics area; a step that stops leaves them as they were before it.
#[test]
fn static_fields_go_on_from_step_to_step_and_a_stopped_step_leaves_them_as_they_were() {
    let Some(machine) = machine() else { return };
    let folder = folder("statics");
    let source = "(static S.count i32) (static S.seen i32[+]) \
        (fn begin (params) (returns) \
          (set 1 (static S.count) (i32 10)) (set 1 (static S.seen) (newlist i32 (i32 0)))) \
        (init begin) \
        (fn step entry (params (value dt f32) (columns b (X f32 mut) (Vx f32))) (returns) \
          (set 3 (static S.count) (bin add i32 (static S.count) (i32 1))) \
          (do 3 (list.add (static S.seen) (static S.count))) \
          (set 4 (at b X (i32 0)) (conv i32 f32 (bin add i32 (static S.count) \
            (bin mul i32 (i32 100) (length (static S.seen)))))) \
          (set 5 (at b X (i32 1)) (conv i32 f32 (bin div i32 (i32 1) (conv f32 i32 (at b Vx (i32 0))))))) \
        (step step (b Body))";
    let description = compiled(&machine, &folder, source);
    assert!(description.contains("\nstatics ") && description.contains("\narena "), "{description}");
    let mut world = world(3);
    let body = world.component("Body").unwrap();
    let mut host = host(&folder, &world, &description);
    host.step(&mut world, 1.0 / 60.0).unwrap();
    assert_eq!(world.column_f32(body, "x").unwrap().at(0), 111.0);
    host.step(&mut world, 1.0 / 60.0).unwrap();
    assert_eq!(world.column_f32(body, "x").unwrap().at(0), 212.0);
    // A whole number divided by zero stops the step after it wrote both static fields.
    world.column_f32_mut(body, "vx").unwrap().set(0, 0.0);
    assert_eq!(host.step(&mut world, 1.0 / 60.0).unwrap_err().line(), Some(5));
    assert_eq!(host.step(&mut world, 1.0 / 60.0).unwrap_err().line(), Some(5));
    world.column_f32_mut(body, "vx").unwrap().set(0, 60.0);
    host.step(&mut world, 1.0 / 60.0).unwrap();
    assert_eq!(world.column_f32(body, "x").unwrap().at(0), 313.0, "the stopped steps kept nothing");
    fs::remove_dir_all(folder).unwrap();
}

/// The persistent heap is collected between steps: a script that makes anew every step
/// what a static field holds goes on for as long as it likes, where five such steps filled
/// the heap when nothing was let go of. What the static fields still reach is never let go
/// of: a step that asks for more than is left beside it has the heap made larger and runs
/// again from where it began, once (before 16 Dec 2026 it stopped, the heap being of a
/// fixed size); and once the fields let go, the room is collected again.
#[test]
fn a_persistent_heap_is_collected_between_steps_and_one_full_of_what_is_held_grows() {
    let Some(machine) = machine() else { return };
    let folder = folder("collected");
    // Each array is 800,008 bytes of the heap's 4,194,304. The fields are the module's own
    // (`own`: of a class not marked), which the world does not keep, as under .NET. `Vx[0]` says what a step does:
    // below -1.5 it empties the list, above 0 it adds an array to the list, else it makes
    // `S.last` anew.
    let source = "(static S.count i32 own) (static S.kept f64[][+] own) (static S.last f64[] own) \
        (fn begin (params) (returns) (set 1 (static S.kept) (newlist f64[] (i32 0)))) \
        (init begin) \
        (fn step entry (params (value dt f32) (columns b (X f32 mut) (Vx f32))) (returns) \
          (set 3 (static S.count) (bin add i32 (static S.count) (i32 1))) \
          (if 4 (bin lt f32 (at b Vx (i32 0)) (f32 0xbfc00000)) \
            ((do 4 (list.clear (static S.kept)))) \
            ((if 5 (bin gt f32 (at b Vx (i32 0)) (f32 0)) \
              ((do 5 (list.add (static S.kept) (newarray f64 (i32 100000))))) \
              ((set 6 (static S.last) (newarray f64 (i32 100000))))))) \
          (set 8 (at b X (i32 0)) (conv i32 f32 (bin add i32 (static S.count) \
            (bin mul i32 (i32 1000) (length (static S.kept))))))) \
        (step step (b Body))";
    let description = compiled(&machine, &folder, source);
    let mut world = world(3);
    let body = world.component("Body").unwrap();
    let mut host = host(&folder, &world, &description);
    let x = |world: &World| world.column_f32(body, "x").unwrap().at(0);
    // Sixty arrays made and let go of, 48 MiB through a heap of four.
    world.column_f32_mut(body, "vx").unwrap().set(0, -1.0);
    for step in 1..=60 {
        host.step(&mut world, 1.0 / 60.0).unwrap_or_else(|error| panic!("step {step}: {error}"));
        assert_eq!(x(&world), step as f32);
    }
    // Four more beside the last fit, and are held; the fifth has no room, collected or not,
    // and the steps from there run again in a larger heap, each once: twenty held, 16 MB.
    world.column_f32_mut(body, "vx").unwrap().set(0, 1.0);
    for held in 1..=20 {
        host.step(&mut world, 1.0 / 60.0).unwrap_or_else(|error| panic!("array {held}: {error}"));
        assert_eq!(x(&world), (60 + held + 1000 * held) as f32, "array {held}, each step counted once");
    }
    // The list emptied, and from the next step on what is made anew is collected again.
    world.column_f32_mut(body, "vx").unwrap().set(0, -2.0);
    host.step(&mut world, 1.0 / 60.0).unwrap();
    assert_eq!(x(&world), 81.0);
    world.column_f32_mut(body, "vx").unwrap().set(0, -1.0);
    for step in 82..=120 {
        host.step(&mut world, 1.0 / 60.0).unwrap_or_else(|error| panic!("step {step}: {error}"));
        assert_eq!(x(&world), step as f32);
    }
    fs::remove_dir_all(folder).unwrap();
}

/// When the persistent heap is collected is not seen: one game whose static fields keep
/// arrays for a while and make one to let go of every step, collected before every step,
/// as a game's module collects it (when it holds twice what the last collection left and
/// 64 KiB more), and only when half of it is used (the rule before 15 Dec 2026), leaves
/// the same world after every one of 400 steps, the heap collected at other steps by each.
#[test]
fn when_the_heap_is_collected_leaves_the_same_world_at_every_step() {
    let Some(machine) = machine() else { return };
    let source = "(static S.count i32 own) (static S.kept f64[][+] own) (static S.last f64[] own) \
        (fn begin (params) (returns) (set 1 (static S.kept) (newlist f64[] (i32 0)))) \
        (init begin) \
        (fn step entry (params (value dt f32) (columns b (X f32 mut) (Vx f32))) (returns) \
          (set 3 (static S.count) (bin add i32 (static S.count) (i32 1))) \
          (if 4 (bin eq i32 (bin rem i32 (static S.count) (i32 50)) (i32 0)) \
            ((do 4 (list.clear (static S.kept)))) \
            ((if 5 (bin eq i32 (bin rem i32 (static S.count) (i32 7)) (i32 0)) \
              ((do 5 (list.add (static S.kept) (newarray f64 (i32 3000))))) \
              ((set 6 (static S.last) (newarray f64 (bin mul i32 (i32 400) (bin rem i32 (static S.count) (i32 13))))))))) \
          (set 7 (at b X (i32 0)) (conv i32 f32 (bin add i32 (static S.count) \
            (bin add i32 (bin mul i32 (i32 1000) (length (static S.kept))) (length (static S.last))))))) \
        (step step (b Body))";
    let ways = [fusion::Collecting::Every, fusion::Collecting::Half, fusion::Collecting::HalfOnly];
    let mut runs = Vec::new();
    for (at, collecting) in ways.into_iter().enumerate() {
        let folder = folder(&format!("collecting-{at}"));
        let game =
            fusion::game_collecting("Body x:f32 vx:f32", &[("main.cs", source)], true, collecting).unwrap();
        machine.build(&game.bytes, Some(&game.owners), &folder).unwrap();
        let mut world = world(3);
        let mut host = host(&folder, &world, &game.descriptions[0]);
        let sums: Vec<u64> = (1..=400)
            .map(|step| {
                host.step(&mut world, 1.0 / 60.0).unwrap_or_else(|error| panic!("step {step}: {error}"));
                world.checksum()
            })
            .collect();
        runs.push(sums);
        fs::remove_dir_all(folder).unwrap();
    }
    for (at, run) in runs.iter().enumerate().skip(1) {
        let first = run.iter().zip(&runs[0]).position(|(a, b)| a != b);
        assert_eq!(first, None, "collected another way ({at}), the world differs after step {first:?} + 1");
    }
}

/// Fusion's own compare holds every index to its column, with wasm2c's check of the
/// memory behind it. Each index here is outside the column it names, read and written, and through a counted loop whose body
/// writes its counter (whose rows are then compared, not trusted): each stops the step on
/// its line, and nothing of the world, nor of the memory around it, is touched.
#[test]
fn an_index_outside_a_column_stops_on_its_line_and_touches_nothing() {
    let Some(machine) = machine() else { return };
    let set = |index: &str| format!("(set 7 (at b X {index}) (f32 0x3f800000))");
    let get = |index: &str| format!("(set 7 (at b Vx (i32 0)) (at b X {index}))");
    let counted = "(for 6 i (i32 0) (rows b) (set 6 (local i) (bin add i32 (local i) (i32 4096)))         (set 7 (at b X (local i)) (f32 0x3f800000)))"
        .to_owned();
    let mut cases = Vec::new();
    for index in ["(i32 9)", "(i32 -1)", "(i32 2147483647)", "(i32 -2147483648)", "(conv f32 i32 (local dt))"]
    {
        cases.push((format!("set {index}"), set(index)));
        cases.push((format!("get {index}"), get(index)));
    }
    cases.push(("a counter its loop writes".to_owned(), counted));
    for (at, (case, body)) in cases.iter().enumerate() {
        let folder = folder(&format!("outside-{at}"));
        let source = format!(
            "(fn step entry (params (value dt f32) (columns b (X f32 mut) (Vx f32 mut))) (returns) {body})              (step step (b Body))"
        );
        let description = compiled(&machine, &folder, &source);
        // Nine rows; dt is 1e9, so the index it makes is past them too.
        let mut world = world(9);
        let mut host = host(&folder, &world, &description);
        host.settle(&mut world).unwrap();
        let before = world.checksum();
        let error = host.step(&mut world, 1.0e9).unwrap_err();
        assert_eq!((error.script(), error.line()), ("main.cs", Some(7)), "{case}: {error}");
        assert!(error.to_string().contains("invalid column index"), "{case}: {error}");
        assert_eq!(world.checksum(), before, "{case}: nothing is written");
        fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn calls_nested_without_end_stop_with_a_sentence_and_not_at_the_end_of_the_stack() {
    let Some(machine) = machine() else { return };
    let folder = folder("deep");
    let source = "(fn again (params (value n i32)) (returns i32) \
          (return 2 (bin add i32 (call again (bin add i32 (local n) (i32 1))) (i32 1)))) \
        (fn step entry (params (value dt f32) (columns b (X f32 mut))) (returns) \
          (set 5 (at b X (i32 0)) (conv i32 f32 (call again (i32 0))))) \
        (step step (b Body))";
    let description = compiled(&machine, &folder, source);
    let mut world = world(3);
    let mut host = host(&folder, &world, &description);
    let error = host.step(&mut world, 1.0 / 60.0).unwrap_err().to_string();
    assert!(error.contains("nested deeper than 500"), "{error}");
    // The thread's depth starts again: the same step stops the same way, as often as asked.
    for _ in 0..3 {
        assert!(host.step(&mut world, 1.0 / 60.0).unwrap_err().to_string().contains("nested deeper"));
    }
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_library_that_is_missing_or_is_not_one_or_is_another_engine_s_is_refused_in_words() {
    // No library at all, nor one of a phone's names.
    let none = folder("none");
    let mut world = world(1);
    let said = host(&none, &world, DESCRIBED).settle(&mut world).unwrap_err().to_string();
    assert!(said.contains("the game has no `csharp/fusion."), "{said}");
    assert!(said.contains("export it again with `frost export`"), "{said}");

    // A file with the library's name that is no library.
    fs::write(library(&none), "not machine code").unwrap();
    let said = host(&none, &world, DESCRIBED).settle(&mut world).unwrap_err().to_string();
    assert!(said.contains("could not be opened as a native library"), "{said}");
    fs::remove_dir_all(none).unwrap();

    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
    if Command::new(&cc).arg("--version").output().is_err() {
        eprintln!("skipping the stand-in doors: no C compiler");
        return;
    }
    // A library with no door in it.
    let other = folder("other");
    stand_in(&other, "int something_else(void) { return 3; }\n");
    let said = host(&other, &world, DESCRIBED).settle(&mut world).unwrap_err().to_string();
    assert!(said.contains("has no `frost_fusion_door`"), "{said}");
    fs::remove_dir_all(other).unwrap();

    // A door of another version: it answers 9, or 7 as an export of before a `World.Get`'s
    // site was read by its key, where this player speaks 8.
    const DOOR: &str = "#include <stdint.h>\n#include <string.h>\n\
        int32_t frost_fusion_door(uint8_t* base, uint64_t size, uint32_t at) {\n\
          uint32_t operation; int32_t answer;\n\
          if ((uint64_t)at + 32 > size) return 1;\n\
          memcpy(&operation, base + at + 24, 4);\n\
          answer = operation == 3 ? ABI : operation == 2 ? STEP : operation == 1 ? 0 : 1;\n\
          memcpy(base + at + 28, &answer, 4);\n\
          return REFUSES;\n\
        }\n";
    let door = |abi: &str, step: &str, refuses: &str| {
        format!("#define ABI {abi}\n#define STEP {step}\n#define REFUSES {refuses}\n{DOOR}")
    };
    // A newer door, and one of ABI 8, before a `World.Find`'s answer was lent with the ring.
    for other in ["10", "8"] {
        let newer = folder("newer");
        stand_in(&newer, &door(other, "0", "0"));
        let said = host(&newer, &world, DESCRIBED).settle(&mut world).unwrap_err().to_string();
        assert!(said.contains("was compiled for another engine than this player"), "{said}");
        fs::remove_dir_all(newer).unwrap();
    }

    // A door that says the step reached outside its memory, and one that refuses the call.
    let out = folder("out");
    stand_in(&out, &door("9", "(-2147418114)", "0"));
    let mut outside = host(&out, &world, DESCRIBED);
    outside.settle(&mut world).unwrap();
    let said = outside.step(&mut world, 0.0).unwrap_err().to_string();
    assert!(said.contains("reached outside the memory it was lent"), "{said}");
    fs::remove_dir_all(out).unwrap();
    let refuses = folder("refuses");
    stand_in(&refuses, &door("9", "0", "(operation == 2)"));
    let mut refused = host(&refuses, &world, DESCRIBED);
    refused.settle(&mut world).unwrap();
    let said = refused.step(&mut world, 0.0).unwrap_err().to_string();
    assert!(said.contains("refused the memory it was handed"), "{said}");
    fs::remove_dir_all(refuses).unwrap();
}

#[test]
fn two_games_in_one_program_and_two_threads_do_not_meet() {
    let Some(machine) = machine() else { return };
    // Two libraries from two modules, each stepped from its own thread at once.
    let twice = STEP.replace("(local dt))))", "(bin add f32 (local dt) (local dt)))))");
    assert_ne!(twice, STEP);
    let games: Vec<(PathBuf, String, f32)> = [("one", STEP.to_owned(), 1.0f32), ("two", twice, 2.0)]
        .into_iter()
        .map(|(name, source, times)| {
            let folder = folder(name);
            let description = compiled(&machine, &folder, &source);
            (folder, description, times)
        })
        .collect();
    let threads: Vec<_> = games
        .into_iter()
        .map(|(folder, description, times)| {
            std::thread::spawn(move || {
                let mut world = world(257);
                let body = world.component("Body").unwrap();
                let mut host = host(&folder, &world, &description);
                for _ in 0..200 {
                    host.step(&mut world, 0.5).unwrap();
                }
                let x = world.column_f32(body, "x").unwrap();
                for (row, x) in x.iter().enumerate() {
                    assert_eq!(x, row as f32 + 200.0 * 60.0 * 0.5 * times, "row {row} of x{times}");
                }
                fs::remove_dir_all(folder).unwrap();
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
}

/// Not a test: a measurement, run by hand (docs/fusion-native.md has the numbers and the
/// conditions). One script's step through everything a player does for it: the columns
/// copied in, the compiled step, the columns copied back. 100,000 things, 600 steps, the
/// least of `FROST_MEASURE_REPS` (5) repeats, and the checksum `tests/fusion_oracle/
/// checksum.mjs` makes of the same run, so that what was timed is known to be the same work.
/// `FROST_MEASURE_TREES` names the trees (left out: `step.ir`).
///
/// `cargo test --release -p frost_script --features dotnet,fusion-native --test fusion_native -- --ignored --nocapture measure`
#[test]
#[ignore = "a measurement, not a test"]
fn measure_one_step_through_the_door_with_its_copies() {
    let Some(machine) = machine() else { return };
    let trees = match std::env::var("FROST_MEASURE_TREES") {
        Ok(file) => fs::read_to_string(file).unwrap(),
        Err(_) => STEP.to_owned(),
    };
    let reps: usize =
        std::env::var("FROST_MEASURE_REPS").ok().and_then(|reps| reps.parse().ok()).unwrap_or(5);
    let folder = folder("measure");
    let description = compiled(&machine, &folder, &trees);
    const ROWS: usize = 100_000;
    let (mut best, mut total) = (f64::MAX, 0.0);
    let mut said = String::new();
    for _ in 0..reps {
        let mut world = world(ROWS);
        let body = world.component("Body").unwrap();
        let rows = 0..world.len(body);
        world.column_f32_mut(body, "x").unwrap().copy_from(rows.clone().map(|row| (row % 320) as f32));
        let vx = rows.map(|row| ((row % 7) as f32 - 3.0) * 20.0);
        world.column_f32_mut(body, "vx").unwrap().copy_from(vx);
        let mut host = host(&folder, &world, &description);
        host.settle(&mut world).unwrap();
        let start = std::time::Instant::now();
        for _ in 0..600 {
            host.step(&mut world, 1.0 / 60.0).unwrap();
        }
        let took = start.elapsed().as_secs_f64() * 1000.0;
        (best, total) = (best.min(took), total + took);
        // FNV-1a of the two columns and the two kept numbers, as checksum.mjs has it.
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut eat = |bytes: &[u8]| {
            bytes.iter().for_each(|byte| hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3))
        };
        for field in ["x", "vx"] {
            world.column_f32(body, field).unwrap().iter().for_each(|x| eat(&x.to_le_bytes()));
        }
        let kept = |name: &str| match world.state("main.cs") {
            Some(frost_core::Data::Table(fields)) => fields
                .iter()
                .find_map(|(key, value)| match (key, value) {
                    (frost_core::DataKey::Text(key), frost_core::Data::Number(value)) if key == name => {
                        Some(*value)
                    }
                    _ => None,
                })
                .unwrap(),
            other => panic!("{other:?}"),
        };
        eat(&(kept("Turns") as i32).to_le_bytes());
        eat(&kept("Travelled").to_le_bytes());
        said = format!("checksum after 600 steps: {hash:016x} (turns {})", kept("Turns"));
    }
    println!("{said} best_ms={best:.3} mean_ms={:.3}", total / reps as f64);
    fs::remove_dir_all(folder).unwrap();
}

/// Why the rule is every host's and not only this door's: the not-a-number a processor
/// makes from nothing has no sign on Arm and has one on x86, with no optimiser in it
/// (`-O0`). .NET's compilers use the same instructions, so a step .NET ran leaves the
/// processor's own too. Run on a Mac with Rosetta; the x86 half is skipped without it.
#[test]
fn the_not_a_number_a_processor_makes_from_nothing_has_another_sign_on_x86() {
    if std::env::consts::OS != "macos" || machine().is_none() {
        return;
    }
    let folder = folder("chip");
    let source = "#include <stdio.h>\n#include <string.h>\nint main(void) {\n    volatile float zero = 0.0f, one = 1.0f;\n    float inf = one / zero, made[3] = { zero / zero, inf - inf, inf * zero };\n    for (int i = 0; i < 3; i++) { unsigned bits; memcpy(&bits, &made[i], 4); printf(\"%08x \", bits); }\n    return 0;\n}\n";
    fs::write(folder.join("nan.c"), source).unwrap();
    let rosetta = Command::new("arch").args(["-x86_64", "/usr/bin/true"]).status().is_ok_and(|s| s.success());
    for (arch, made) in [("arm64", "7fc00000 7fc00000 7fc00000 "), ("x86_64", "ffc00000 ffc00000 ffc00000 ")]
    {
        if arch == "x86_64" && !rosetta {
            eprintln!("x86's own not-a-number was not looked at: Rosetta is not installed");
            continue;
        }
        let program = folder.join(format!("nan-{arch}"));
        let built = Command::new("cc")
            .args(["-O0", "-arch", arch, "-o"])
            .arg(&program)
            .arg(folder.join("nan.c"))
            .output()
            .unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let said = Command::new(&program).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&said.stdout), made, "{arch}");
    }
    fs::remove_dir_all(folder).unwrap();
}

/// A string of the trees: `(text 0068 0069)`.
fn text(said: &str) -> String {
    format!("(text{})", said.encode_utf16().map(|unit| format!(" {unit:04x}")).collect::<String>())
}

/// What a step asks of the engine is answered through the door, as a script .NET runs is
/// answered: `World.Find`, then `World.Get` of a column the step has just written (which
/// the world has by then), the engine's sine, a thing made and kept and a field of it
/// set, all done when the step returns; and a call the engine refuses stops the step on
/// the line that asked, with the engine's sentence, what was asked before it done.
#[test]
fn what_a_step_asks_of_the_engine_is_answered_through_the_door() {
    let Some(machine) = machine() else { return };
    let folder = folder("asks");
    let thing = "(new Thing (Place (conv f64 i32 (out 0))) (Uses (conv f64 i32 (out 1))))";
    let made = "(0 (conv i32 f64 (field (kept g Made) Place))) (1 (conv i32 f64 (field (kept g Made) Uses)))";
    let source = format!(
        "(struct Thing (Place i32) (Uses i32)) (struct Game (Seen f64) (Sine f64) (Made Thing) (Turns i32))
        (fn step entry (params (value dt f32) (state g Game) (columns body (X f32 mut) (Vx f32))) (returns)
          (set 2 (at body X (i32 0)) (f32 5.0))
          (do 3 (engine 1 0 () ({hero})))
          (let 3 place f64 (out 0))
          (let 3 uses f64 (out 1))
          (do 4 (engine 3 0 ((0 (local place)) (1 (local uses))) ({body} {x})))
          (set 4 (kept g Seen) (out 0))
          (set 5 (kept g Sine) (math 0 (f64 1.0)))
          (do 6 (engine 5 6 () ((text) {body})))
          (set 6 (kept g Made) {thing})
          (do 7 (engine 4 7 ({made} (2 (f64 0.0)) (3 (f64 9.0))) ({body} {x} (text))))
          (set 8 (kept g Turns) (bin add i32 (kept g Turns) (i32 1)))
          (if 9 (bin eq i32 (kept g Turns) (i32 3)) ((do 10 (engine 25 0 () ({nope})))) ()))
        (step step (body Body))",
        hero = text("hero"),
        body = text("Body"),
        x = text("x"),
        nope = text("nope"),
    );
    let description = compiled(&machine, &folder, &source);
    assert!(description.starts_with("compiled 0\nwants Body\nkeeps Seen:f64 Sine:f64 Made:thing Turns:i32\n"));
    let mut world = world(2);
    let body = world.component("Body").unwrap();
    let hero = world.entities(body).next().unwrap();
    world.name(hero, "hero").unwrap();
    let mut host = host(&folder, &world, &description);
    host.settle(&mut world).unwrap();
    let kept = |world: &World, field: &str| match world.state("main.cs") {
        Some(frost_core::Data::Table(held)) => held
            .iter()
            .find_map(|(key, value)| match (key, value) {
                (frost_core::DataKey::Text(key), frost_core::Data::Number(number)) if key == field => {
                    Some(*number)
                }
                _ => None,
            })
            .unwrap(),
        _ => panic!("the script keeps nothing"),
    };
    host.step(&mut world, 0.0).unwrap();
    // The step wrote 5 into the hero's `x` and then asked the world for it.
    assert_eq!(kept(&world, "Seen"), 5.0);
    assert_eq!(kept(&world, "Sine").to_bits(), libm::sin(1.0).to_bits());
    // The thing it made is in the world once the step returned, with the field it set,
    // and what the script keeps is that thing, not a thing to come.
    assert_eq!(world.len(body), 3);
    let third = world.entities(body).nth(2).unwrap();
    assert_eq!(world.get(third, body, "x").unwrap(), Value::F32(9.0));
    assert_eq!(
        kept(&world, "Made"),
        f64::from(third.generation()) * 4_294_967_296.0 + f64::from(third.index())
    );
    host.step(&mut world, 0.0).unwrap();
    assert_eq!((world.len(body), kept(&world, "Turns")), (4, 2.0));
    // The third step asks for a tuning value the project has not.
    let stopped = host.step(&mut world, 0.0).unwrap_err();
    assert_eq!((stopped.script(), stopped.line()), ("main.cs", Some(10)), "{stopped}");
    assert!(stopped.to_string().contains("the project has no tuning value \"nope\""), "{stopped}");
    // What it asked before it stopped is done; what it keeps is from before the step.
    assert_eq!((world.len(body), kept(&world, "Turns")), (5, 2.0));
    fs::remove_dir_all(folder).unwrap();
}

/// A step writes the world's own columns, and what it asks to change is done when it
/// returns, after them: a row written where it is, then a `World.Set` of the same field
/// of the same thing, leaves the set's value; a thing made each step gives the part more
/// rows than it has room for between steps, so its columns move, and the next step is
/// lent them where they then are. Nothing moves while a step runs.
#[test]
fn a_step_writes_the_world_s_columns_where_they_are_and_a_part_grows_between_steps() {
    let Some(machine) = machine() else { return };
    let folder = folder("place");
    let source = format!(
        "(fn step entry (params (value dt f32) (columns body (X f32 mut) (Vx f32))) (returns)
          (set 2 (at body X (i32 1)) (bin add f32 (at body X (i32 1)) (f32 1.0)))
          (do 3 (engine 1 0 () ({hero})))
          (let 3 place f64 (out 0))
          (let 3 uses f64 (out 1))
          (set 4 (at body X (i32 0)) (f32 5.0))
          (do 5 (engine 4 7 ((0 (local place)) (1 (local uses)) (2 (f64 0.0)) (3 (f64 9.0))) ({body} {x} (text))))
          (do 6 (engine 5 6 () ((text) {body}))))
        (step step (body Body))",
        hero = text("hero"),
        body = text("Body"),
        x = text("x"),
    );
    let description = compiled(&machine, &folder, &source);
    let mut world = world(2);
    let body = world.component("Body").unwrap();
    let things: Vec<_> = world.entities(body).collect();
    world.name(things[0], "hero").unwrap();
    let mut host = host(&folder, &world, &description);
    let mut places = std::collections::BTreeSet::new();
    for step in 1..=40 {
        host.step(&mut world, 0.0).unwrap_or_else(|error| panic!("step {step}: {error}"));
        places.insert(world.placed(body, 0).unwrap());
        // The set is done after the row the step wrote; the other row counts the steps.
        assert_eq!(world.get(things[0], body, "x").unwrap(), Value::F32(9.0), "step {step}");
        assert_eq!(world.get(things[1], body, "x").unwrap(), Value::F32(1.0 + step as f32), "step {step}");
        assert_eq!(world.len(body), 2 + step);
        let made = world.column_f32(body, "x").unwrap();
        assert!(made.iter().skip(2).all(|x| x == 0.0), "a thing made has the part as it begins");
        assert!(world.column_f32(body, "vx").unwrap().iter().all(|vx| vx == 60.0));
    }
    assert!(places.len() > 2, "the part's columns moved as it grew: {places:?}");
    fs::remove_dir_all(folder).unwrap();
}

/// A step that runs again finds the columns it wrote as they were: it adds one to a row
/// before it asks the heap for more than is left, so an attempt that stopped has written
/// the world's own column already, and the step that goes on must add one once.
#[test]
fn a_step_that_runs_again_finds_the_columns_it_wrote_as_they_were() {
    let Some(machine) = machine() else { return };
    let folder = folder("again");
    let source = "(static S.kept f64[][+] own) \
        (fn begin (params) (returns) (set 1 (static S.kept) (newlist f64[] (i32 0)))) \
        (init begin) \
        (fn step entry (params (value dt f32) (columns b (X f32 mut) (Vx f32))) (returns) \
          (set 3 (at b X (i32 0)) (bin add f32 (at b X (i32 0)) (f32 1.0))) \
          (set 4 (at b X (i32 1)) (at b X (i32 0))) \
          (do 5 (list.add (static S.kept) (newarray f64 (i32 100000))))) \
        (step step (b Body))";
    let description = compiled(&machine, &folder, source);
    let mut world = world(3);
    let body = world.component("Body").unwrap();
    let mut host = host(&folder, &world, &description);
    // Each array is 800,008 bytes of a heap of 4,194,304: the sixth step and many after it
    // stop for want of room and run again in a larger heap.
    for step in 1..=24 {
        host.step(&mut world, 1.0 / 60.0).unwrap_or_else(|error| panic!("step {step}: {error}"));
        let x = world.column_f32(body, "x").unwrap();
        assert_eq!((x.at(0), x.at(1), x.at(2)), (step as f32, step as f32, 2.0), "step {step}");
    }
    fs::remove_dir_all(folder).unwrap();
}

/// A call that gives text back is answered through the door into the array the step
/// handed it: as much as there is room for, and how long all of it is, so that a step
/// asks again with room for the whole (`(engine.text ...)`; the walk writes this for
/// `World.GetString` and `Input.Keys`). The text is a thing's text field, with a letter
/// outside ASCII; four units of room are given first, as a script's 256 would be.
#[test]
fn a_text_the_engine_gives_back_comes_through_the_door_whole() {
    let Some(machine) = machine() else { return };
    let folder = folder("text-back");
    let words = "h\u{e9}llo, door";
    let asked = format!(
        "(engine.text 3 0 ((0 (local place)) (1 (local uses))) ({} {}) (local back))",
        text("Label"),
        text("text")
    );
    let source = format!(
        "(struct Thing (Place i32) (Uses i32)) (struct Game (Long f64) (First f64) (Sum f64))
        (fn step entry (params (value dt f32) (state g Game) (columns body (X f32 mut) (Vx f32))) (returns)
          (do 3 (engine 1 0 () ({hero})))
          (let 3 place f64 (out 0))
          (let 3 uses f64 (out 1))
          (let 4 back char[] (newarray char (i32 4)))
          (do 4 {asked})
          (let 4 said i32 (conv f64 i32 (out 13)))
          (set 4 (kept g Long) (conv i32 f64 (local said)))
          (set 4 (kept g First) (conv i32 f64 (conv char i32 (index (local back) (i32 3)))))
          (if 5 (bin gt i32 (local said) (i32 4)) ((set 5 (local back) (newarray char (local said))) (do 5 {asked})) ())
          (let 6 sum i32 (i32 0))
          (for 7 at (i32 0) (local said)
            (set 7 (local sum) (bin add i32 (bin mul i32 (local sum) (i32 31)) (conv char i32 (index (local back) (local at))))))
          (set 8 (kept g Sum) (conv i32 f64 (local sum))))
        (step step (body Body))",
        hero = text("hero"),
    );
    let description = compiled(&machine, &folder, &source);
    let mut world = world(1);
    let label = world.declare(Schema::new("Label").field("text", Value::Str(words.to_owned()))).unwrap();
    let hero = world.entities(world.component("Body").unwrap()).next().unwrap();
    world.insert(hero, label).unwrap();
    world.name(hero, "hero").unwrap();
    let mut host = host(&folder, &world, &description);
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.0).unwrap();
    let kept = |field: &str| match world.state("main.cs") {
        Some(frost_core::Data::Table(held)) => held
            .iter()
            .find_map(|(key, value)| match (key, value) {
                (frost_core::DataKey::Text(key), frost_core::Data::Number(number)) if key == field => {
                    Some(*number)
                }
                _ => None,
            })
            .unwrap(),
        _ => panic!("the script keeps nothing"),
    };
    let units: Vec<u16> = words.encode_utf16().collect();
    let sum = units.iter().fold(0i32, |sum, unit| sum.wrapping_mul(31).wrapping_add(i32::from(*unit)));
    // The first answer filled its four units and said there were eleven; the second is whole.
    assert_eq!(
        (kept("Long"), kept("First"), kept("Sum")),
        (units.len() as f64, f64::from(units[3]), f64::from(sum))
    );
    fs::remove_dir_all(folder).unwrap();
}
