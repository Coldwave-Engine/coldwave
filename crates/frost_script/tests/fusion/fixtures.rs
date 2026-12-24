use crate::{emit, hash};

pub const FIXTURES: [(&str, &str); 9] = [
    ("sim", include_str!("../fusion_oracle/sim.ir")),
    ("sim2", include_str!("../fusion_oracle/sim2.ir")),
    ("all", include_str!("../fusion_oracle/all.ir")),
    ("step", include_str!("../fusion_oracle/step.ir")),
    ("wide", include_str!("../fusion_oracle/wide.ir")),
    ("sim3", include_str!("../fusion_oracle/sim3.ir")),
    ("lanes", include_str!("../fusion_oracle/lanes.ir")),
    ("simd", include_str!("../fusion_oracle/simd.ir")),
    // musl's sine and cosine four rows at a time (`src/fusion/lanes.ir`), among them a
    // cosine under an `if` and numbers of every size, beside musl's own trees.
    ("turns", concat!(include_str!("../fusion_oracle/turns.ir"), include_str!("../fusion_oracle/musl.ir"))),
];

#[test]
fn fixtures_read_and_modules_hold_the_prototypes_bytes() {
    for line in include_str!("../fusion_oracle/modules.txt").lines().filter(|line| !line.starts_with(';')) {
        let words = line.split_whitespace().collect::<Vec<_>>();
        let (_, source) = FIXTURES.iter().find(|(name, _)| *name == words[0]).unwrap();
        let module = emit(source, true, Some(true)).unwrap();
        assert_eq!(module.bytes.len(), words[1].parse::<usize>().unwrap(), "{} bytes", words[0]);
        assert_eq!(format!("{:016x}", hash(&module.bytes)), words[2], "{} module hash", words[0]);
        assert_eq!(module.widened, words[3].parse::<usize>().unwrap());
    }
}

#[test]
fn entries_have_exact_parameters() {
    let module = emit(FIXTURES[2].1, true, Some(true)).unwrap();
    let takes = ["value f32", "state", "column body x f32", "column body vx f32", "rows body"];
    assert_eq!(
        module.entries,
        ["all_ints", "all_floats", "all_structs", "all_stops"].map(|name| (
            name.to_owned(),
            takes
                .iter()
                .filter(|s| name != "all_stops" || **s != "column body vx f32")
                .map(|s| s.to_string())
                .collect()
        ))
    );
}

/// Two scripts of the same code: each function is written once (`emit/twins.rs`), and the map
/// of whose each function is (`Game::owners`, what an export cuts its C by) says it is both
/// scripts', by their files and methods.
#[test]
fn twin_scripts_share_their_functions_and_the_map_says_both_own_each() {
    let source = "(fn step entry (params (value dt f32) (columns b (X f32 mut))) (returns) \
        (for 3 i (i32 0) (rows b) (set 4 (at b X (local i)) (call slow (at b X (local i)))))) \
        (fn slow (params (value x f32)) (returns f32) \
        (return 9 (if f32 (bin lt f32 (local x) (f32 0)) (call slow (bin add f32 (local x) (f32 1))) (local x)))) (step step (b Body))";
    let game = crate::fusion::game("Body X:f32", &[("one.cs", source), ("two.cs", source)]).unwrap();
    let slow: Vec<(&str, &str)> = game
        .owners
        .lines()
        .filter(|line| line.ends_with("\tslow"))
        .map(|line| line.split_once('\t').unwrap())
        .collect();
    assert_eq!(slow.len(), 2, "{}", game.owners);
    assert_eq!(slow[0].0, slow[1].0, "one function for both: {}", game.owners);
    assert_eq!([slow[0].1, slow[1].1], ["one.cs\tslow", "two.cs\tslow"]);
}

/// A game's loops are said by its scripts' own names: the file, the method without the
/// module's mark for its script, the line, and a reason with the names as written. (A
/// method that calls itself is never folded in.)
#[test]
fn a_game_says_each_loop_of_its_scripts_and_why_one_is_not_four_rows_at_a_time() {
    let source = "(fn step entry (params (value dt f32) (columns b (X f32 mut))) (returns) \
        (for 3 i (i32 0) (rows b) (set 4 (at b X (local i)) (bin add f32 (at b X (local i)) (local dt)))) \
        (for 6 i (i32 0) (rows b) (set 7 (at b X (local i)) (call slow (at b X (local i)))))) \
        (fn slow (params (value x f32)) (returns f32) \
        (return 9 (if f32 (bin lt f32 (local x) (f32 0)) (call slow (bin add f32 (local x) (f32 1))) (local x)))) (step step (b Body))";
    let own: crate::fusion::Game =
        crate::fusion::game("Body X:f32", &[("one.cs", source), ("two.cs", source)]).unwrap();
    let said = |script: &str, line: u32, why: Option<&str>| crate::fusion::Loop {
        script: script.to_owned(),
        method: "step".to_owned(),
        line,
        why: why.map(str::to_owned),
        hand: false,
        threads: false,
        looks: None,
    };
    let slow = "it calls `slow`, which is not folded into the loop";
    assert_eq!(
        own.loops,
        [
            said("one.cs", 3, None),
            said("one.cs", 6, Some(slow)),
            said("two.cs", 3, None),
            said("two.cs", 6, Some(slow))
        ]
    );
    assert_eq!(own.widened, 2);
    // Each method is its function, by its script, with the first and last of its lines; no
    // two share an index (`frost fusion inspect --functions`).
    let methods: Vec<(&str, &str, (u32, u32))> =
        own.functions.iter().map(|m| (m.script.as_str(), m.method.as_str(), m.lines)).collect();
    for script in ["one.cs", "two.cs"] {
        assert!(methods.contains(&(script, "step", (3, 7))), "{methods:?}");
        assert!(methods.contains(&(script, "slow", (9, 9))), "{methods:?}");
    }
    let mut indices: Vec<u32> = own.functions.iter().map(|m| m.function).collect();
    indices.dedup();
    assert_eq!(indices.len(), own.functions.len());
    // A page's module is the one `game` makes, byte for byte (`fusion::game_for`).
    let page =
        crate::fusion::game_for("Body X:f32", &[("one.cs", source), ("two.cs", source)], false).unwrap();
    assert_eq!(page.bytes, own.bytes);
    // Machine code's module cuts the loop each row does on its own into chunks of rows.
    let native = crate::fusion::game_for("Body X:f32", &[("one.cs", source)], true).unwrap();
    let cut: Vec<u32> = native.loops.iter().filter(|one| one.threads).map(|one| one.line).collect();
    assert_eq!(cut, [3]);
}

#[test]
fn two_scripts_share_method_names_but_keep_separate_descriptions() {
    let source="(struct Game (Turns i32)) (fn step entry (params (value dt f32) (state g Game) (columns b (X f32 mut))) (returns) (set 2 (kept g Turns) (i32 1))) (step step (b Body))";
    let game = frost_script::fusion::game("Body X:f32", &[("one.cs", source), ("two.cs", source)]).unwrap();
    assert_eq!(
        game.descriptions,
        [
            "compiled 0\nwants Body\nkeeps Turns:i32\nuses Body 0\nstops 0 0 1 2\n",
            "compiled 1\nwants Body\nkeeps Turns:i32\nuses Body 0\nstops 0 0 1 2\n"
        ]
    );
    assert_eq!(game.widened, 0);
    assert!(game.bytes.starts_with(b"\0asm"));
    // Exercise the source module used by these integration tests, too.
    let own: crate::fusion::Game =
        crate::fusion::game("Body X:f32", &[("one.cs", source), ("two.cs", source)]).unwrap();
    assert_eq!(own.bytes, game.bytes);
    assert_eq!(own.descriptions, game.descriptions);
    assert_eq!(own.widened, game.widened);
}

#[test]
fn game_refusals_are_sentences() {
    for (schema,source,sentence) in [
        ("","","a player with no .NET in it runs only compiled code, and this script has no `Step` in a class marked `[FusionCompile]`; Fusion is the web route: mark every C# Step class [FusionCompile] and export again"),
        ("","(step missing)","no method is called `s0.missing`"),
        ("","(fn step entry (params (columns b)) (returns)) (step step)","nothing says which part `b` is"),
        ("","(fn step entry (params (columns b)) (returns)) (step step (b Body))","the game has no part called `Body`"),
        ("","(fn step entry (params (state g Absent)) (returns)) (step step)","no struct is called `s0.Absent`"),
        ("","(struct Game (Bits u64)) (fn step entry (params (state g Game)) (returns)) (step step)","what a script keeps is numbers, truths, things, lists of numbers and structs of numbers, and `Bits` of `s0.Game` is something else"),
    ] { assert_eq!(frost_script::fusion::game(schema,&[("test.cs",source)]).err().unwrap(),format!("test.cs: {sentence}")); }
}

/// The early handwritten trees do not mark Move as an entry. The measured run.sh
/// exports both Move and Step as move_all and step. Keep the original inputs intact.
pub fn sim_entries(source: &str) -> String {
    let mut source = source.replace("(fn Sim.Move (", "(fn Sim.Move entry (");
    for method in ["Move", "Step", "Wrap", "Advance", "Count"] {
        source = source.replace(&format!("Sim.{method}"), &format!("sim_{}", method.to_lowercase()));
    }
    source
}

pub fn measured_sim(source: &str) -> crate::emit::Emitted {
    let source = sim_entries(source);
    let mut module = crate::trees(&format!("{source}\n{}", crate::fusion::PRELUDE));
    crate::fold::fold(&mut module, true);
    crate::emit::emit(
        &module,
        &crate::emit::Options {
            vectors: true,
            exports: std::collections::HashMap::from([
                ("sim_move".into(), "move_all".into()),
                ("sim_step".into(), "step".into()),
            ]),
            door: None,
            passes: crate::fusion::passes::Passes::said(),
        },
    )
    .unwrap()
}

#[test]
fn the_two_available_sims_match_the_published_size_with_the_measured_exports() {
    for (index, size, held) in [(0, 739, 0xd1dcc262458fe6f7), (1, 1118, 0xba7dd2935c970c03)] {
        let module = measured_sim(FIXTURES[index].1);
        assert_eq!(module.bytes.len(), size);
        assert_eq!(hash(&module.bytes), held);
    }
}

#[test]
fn a_missing_call_is_refused_instead_of_panicking_during_folding() {
    let source = "(fn step entry (params) (returns) (do 7 (call missing))) (step step)";
    assert_eq!(
        frost_script::fusion::game("", &[("test.cs", source)]).err().unwrap(),
        "s0.step, line 7: no function is called `s0.missing`"
    );
}

#[test]
fn each_planned_module_stays_under_500_lines() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/fusion");
    for name in [
        "text.rs",
        "tree.rs",
        "read.rs",
        "fold.rs",
        "emit/mod.rs",
        "emit/layout.rs",
        "emit/code.rs",
        "emit/stops.rs",
        "emit/places.rs",
        "emit/expr.rs",
        "emit/stmt.rs",
        "emit/wide/shape.rs",
        "emit/wide/body.rs",
        "emit/wide/arrays.rs",
        "emit/wide/counted.rs",
        "emit/wide/names.rs",
        "emit/wide/turns.rs",
        "emit/wide/write.rs",
        "emit/wide/looked.rs",
        "emit/wide/aligned.rs",
        "emit/wide/codes.rs",
        "emit/made.rs",
        "emit/door.rs",
        "wasm.rs",
        "game.rs",
    ] {
        let source = std::fs::read_to_string(root.join(name)).unwrap();
        assert!(source.lines().count() <= 500, "{name} exceeds the approved module size");
    }
}

#[test]
fn a_kept_struct_cannot_overwrite_the_players_memory() {
    let fields: String = (0..8065).map(|i| format!(" (N{i} f64)")).collect();
    let tree =
        format!("(struct State{fields}) (fn step entry (params (state s State)) (returns)) (step step)");
    let error =
        frost_script::fusion::game("", &[("large.cs", &tree)]).err().expect("state exceeds the reservation");
    assert!(error.contains("reserved 64 KiB"), "{error}");
}

/// A loop that asks musl's sine and cosine goes four rows at a time and brings the routine
/// of two lanes into its module (`src/fusion/lanes.ir`); the same loop kept a row at a
/// time by something else brings nothing of it: its module is, byte for byte, the module
/// written with no loop four rows at a time.
#[test]
fn a_sine_four_rows_at_a_time_brings_its_routine_and_nothing_else_does() {
    let (_, turns) = FIXTURES.iter().find(|(name, _)| *name == "turns").unwrap();
    let wide = emit(turns, true, Some(true)).unwrap();
    assert_eq!(wide.widened, 1);
    let step: Vec<_> = wide.loops.iter().filter(|(function, ..)| function == "turns_step").collect();
    assert!(matches!(step[..], [(_, _, None)]), "{:?}", wide.loops);
    let plain = emit(turns, false, Some(true)).unwrap();
    assert!(wide.bytes.len() > plain.bytes.len() + 1000, "{} and {}", wide.bytes.len(), plain.bytes.len());
    // Another row's `X` read: the loop goes a row at a time, and nothing is added for it.
    let narrow = turns.replacen("(at body X (local i))", "(at body X (bin add i32 (local i) (i32 0)))", 1);
    let narrow_wide = emit(&narrow, true, Some(true)).unwrap();
    assert_eq!(narrow_wide.widened, 0);
    assert_eq!(narrow_wide.bytes, emit(&narrow, false, Some(true)).unwrap().bytes);
}

/// A game's calls of the engine are said by its scripts' own names with the line of the
/// statement each is in, and how the module asks each (`fusion.inspect`): a `World.Set` of a
/// number it writes down itself, a `World.Find` of a name written in the code by its names,
/// and the engine's maths.
#[test]
fn a_game_says_each_call_of_the_engine_by_its_line_and_how_it_is_asked() {
    let one = "(f64 0x3ff0000000000000)";
    let source = format!(
        "(fn step entry (params (value dt f32)) (returns) \
        (do 3 (engine 4 3 ((0 {one}) (1 {one}) (2 (f64 0x0000000000000000)) (3 {one}) (13 {one})) ((text 0054) (text 0074) (text)))) \
        (do 4 (engine 1 4 () ((text 0068)))) \
        (do 5 (math 3 {one}))) (step step)"
    );
    let game = crate::fusion::game("Body X:f32", &[("one.cs", source.as_str())]).unwrap();
    let said: Vec<(&str, &str, u32, u32, &str)> =
        game.calls.iter().map(|c| (c.script.as_str(), c.method.as_str(), c.line, c.op, c.how)).collect();
    assert_eq!(
        said,
        [
            ("one.cs", "step", 3, 4, "number"),
            ("one.cs", "step", 4, 1, "written"),
            ("one.cs", "step", 5, 3, "maths")
        ]
    );
}

/// A loop's reason, as a game says it (its names tidied), reads back to its row of the one
/// list, which holds the change that takes it away (`fusion.inspect`'s `next`).
#[test]
fn a_game_s_reason_reads_back_to_its_change() {
    let source = "(fn step entry (params (value dt f32) (columns b (X f32 mut))) (returns) \
        (for 3 i (i32 0) (rows b) (set 4 (at b X (local i)) (call slow (at b X (local i)))))) \
        (fn slow (params (value x f32)) (returns f32) \
        (return 9 (if f32 (bin lt f32 (local x) (f32 0)) (call slow (bin add f32 (local x) (f32 1))) (local x)))) (step step (b Body))";
    let game = crate::fusion::game("Body X:f32", &[("one.cs", source)]).unwrap();
    let why = game.loops[0].why.clone().expect("one row at a time");
    let reason = crate::fusion::Why::of(&why);
    assert_eq!(reason, Some(crate::fusion::Why::Call), "{why}");
    assert!(reason.unwrap().next().contains("folds it in"), "{why}");
}
