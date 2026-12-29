//! The same recorded game under .NET and the exported module, a world checksum at
//! every step. Node receives independent worlds, never .NET's computed columns.
use crate::Session;
use frost_core::{Data, DataKey, FieldType, World};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

#[cfg(feature = "fusion-native")]
#[cfg(feature = "fusion-native")]
mod grows;
mod kept;
#[cfg(feature = "fusion-native")]
mod linked;
#[cfg(feature = "fusion-native")]
mod names;
#[cfg(feature = "fusion-native")]
mod quiet;
#[cfg(feature = "fusion-native")]
mod refused;
mod walk;

fn tool(name: &str) -> bool {
    let available = Command::new(name).arg("--version").output().is_ok_and(|o| o.status.success());
    if !available {
        eprintln!("skipping Fusion parity: {name} is missing");
    }
    available
}

fn parts(world: &World, wants: &[String]) -> Value {
    let mut out = serde_json::Map::new();
    for name in wants {
        let id = world.component(name).unwrap();
        let mut columns: Vec<Vec<u8>> = world
            .schema(id)
            .fields()
            .iter()
            .map(|field| match field.default.field_type() {
                FieldType::F32 => {
                    world.column_f32(id, &field.name).unwrap().iter().flat_map(|v| v.to_le_bytes()).collect()
                }
                FieldType::F64 => {
                    world.column_f64(id, &field.name).unwrap().iter().flat_map(|v| v.to_le_bytes()).collect()
                }
                FieldType::I32 => {
                    world.column_i32(id, &field.name).unwrap().iter().flat_map(|v| v.to_le_bytes()).collect()
                }
                FieldType::U32 => {
                    world.column_u32(id, &field.name).unwrap().iter().flat_map(|v| v.to_le_bytes()).collect()
                }
                FieldType::Bool => world.column_bool(id, &field.name).unwrap().iter().map(u8::from).collect(),
                FieldType::Str => Vec::new(),
            })
            .collect();
        columns.push(world.slots(id).iter().flat_map(|v| v.to_le_bytes()).collect());
        columns.push(world.rows_by_slot(id).iter().flat_map(|v| v.to_le_bytes()).collect());
        columns.push(world.uses().iter().flat_map(|v| v.to_le_bytes()).collect());
        out.insert(
            name.clone(),
            json!({"columns": columns, "rows": world.len(id), "slots": world.rows_by_slot(id).len()}),
        );
    }
    Value::Object(out)
}

fn bytes(value: &Value) -> Vec<u8> {
    value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u8).collect()
}

fn apply(world: &mut World, returned: &Value) {
    for (name, columns) in returned.as_object().unwrap() {
        let id = world.component(name).unwrap();
        let fields: Vec<_> =
            world.schema(id).fields().iter().map(|f| (f.name.clone(), f.default.field_type())).collect();
        for ((name, kind), column) in fields.iter().zip(columns.as_array().unwrap()) {
            let raw = bytes(column);
            macro_rules! put {
                ($method:ident, $ty:ty, $n:expr) => {
                    world.$method(id, name).unwrap().copy_from(
                        raw.chunks_exact($n).map(|from| <$ty>::from_le_bytes(from.try_into().unwrap())),
                    )
                };
            }
            match kind {
                FieldType::F32 => put!(column_f32_mut, f32, 4),
                FieldType::F64 => put!(column_f64_mut, f64, 8),
                FieldType::I32 => put!(column_i32_mut, i32, 4),
                FieldType::U32 => put!(column_u32_mut, u32, 4),
                FieldType::Bool => {
                    world.column_bool_mut(id, name).unwrap().copy_from(raw.iter().map(|from| *from != 0));
                }
                FieldType::Str => (),
            }
        }
    }
}

fn keep(world: &mut World, scripts: &[(&str, &str)], numbers: &Value, statics: &Value) {
    for (((name, description), raw), statics) in
        scripts.iter().zip(numbers.as_array().unwrap()).zip(statics.as_array().unwrap())
    {
        let fields = description.lines().find_map(|l| l.strip_prefix("keeps ")).unwrap();
        let raw = bytes(raw);
        let mut table: Vec<_> = fields
            .split_whitespace()
            .zip(raw.as_chunks::<8>().0)
            .map(|(field, raw)| {
                let (name, kind) = field.split_once(':').unwrap();
                let number = f64::from_le_bytes(*raw);
                (
                    DataKey::Text(name.into()),
                    if kind == "bool" { Data::Bool(number != 0.0) } else { Data::Number(number) },
                )
            })
            .collect();
        table.sort_by(|a, b| match (&a.0, &b.0) {
            (DataKey::Text(a), DataKey::Text(b)) => a.as_bytes().cmp(b.as_bytes()),
            _ => unreachable!(),
        });
        // What the script's static fields hold, by value, under the key the hosts keep it.
        if let Some(text) = statics.as_str() {
            table.push((DataKey::Text("static fields".into()), Data::Text(text.to_owned())));
            table.sort_by(|a, b| a.0.order(&b.0));
        }
        if !table.is_empty() {
            world.set_state(name, Data::Table(table.into()));
        }
    }
}

/// What the world keeps of each script's static fields: the text, or null.
fn statics_of(world: &World, scripts: &[(&str, &str)]) -> Value {
    let held = |name: &str| match world.state(name) {
        Some(Data::Table(held)) => held.iter().find_map(|(key, value)| match (key, value) {
            (DataKey::Text(key), value) if key == "static fields" => value.text().map(|text| json!(text)),
            _ => None,
        }),
        _ => None,
    };
    scripts.iter().map(|(name, _)| held(name).unwrap_or(Value::Null)).collect()
}

#[test]
fn recorded_worlds_match_dotnet_and_the_exported_door_at_every_step() {
    if !tool("node") || !tool("dotnet") {
        return;
    }
    // The fixture game; and the one whose step makes arrays, a list, a span, objects and a
    // `Random` from the step's arena.
    held_in_the_page(
        "fixtures/csharp/fusion",
        &["main.cs", "sway.cs"],
        &["game.toml", "scene.toml", "control.luau"],
        60,
        (&[], 0),
    );
    held_in_the_page("fixtures/csharp/heap", &["heap.cs"], &["game.toml", "scene.toml"], 120, (&[], 0));
    // Its step calls through classes above and an interface, and tests and casts objects.
    held_in_the_page("fixtures/csharp/shapes", &["shapes.cs"], &["game.toml", "scene.toml"], 120, (&[], 0));
    // Its step makes generics of its own, one copy for each type, and dictionaries.
    held_in_the_page(
        "fixtures/csharp/generics",
        &["generics.cs"],
        &["game.toml", "scene.toml"],
        120,
        (&[], 0),
    );
    // Static fields of every kind the world keeps, and objects two of them hold at once:
    // the same going forward, and again after the world is put back to an earlier moment
    // (twice: from the end to step 40, and from there on to step 20).
    let files = ["game.toml", "scene.toml"];
    held_in_the_page("fixtures/csharp/statics", &["statics.cs"], &files, 120, (&[20, 40], 45));
    // Coroutines, kept where each stopped: put back mid-wait twice, and played on.
    held_in_the_page("fixtures/csharp/coroutines", &["routines.cs"], &files, 120, (&[20, 40], 45));
    // Jobs (`async Job`), kept where each waits: put back mid-await twice, and played on.
    held_in_the_page("fixtures/csharp/jobs", &["jobs.cs"], &files, 120, (&[20, 40], 45));
    // Static fields that let go of nearly everything they are given, so that the module
    // collects its persistent heap between steps: put back to moments before a collection
    // and after one, and played on until what was put back is collected in its turn.
    held_in_the_page(
        "fixtures/csharp/churn",
        &["churn.cs", "tide.cs"],
        &files,
        920,
        (&[100, 300, 310, 600], 320),
    );
}

/// The numbers each script keeps as the world has them, in the order they cross: what a
/// player hands the door before a step, read from the world every time.
fn kept_of(world: &World, scripts: &[(&str, &str)]) -> Value {
    let numbers = |(name, description): &(&str, &str)| -> Vec<u8> {
        let fields = description.lines().find_map(|l| l.strip_prefix("keeps ")).unwrap();
        let held = match world.state(name) {
            Some(Data::Table(held)) => held.as_slice(),
            _ => &[],
        };
        let number = |field: &str| {
            let name = field.split_once(':').unwrap().0;
            match held.iter().find(|(key, _)| matches!(key, DataKey::Text(key) if key == name)) {
                Some((_, Data::Number(number))) => *number,
                Some((_, Data::Bool(on))) => f64::from(u8::from(*on)),
                _ => 0.0,
            }
        };
        fields.split_whitespace().flat_map(|field| number(field).to_le_bytes()).collect()
    };
    scripts.iter().map(|script| json!(numbers(script))).collect()
}

/// A game's C# under .NET, and Fusion's module of it through the page's own door in node,
/// step by step: the same world after every step, and the kept checksums (of every step,
/// or of those the fixture keeps). Both are then put back to each moment of `put_back`,
/// the last first, and played on for as many steps as it says, and must go the way they
/// went: what the scripts' static fields hold is in the world.
fn held_in_the_page(game: &str, names: &[&str], files: &[&str], steps: u32, put_back: (&[u32], u32)) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = root.join(game);
    let mut native = Session::load(&fixture.join("game.toml")).unwrap();
    let module = native.fusion().unwrap();
    assert_eq!(module.descriptions.len(), names.len());
    let work = frost_platform::test_folder().join(format!("frost-fusion-parity-{}", std::process::id()));
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("compiled.wasm"), &module.bytes).unwrap();
    let scripts: Vec<_> = names.iter().zip(&module.descriptions).map(|(n, d)| (*n, d.as_str())).collect();
    let mut wants: Vec<String> = scripts
        .iter()
        .flat_map(|(_, d)| {
            d.lines().find_map(|l| l.strip_prefix("wants ")).unwrap().split_whitespace().map(str::to_owned)
        })
        .collect();
    wants.sort();
    wants.dedup();
    for (name, description) in &scripts {
        fs::write(work.join(name), description).unwrap();
    }
    let mut child = Command::new("node")
        .arg(root.join("crates/frost_remote/tests/fusion/node.mjs"))
        .arg(work.join("compiled.wasm"))
        .arg(root.join("crates/frost_platform/src/web/fusion.js"))
        .args(names.iter().map(|name| work.join(name)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    // For a person measuring the module (`the_measured_games`): what node is asked, kept to
    // be asked again, with the module and the descriptions.
    let mut asked = std::env::var("FROST_FUSION_REQUESTS").ok().map(|out| {
        let out = Path::new(&out).join(fixture.file_name().unwrap());
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join("compiled.wasm"), &module.bytes).unwrap();
        for (name, description) in &scripts {
            fs::write(out.join(name), description).unwrap();
        }
        fs::File::create(out.join("asked.jsonl")).unwrap()
    });
    let mut ask = |request: Value| -> Value {
        if let Some(asked) = &mut asked {
            writeln!(asked, "{request}").unwrap();
        }
        writeln!(input, "{request}").unwrap();
        input.flush().unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("Node reply {line:?}: {e}"))
    };
    // The page has the game with no C# in it: the module is its C#.
    let files: Vec<_> = files
        .iter()
        .map(|name| {
            let mut text = fs::read_to_string(fixture.join(name)).unwrap();
            if *name == "game.toml" {
                for script in names {
                    text = text.replace(&format!(", \"{script}\""), "").replace(&format!("\"{script}\""), "");
                }
            }
            ((*name).to_owned(), text)
        })
        .collect();
    let mut web = Session::from_files(Path::new("game.toml"), files).unwrap();
    let fresh = ask(json!({"fresh": true}));
    let mut kept = fresh["kept"].clone();
    keep(web.world_mut(), &scripts, &kept, &fresh["statics"]);
    let mut sums = Vec::new();
    let mut moments = Vec::new();
    for step in 0..=steps {
        if step > 0 {
            native.step_recorded().unwrap();
            web.step_recorded().unwrap();
            let result = ask(
                json!({"parts": parts(web.world(), &wants), "kept": kept, "statics": statics_of(web.world(), &scripts), "slots": web.world().uses().len(), "dt": (1.0f32 / 60.0).to_bits()}),
            );
            apply(web.world_mut(), &result["parts"]);
            kept = result["kept"].clone();
            keep(web.world_mut(), &scripts, &kept, &result["statics"]);
        }
        assert_eq!(native.checksum(), web.checksum(), "{game}: world after recorded step {step}");
        sums.push(format!("{step} {:016x}", native.checksum()));
        if put_back.0.contains(&step) {
            moments.push((step, native.snapshot().unwrap().0, web.snapshot().unwrap().0));
        }
    }
    // Put back, last moment first: .NET's static fields and the module's are those of the
    // moment, by value, and the game goes on as it went.
    for (from, dotnet, page) in moments.into_iter().rev() {
        native.restore(dotnet).unwrap();
        web.restore(page).unwrap();
        assert_eq!(native.checksum(), web.checksum(), "{game}: put back to step {from}");
        for step in from + 1..=from + put_back.1 {
            native.step_recorded().unwrap();
            web.step_recorded().unwrap();
            let result = ask(
                json!({"parts": parts(web.world(), &wants), "kept": kept_of(web.world(), &scripts), "statics": statics_of(web.world(), &scripts), "slots": web.world().uses().len(), "dt": (1.0f32 / 60.0).to_bits()}),
            );
            apply(web.world_mut(), &result["parts"]);
            keep(web.world_mut(), &scripts, &result["kept"], &result["statics"]);
            let went = &sums[step as usize];
            assert_eq!(
                &format!("{step} {:016x}", native.checksum()),
                went,
                "{game}: .NET at step {step}, put back to {from}"
            );
            assert_eq!(
                &format!("{step} {:016x}", web.checksum()),
                went,
                "{game}: the page's door at step {step}, put back to {from}"
            );
        }
    }
    drop(input);
    assert!(child.wait().unwrap().success());
    let expected = fs::read_to_string(fixture.join("checksums.txt")).unwrap();
    // A fixture that keeps the worlds of some steps only is held to those up to here.
    let kept = |line: &&String| {
        expected.lines().count() > steps as usize || expected.lines().any(|kept| kept == *line)
    };
    let actual: String = sums.iter().filter(kept).map(|line| format!("{line}\n")).collect();
    let expected: String =
        expected.lines().take(actual.lines().count()).map(|line| format!("{line}\n")).collect();
    assert_eq!(actual, expected, "{game}: kept per-step worlds (.NET and Fusion must both match)");
    fs::remove_dir_all(work).unwrap();
}

#[test]
fn bunnymark_columns_keep_the_original_motion_and_random_draws() {
    if !tool("dotnet") {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demos/bunnymark-fusion");
    let mut scalar = Session::load(&root.join("scalar.toml")).unwrap();
    let mut columns = Session::load(&root.join("game.toml")).unwrap();
    // Compile this actual demo with our emitter too, rather than just trusting its mark.
    let module = columns.fusion().unwrap();
    assert!(!module.bytes.is_empty());
    for step in 0..=360 {
        if step > 0 {
            scalar.step_recorded().unwrap();
            columns.step_recorded().unwrap();
        }
        for (part, fields) in [("Bunny", &["vx", "vy"][..]), ("Transform", &["x", "y"][..])] {
            let a = scalar.world().component(part).unwrap();
            let b = columns.world().component(part).unwrap();
            for field in fields {
                let a: Vec<_> =
                    scalar.world().column_f32(a, field).unwrap().iter().map(|v| v.to_bits()).collect();
                let b: Vec<_> =
                    columns.world().column_f32(b, field).unwrap().iter().map(|v| v.to_bits()).collect();
                assert_eq!(a, b, "{part}.{field} at {step}");
            }
        }
        assert_eq!(scalar.world_mut().rng().state(), columns.world_mut().rng().state(), "random at {step}");
    }
    if tool("node") {
        let files: Vec<_> = ["scalar.toml", "scalar-scene.toml", "scalar.luau", "art/bunny.png"]
            .iter()
            .map(|name| {
                let bytes = fs::read(root.join(name)).unwrap();
                (
                    (*name).to_owned(),
                    if *name == "scalar.toml" {
                        String::from_utf8(bytes)
                            .unwrap()
                            .replace("recording = [{ steps = 39 }, { steps = 5, add = 1 }]", "recording = []")
                            .into_bytes()
                    } else {
                        bytes
                    },
                )
            })
            .collect();
        let mut fixed = Session::from_files(Path::new("scalar.toml"), files).unwrap();
        for _ in 0..360 {
            fixed.step_recorded().unwrap();
        }
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for (part, field, skip) in
            [("Transform", "x", 3), ("Transform", "y", 3), ("Bunny", "vx", 0), ("Bunny", "vy", 0)]
        {
            let component = fixed.world().component(part).unwrap();
            for byte in fixed
                .world()
                .column_f32(component, field)
                .unwrap()
                .iter()
                .skip(skip)
                .flat_map(|v| v.to_le_bytes())
            {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
            }
        }
        let work = frost_platform::test_folder().join(format!("frost-fusion-bunny-{}", std::process::id()));
        fs::create_dir_all(&work).unwrap();
        fs::write(work.join("compiled.wasm"), module.bytes).unwrap();
        fs::write(work.join("motion.cs"), &module.descriptions[0]).unwrap();
        let output =
            Command::new("node").arg(root.join("node-bench.mjs")).arg(&work).arg("100").output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            answer["motion_hash"],
            format!("{hash:016x}"),
            "Node benchmark motion matches the original scalar game"
        );
        assert_eq!(
            answer["rng"],
            format!("{:x}", fixed.world_mut().rng().state()),
            "Node companion draws the same random sequence"
        );
        fs::remove_dir_all(work).unwrap();
    }
    assert_ne!(
        scalar.checksum(),
        columns.checksum(),
        "helper component/field and script names are world state"
    );
}

/// Every byte of every column of every part of a world, and what its scripts keep: what
/// two routes must leave the same, to the last bit and not only by the checksum.
#[cfg(feature = "fusion-native")]
fn bytes_of(world: &World) -> String {
    let names: Vec<String> = world.components().map(|id| world.schema(id).name().to_owned()).collect();
    format!("{} {:?}", parts(world, &names), world.states().collect::<Vec<_>>())
}

/// A copy of the game at `game` as an export leaves it for a desktop, in a folder of its
/// own (`fused_copy`).
#[cfg(feature = "fusion-native")]
fn exported_natively(
    game: &Path,
    module: &frost_script::fusion::Game,
    machine: &frost_script::fusion_machine::Machine,
) -> std::path::PathBuf {
    let name = game.parent().unwrap().file_name().unwrap().to_string_lossy();
    // Tests run beside each other may export one game: each export is a folder of its own.
    static EXPORTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let export = EXPORTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let to = frost_platform::test_folder()
        .join(format!("frost-fusion-native-{name}-{}-{export}", std::process::id()));
    super::ship::fused_copy(game, &to, module, machine).unwrap()
}

/// The gate of Fusion native: the recorded fixture game and the bunnies, each under .NET
/// from its C# and under the machine code `frost export` makes of the same C# (Fusion's
/// module, wasm2c, this machine's C compiler, the door), step by step. After every step
/// the two worlds are the same bytes: every column, what the scripts keep, the checksum.
/// And the fixture's 61 checksums are the ones kept in the repository.
#[cfg(feature = "fusion-native")]
#[test]
fn recorded_worlds_match_dotnet_and_the_native_door_to_the_last_bit_at_every_step() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping Fusion native parity: {why}"),
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (game, steps, kept) in [
        ("fixtures/csharp/fusion/game.toml", 60, Some("fixtures/csharp/fusion/checksums.txt")),
        ("demos/bunnymark-fusion/game.toml", 360, None),
        ("fixtures/csharp/heap/game.toml", 120, Some("fixtures/csharp/heap/checksums.txt")),
        ("fixtures/csharp/shapes/game.toml", 120, Some("fixtures/csharp/shapes/checksums.txt")),
        ("fixtures/csharp/generics/game.toml", 120, Some("fixtures/csharp/generics/checksums.txt")),
        ("fixtures/csharp/statics/game.toml", 120, Some("fixtures/csharp/statics/checksums.txt")),
        // Coroutines, each a state machine kept in the world (`fusion/resume.rs`).
        ("fixtures/csharp/coroutines/game.toml", 120, Some("fixtures/csharp/coroutines/checksums.txt")),
        // Jobs, each the same state machine as a coroutine (`lib/Job.cs`).
        ("fixtures/csharp/jobs/game.toml", 120, Some("fixtures/csharp/jobs/checksums.txt")),
        // Two scripts' coroutines and jobs interleaved, and a library's coroutine in each.
        ("fixtures/csharp/interleave/game.toml", 120, Some("fixtures/csharp/interleave/checksums.txt")),
        // Texts made while the step runs, handed to the engine: found, set, spawned, sent.
        ("crates/frost_remote/tests/fusion/texts/game.toml", 120, None),
        // Sets of whole numbers in static fields, each kept slot by slot.
        ("crates/frost_remote/tests/fusion/sets/game.toml", 120, None),
        // Lists of the five kinds of number in the kept struct, made again every step
        // from what the world keeps and handed back, with a struct of numbers and a `uint`.
        ("crates/frost_remote/tests/fusion/lists/game.toml", 120, None),
        // A method that gives back a `ref` into an object's memory, as an address.
        ("crates/frost_remote/tests/fusion/given/game.toml", 120, None),
        // An element of an object's array handed by `in`, read where it is.
        ("crates/frost_remote/tests/fusion/looked/game.toml", 120, None),
        // Lists made of dictionaries' keys and values, in the order a `foreach` takes.
        ("crates/frost_remote/tests/fusion/keys/game.toml", 120, None),
        // Arrays of two ranks: a static table, an object's, made, written and read.
        ("crates/frost_remote/tests/fusion/grids/game.toml", 120, None),
        // Operators the script writes for its own structs, as calls of their methods.
        ("crates/frost_remote/tests/fusion/operators/game.toml", 120, None),
        // Read-only lists and dictionaries, each the one kind the whole program gives it.
        ("crates/frost_remote/tests/fusion/shown/game.toml", 120, None),
        // The game's saves read, written and emptied in a step, of tables the step makes.
        ("crates/frost_remote/tests/fusion/saves/game.toml", 120, None),
        // Large tables of numbers written in the script, copied from the module's data.
        ("crates/frost_remote/tests/fusion/constants/game.toml", 120, None),
        // `break` leaving a `switch` from inside a statement, constructors handed on, `lock`.
        ("crates/frost_remote/tests/fusion/passes/game.toml", 120, None),
        // Queries over what a game keeps, as the one loop each means.
        ("crates/frost_remote/tests/fusion/queries/game.toml", 120, None),
        // Changes written down and handed over later, some refused then and caught.
        ("fixtures/csharp/written/game.toml", 120, None),
        // Sets written down by the module, between a `Find` and a `Get` of the same field
        // and sets of it by made names; and more than its ring holds.
        ("crates/frost_remote/tests/fusion/buffered/game.toml", 120, None),
        // Numbers read by the key each `World.Get`'s site resolved, and by the names where
        // the host does not read them so: a truth, a text, a part lent, a thing gone.
        ("crates/frost_remote/tests/fusion/reads/game.toml", 120, None),
        // A step's parts and values made into one `ref struct` by its constructor, and loops of
        // sound begun, kept by their number, set and stopped.
        ("crates/frost_remote/tests/fusion/bundled/game.toml", 120, None),
        // What a script does as a scene starts, eight times: its `OnScene`.
        ("fixtures/csharp/scenes/game.toml", 120, None),
        // Not-a-numbers made every way, their bits read by the engine's rule.
        ("fixtures/csharp/nans/game.toml", 60, None),
        // Tables read from data files as the game starts and again later, kept in static
        // fields: the loader compiled, over the engine's `Data.Get`.
        ("fixtures/csharp/tables/game.toml", 240, Some("fixtures/csharp/tables/checksums.txt")),
        // Scripts that ask the engine, and a mixed game: Fusion's, .NET's, Fusion's.
        ("fixtures/csharp/calls/game.toml", 180, Some("fixtures/csharp/calls/checksums.txt")),
        // The same without the script that is .NET's: a game Fusion has whole that asks.
        ("fixtures/csharp/calls/fusion.toml", 180, None),
    ] {
        let mut dotnet = Session::load(&root.join(game)).unwrap();
        let module = dotnet.fusion_mixed().unwrap();
        let exported = exported_natively(&root.join(game), &module, &machine);
        let mut native = Session::load(&exported).unwrap();
        let mut sums = Vec::new();
        let mut moment = None;
        for step in 0..=steps {
            if step > 0 {
                dotnet.step_recorded().unwrap();
                native.step_recorded().unwrap();
            }
            assert_eq!(
                bytes_of(dotnet.world()),
                bytes_of(native.world()),
                "{game}: every byte after step {step}"
            );
            assert_eq!(dotnet.checksum(), native.checksum(), "{game}: world after recorded step {step}");
            assert_eq!(
                format!("{:?}", dotnet.sound_requests()),
                format!("{:?}", native.sound_requests()),
                "{game}: what is heard after step {step}"
            );
            sums.push(format!("{step} {:016x}", native.checksum()));
            if [
                "/statics/",
                "/tables/",
                "/sets/",
                "/lists/",
                "/given/",
                "/looked/",
                "/keys/",
                "/grids/",
                "/operators/",
                "/shown/",
                "/saves/",
                "/queries/",
            ]
            .iter()
            .any(|kept| game.contains(kept))
                && step == 40
            {
                moment = Some((dotnet.snapshot().unwrap().0, native.snapshot().unwrap().0));
            }
        }
        // A game with static fields, or with lists in what it keeps, put back to an earlier
        // moment: by a snapshot, and then by a seek back along the recording. Both go on as
        // they went. (The game of tables keeps rows and a table: put back at step 40, it goes
        // over its step 74, where a load is refused part way, and its reload at 75.)
        if let Some((kept_dotnet, kept_native)) = moment {
            dotnet.restore(kept_dotnet).unwrap();
            native.restore(kept_native).unwrap();
            for from in [40u32, 20] {
                if from == 20 {
                    dotnet.seek(20).unwrap();
                    native.seek(20).unwrap();
                }
                for step in from + 1..=from + 45 {
                    dotnet.step_recorded().unwrap();
                    native.step_recorded().unwrap();
                    let went = &sums[step as usize];
                    assert_eq!(
                        bytes_of(dotnet.world()),
                        bytes_of(native.world()),
                        "{game}: every byte at step {step}, put back to {from}"
                    );
                    assert_eq!(
                        &format!("{step} {:016x}", dotnet.checksum()),
                        went,
                        "{game}: .NET at step {step}, put back to {from}"
                    );
                    assert_eq!(
                        &format!("{step} {:016x}", native.checksum()),
                        went,
                        "{game}: machine code at step {step}, put back to {from}"
                    );
                }
            }
        }
        if let Some(kept) = kept {
            let expected = fs::read_to_string(root.join(kept)).unwrap();
            assert_eq!(sums.join("\n") + "\n", expected, "{game}: the kept per-step worlds");
        }
        fs::remove_dir_all(exported.parent().unwrap()).unwrap();
    }
}

/// A script's `OnRestore` after the game was put back: the machine code calls it
/// before the script next steps, as .NET does, so the two worlds stay the same bytes, and
/// the count it keeps says it was called once (`tests/fusion/restored`).
#[cfg(feature = "fusion-native")]
#[test]
fn a_script_s_on_restore_is_called_after_a_put_back_as_under_dotnet() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping Fusion's OnRestore: {why}"),
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion/restored/game.toml");
    let mut dotnet = Session::load(&game).unwrap();
    let module = dotnet.fusion().unwrap();
    assert!(module.descriptions[0].lines().any(|line| line == "restore"), "{}", module.descriptions[0]);
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    let restored = |session: &Session| {
        let world = session.world();
        let mote = world.component("Mote").unwrap();
        let read = |field: &str| world.column_f32(mote, field).unwrap().at(0);
        (read("steps"), read("cache"), read("restored"))
    };
    let mut kept = None;
    for step in 1..=8 {
        dotnet.step_recorded().unwrap();
        native.step_recorded().unwrap();
        if step == 4 {
            kept = Some((dotnet.snapshot().unwrap().0, native.snapshot().unwrap().0));
        }
    }
    assert_eq!(restored(&native), (8.0, 36.0, 0.0));
    let (kept_dotnet, kept_native) = kept.unwrap();
    dotnet.restore(kept_dotnet).unwrap();
    native.restore(kept_native).unwrap();
    for step in 5..=8 {
        dotnet.step_recorded().unwrap();
        native.step_recorded().unwrap();
        assert_eq!(
            bytes_of(dotnet.world()),
            bytes_of(native.world()),
            "every byte at step {step}, put back to 4"
        );
    }
    // The cache was emptied and the count went from 0 to 1: the script's own static fields,
    // which the put back left as they were.
    assert_eq!(restored(&dotnet), (8.0, 26.0, 1.0), ".NET");
    assert_eq!(restored(&native), (8.0, 26.0, 1.0), "Fusion's machine code");
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}

/// A change the engine refuses when it is handed over, with nothing to catch it, stops the
/// step as under .NET: on the line that asked for it, with the engine's sentence, the
/// changes asked before it done and those after dropped. At a read that hands it over, and
/// when the step ends.
#[cfg(feature = "fusion-native")]
#[test]
fn a_change_refused_when_it_is_handed_over_stops_the_step_on_its_line_as_under_dotnet() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping Fusion native refusals: {why}"),
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let game = root.join("fixtures/csharp/written/game.toml");
    let module = Session::load(&game).unwrap().fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    // The game's tuning `fail`: 1 refuses at a read, 2 when the step ends.
    for fail in [1.0, 2.0] {
        let (mut dotnet, mut native) = (Session::load(&game).unwrap(), Session::load(&exported).unwrap());
        dotnet.tune("fail", fail).unwrap();
        native.tune("fail", fail).unwrap();
        for step in 1..=10 {
            let (by_dotnet, by_native) = (dotnet.step_recorded(), native.step_recorded());
            if step < 10 {
                by_dotnet.unwrap();
                by_native.unwrap();
            } else {
                let said = |error: crate::RemoteError| (error.line(), error.to_string());
                let (dotnet_said, native_said) = (said(by_dotnet.unwrap_err()), said(by_native.unwrap_err()));
                assert_eq!(
                    dotnet_said.0,
                    Some(77),
                    "fail {fail}: .NET names the line of the change: {dotnet_said:?}"
                );
                assert_eq!(dotnet_said, native_said, "fail {fail}: the line and the sentence");
            }
            assert_eq!(
                bytes_of(dotnet.world()),
                bytes_of(native.world()),
                "fail {fail}: every byte after step {step}"
            );
            // The game did what it is for: refusals caught when handed over, and at once.
            if step == 9 {
                let world = dotnet.world();
                let text = world.get(world.named("board").unwrap(), world.component("Text").unwrap(), "text");
                assert_eq!(format!("{text:?}"), r#"Ok(Str("STEP 9 CAUGHT 3 AT ONCE 45"))"#);
            }
        }
    }
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}

/// The collector of Fusion's persistent heap (docs/fusion-native.md, "The collector"):
/// `fixtures/csharp/churn`, whose static fields let go of nearly everything they are
/// given, under .NET from its C# and as the machine code an export makes, for 3,000
/// steps. Every byte of the world is the same after every step, the heap having been
/// collected some ten times on the way (it is full at step 583 with no collector);
/// the worlds of every fiftieth step are the ones kept in the repository; and a snapshot
/// of every 211th step, put back, goes on for 330 steps as it went, so that the heap is
/// put back before a collection and after one, and collected again from what was put
/// back. With `FROST_FUSION_COLLECT=every` the same test collects before every step.
#[cfg(feature = "fusion-native")]
#[test]
fn a_heap_collected_between_steps_leaves_dotnet_s_world_at_every_step_and_after_a_put_back() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping the collector's parity: {why}"),
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let game = root.join("fixtures/csharp/churn/game.toml");
    let mut dotnet = Session::load(&game).unwrap();
    let module = dotnet.fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    let (mut sums, mut moments) = (Vec::new(), Vec::new());
    for step in 0..=3000u32 {
        if step > 0 {
            dotnet.step_recorded().unwrap();
            native.step_recorded().unwrap();
        }
        assert_eq!(bytes_of(dotnet.world()), bytes_of(native.world()), "every byte after step {step}");
        assert_eq!(dotnet.checksum(), native.checksum(), "the world after step {step}");
        sums.push(format!("{step} {:016x}", native.checksum()));
        if step % 211 == 0 {
            moments.push((step, dotnet.snapshot().unwrap().0, native.snapshot().unwrap().0));
        }
    }
    for (from, kept_dotnet, kept_native) in moments.into_iter().rev() {
        dotnet.restore(kept_dotnet).unwrap();
        native.restore(kept_native).unwrap();
        for step in from + 1..=(from + 330).min(3000) {
            dotnet.step_recorded().unwrap();
            native.step_recorded().unwrap();
            let went = &sums[step as usize];
            assert_eq!(&format!("{step} {:016x}", dotnet.checksum()), went, ".NET, put back to {from}");
            assert_eq!(
                &format!("{step} {:016x}", native.checksum()),
                went,
                "machine code, put back to {from}"
            );
        }
    }
    let kept: String = sums.iter().step_by(50).map(|line| format!("{line}\n")).collect();
    let expected = fs::read_to_string(root.join("fixtures/csharp/churn/checksums.txt")).unwrap();
    assert_eq!(kept, expected, "the kept worlds of every fiftieth step");
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}

/// A library's class whose object two scripts keep in static fields
/// (`tests/fusion/numbered`): the world keeps the object with its class's number, which
/// must be .NET's under the machine code too, so the two worlds are the same at every step.
#[cfg(feature = "fusion-native")]
#[test]
fn a_library_class_kept_by_two_scripts_is_numbered_as_under_dotnet() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping the class numbers' parity: {why}"),
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion/numbered/game.toml");
    let mut dotnet = Session::load(&game).unwrap();
    let module = dotnet.fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    for step in 1..=30 {
        dotnet.step_recorded().unwrap();
        native.step_recorded().unwrap();
        let kept = [("first.cs", ""), ("second.cs", "")];
        assert_eq!(
            statics_of(dotnet.world(), &kept),
            statics_of(native.world(), &kept),
            "kept at step {step}"
        );
        assert_eq!(dotnet.checksum(), native.checksum(), "the world after step {step}");
    }
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}

/// A step that stops, and a static field of a class not marked `[FusionCompile]`, which the
/// world keeps on neither route (`tests/fusion/stopped`, whose README says it whole): every
/// fifth step throws after the field went up, and both routes go on from what the stopped
/// step wrote, the two worlds the same bytes after every step, the stopped ones too.
#[cfg(feature = "fusion-native")]
#[test]
fn a_stopped_step_leaves_an_unmarked_static_field_as_under_dotnet() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping the stopped step's parity: {why}"),
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion/stopped/game.toml");
    let mut dotnet = Session::load(&game).unwrap();
    let module = dotnet.fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    for step in 1..=12 {
        // Every fifth step stops on both routes, with the same sentence.
        let (ours, theirs) = (dotnet.step_recorded(), native.step_recorded());
        assert_eq!(ours.is_err(), step % 5 == 0, "step {step}: {ours:?}");
        assert_eq!(theirs.is_err(), step % 5 == 0, "step {step}: {theirs:?}");
        assert_eq!(bytes_of(dotnet.world()), bytes_of(native.world()), "every byte after step {step}");
    }
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}

/// The modules Fusion makes of the games the optimiser is measured on, written into the
/// folder `FROST_FUSION_MODULES` names, for a person comparing passes
/// (`FROST_FUSION_OPT`): docs/fusion-native.md, "The optimiser".
#[test]
#[ignore = "a measurement, not a check: it writes files"]
fn the_modules_of_the_measured_games() {
    let Ok(out) = std::env::var("FROST_FUSION_MODULES") else {
        return eprintln!("FROST_FUSION_MODULES names no folder");
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::create_dir_all(&out).unwrap();
    for game in
        ["demos/bunnymark-fusion", "fixtures/csharp/churn", "fixtures/csharp/statics", "fixtures/csharp/heap"]
    {
        let module = Session::load(&root.join(game).join("game.toml")).unwrap().fusion().unwrap();
        let name = game.rsplit('/').next().unwrap();
        fs::write(Path::new(&out).join(format!("{name}.wasm")), &module.bytes).unwrap();
        // And the game as a desktop export has it, for `frost run` to time its machine code.
        #[cfg(feature = "fusion-native")]
        {
            use frost_script::fusion_machine::{Machine, Target};
            let machine = Machine::find(Target::Desktop, None).unwrap();
            let exported = exported_natively(&root.join(game).join("game.toml"), &module, &machine);
            let to = Path::new(&out).join(name);
            let _ = fs::remove_dir_all(&to);
            fs::rename(exported.parent().unwrap(), &to).unwrap();
        }
    }
}

/// What node is asked by the page's door for the measured games, kept with their modules
/// in the folder `FROST_FUSION_REQUESTS` names, to be asked again under a counter.
#[test]
#[ignore = "a measurement, not a check: it writes files"]
fn the_measured_games() {
    if std::env::var("FROST_FUSION_REQUESTS").is_err() || !tool("dotnet") || !tool("node") {
        return eprintln!("FROST_FUSION_REQUESTS names no folder");
    }
    let files = ["game.toml", "scene.toml"];
    held_in_the_page("fixtures/csharp/heap", &["heap.cs"], &files, 120, (&[], 0));
    held_in_the_page("fixtures/csharp/statics", &["statics.cs"], &files, 120, (&[], 0));
    held_in_the_page("fixtures/csharp/churn", &["churn.cs", "tide.cs"], &files, 920, (&[], 0));
}

/// A page's module carries nothing only machine code can use (`fusion::game_for`): machine
/// code's (a desktop's or a phone's) is the page's with that added, the reads of a thing's
/// last byte that let the C stage drop a check (`fusion/emit/sure.rs`) and the loops cut
/// into chunks of rows to run on threads, which bring in `env.chunks` and give out
/// `frost_chunk` (`fusion/emit/wide/chunks.rs`). The page's own bytes are held where its
/// modules are pinned (`tests/fusion_oracle/modules.txt`).
#[test]
fn a_page_s_module_carries_nothing_only_machine_code_uses() {
    if !tool("dotnet") {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let session = Session::load(&root.join("benches/fusion/game.toml")).unwrap();
    let has = |bytes: &[u8], name: &[u8]| bytes.windows(name.len()).any(|at| at == name);
    let page = session.fusion().unwrap();
    assert!(page.widened > 0, "the game has a loop four rows at a time");
    assert!(!has(&page.bytes, b"\x06chunks") && !has(&page.bytes, b"frost_chunk"));
    let native = session.fusion_native(true).unwrap();
    assert!(has(&native.bytes, b"\x06chunks") && has(&native.bytes, b"\x0bfrost_chunk"));
    assert!(native.bytes.len() >= page.bytes.len());
}
