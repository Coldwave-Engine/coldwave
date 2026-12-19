//! The step's arena in node: arrays, spans, lists and objects, made, used, and stopped
//! where .NET throws. The same C# against .NET is in `fusion_oracle/heap.cs`.
use std::process::Command;

const TREES: &str = r#"
(struct Cell (K i32) (F f32))
(class Pond (W i32) (Cells Cell[]) (Koi i32[+]))
(fn squares entry (params (value n i32)) (returns i32)
 (let 1 xs i32[] (newarray i32 (local n)))
 (for 2 i (i32 0) (local n) (set 3 (index (local xs) (local i)) (bin mul i32 (local i) (local i))))
 (let 4 s i32 (i32 0))
 (each 5 x i32 (local xs) (set 6 (local s) (bin add i32 (local s) (local x))))
 (return 7 (bin add i32 (local s) (bin mul i32 (length (local xs)) (i32 1000000)))))
(fn listed entry (params (value n i32)) (returns i32)
 (let 10 xs i32[+] (newlist i32 (i32 0)))
 (for 11 i (i32 0) (local n) (do 12 (list.add (local xs) (bin add i32 (local i) (i32 7)))))
 (do 13 (list.removeat (local xs) (i32 0)))
 (set 14 (index (local xs) (i32 0)) (i32 100))
 (let 15 s i32 (i32 0))
 (each 16 x i32 (local xs) (set 17 (local s) (bin add i32 (local s) (local x))))
 (return 18 (bin add i32 (local s) (bin mul i32 (length (local xs)) (i32 100000)))))
(fn made (params (value w i32)) (returns Pond)
 (let 20 p Pond (newobject Pond))
 (set 21 (field (local p) W) (local w))
 (set 22 (field (local p) Cells) (newarray Cell (bin mul i32 (local w) (local w))))
 (set 23 (field (local p) Koi) (newlist i32 (i32 2)))
 (return 24 (local p)))
(fn ponds entry (params (value w i32)) (returns f32)
 (let 30 p Pond (call made (local w)))
 (let 31 c Cell& (ref (index (field (local p) Cells) (i32 2))))
 (set 32 (field (local c) K) (i32 5))
 (set 33 (field (local c) F) (f32 1.5))
 (do 34 (list.add (field (local p) Koi) (field (local c) K)))
 (do 35 (list.add (field (local p) Koi) (i32 9)))
 (do 36 (list.add (field (local p) Koi) (i32 11)))
 (let 37 q Pond (call made (field (local p) W)))
 (do 38 (array.copy (field (local p) Cells) (i32 1) (field (local q) Cells) (i32 0) (i32 3)))
 (do 39 (array.clear (field (local p) Cells) (i32 0) (length (field (local p) Cells))))
 (return 40 (bin add f32 (field (index (field (local q) Cells) (i32 1)) F)
   (conv i32 f32 (bin add i32 (length (field (local p) Koi)) (index (field (local p) Koi) (i32 2)))))))
(fn spans entry (params (value n i32)) (returns i32)
 (let 50 s i32[:] (stackalloc i32 (local n)))
 (for 51 i (i32 0) (length (local s)) (set 52 (index (local s) (local i)) (local i)))
 (let 53 t i32[:] (slice (local s) (i32 2) (i32 3)))
 (let 54 a i32[] (newarray i32 (i32 4)))
 (set 55 (index (local a) (i32 3)) (i32 40))
 (let 56 u i32[:] (span (local a)))
 (let 57 none i32[:] (span (null i32[])))
 (return 58 (bin add i32 (bin add i32 (index (local t) (i32 2)) (index (local u) (i32 3))) (length (local none)))))
(fn outside entry (params (value i i32)) (returns i32)
 (let 60 xs i32[] (newarray i32 (i32 3)))
 (return 61 (index (local xs) (local i))))
(fn none entry (params) (returns i32)
 (let 62 p Pond (null Pond))
 (return 63 (field (local p) W)))
(fn changed entry (params) (returns i32)
 (let 64 xs i32[+] (newlist i32 (i32 0)))
 (do 65 (list.add (local xs) (i32 1)))
 (each 66 x i32 (local xs) (do 67 (list.add (local xs) (local x))))
 (return 68 (length (local xs))))
(fn full entry (params (value n i32)) (returns i32)
 (let 69 xs i32[] (newarray i32 (local n)))
 (return 70 (length (local xs))))
(fn negative entry (params) (returns i32)
 (let 71 xs i32[] (newarray i32 (i32 -1)))
 (return 72 (length (local xs))))
(fn many entry (params (value n i32)) (returns i32)
 (let 73 s i32 (i32 0))
 (for 74 i (i32 0) (local n) (set 75 (local s) (bin add i32 (local s) (length (newarray i32 (i32 1000))))))
 (return 76 (local s)))
(fn down (params (value n i32)) (returns i32)
 (if 80 (bin le i32 (local n) (i32 0)) ((return 81 (i32 0))) ())
 (return 82 (bin add i32 (call down (bin sub i32 (local n) (i32 1))) (i32 1))))
(fn deep entry (params (value n i32)) (returns i32)
 (return 83 (call down (local n))))
"#;

#[test]
fn arrays_spans_lists_and_objects_come_from_the_arena_and_stop_where_dotnet_throws() {
    let module = crate::fusion::island(
        TREES,
        &[
            "squares", "listed", "ponds", "spans", "outside", "none", "changed", "full", "negative", "many",
            "deep",
        ],
    )
    .unwrap();
    if !Command::new("node").arg("--version").output().is_ok_and(|out| out.status.success()) {
        eprintln!("skipped the arena's node run: node is not on PATH");
        return;
    }
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost-fusion-arena-node-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    let path = out.join("heap.wasm");
    std::fs::write(&path, module).unwrap();
    let full = crate::fusion::ARENA_FULL;
    let calls = [
        // 0 + 1 + 4 + ... + 81, and ten elements.
        ("squares,10", 10_000_285.0),
        // 7 to 11, the first taken out and the next made 100; four left.
        ("listed,5", 400_130.0),
        // The cell copied keeps its 1.5; the list of three grew past two.
        ("ponds,3", 15.5),
        ("spans,6", 44.0),
        // Stops: the line, below zero; the arena's with its mark.
        ("outside,3", -61.0),
        ("outside,-1", -61.0),
        ("none", -63.0),
        ("changed", -66.0),
        ("full,3000000", -f64::from(full | 69)),
        ("negative", -71.0),
        // A thousand arrays of a thousand each in one call: the arena holds them.
        ("many,1000", 1_000_000.0),
        // Calls nested 500 deep and no deeper, counted by the module itself, so a page
        // (whose own stack holds far more) stops where the machine code does; and a stop
        // leaves no count behind for the next call.
        ("deep,498", 498.0),
        ("deep,600", -f64::from(crate::fusion::DEEP)),
        ("deep,498", 498.0),
    ];
    let mut command = Command::new("node");
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion_oracle");
    command.arg(here.join("heap.mjs")).arg(&path).args(calls.iter().map(|(call, _)| call));
    let output = command.output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}{}", String::from_utf8_lossy(&output.stderr));
    for ((call, wanted), line) in calls.iter().zip(said.lines()) {
        let got = match line.strip_prefix(&format!("{call} = ")) {
            Some(value) => value.parse::<f64>().unwrap(),
            None => -line.strip_prefix(&format!("{call} stop ")).unwrap().parse::<f64>().unwrap(),
        };
        assert_eq!(got, *wanted, "{call}: {said}");
    }
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn a_game_that_draws_from_a_seeded_random_carries_dotnet_s_algorithm_and_its_licence() {
    let drawing = "(fn step entry (params (value dt f32) (columns b (X f32 mut))) (returns) (let 1 r frost.Random (call frost.random.new (i32 3))) (set 2 (at b X (i32 0)) (conv i32 f32 (call frost.random.next (local r))))) (step step (b Body))";
    let game = crate::fusion::game("Body X:f32", &[("a.cs", drawing)]).unwrap();
    assert!(game.random, "the module has .NET's Random");
    assert!(
        game.descriptions[0].ends_with(&format!("arena {}\n", crate::fusion::ARENA_SIZE)),
        "{}",
        game.descriptions[0]
    );
    assert!(crate::fusion::RANDOM_LICENCE.contains(".NET Foundation"));
    // A game that makes nothing has neither, and no arena.
    let plain = "(fn step entry (params (value dt f32) (columns b (X f32 mut))) (returns) (set 2 (at b X (i32 0)) (local dt))) (step step (b Body))";
    let game = crate::fusion::game("Body X:f32", &[("a.cs", plain)]).unwrap();
    assert!(!game.random && !game.descriptions[0].contains("arena"), "{}", game.descriptions[0]);
}

/// `list.addall` against a `list.add` an element (`one` not 0), from an array of floats, of
/// whole numbers and of doubles and from a list of `uint`, each made `double`: every number in
/// its place (a sum that weighs each by where it is), at every length round the four a turn.
const ADDED: &str = r#"
(fn sum (params (value out f64[+])) (returns f64)
 (let 1 s f64 (f64 0.0))
 (for 2 i (i32 0) (length (local out)) (set 3 (local s) (bin add f64 (bin mul f64 (local s) (f64 0.75)) (index (local out) (local i)))))
 (return 4 (bin add f64 (local s) (conv i32 f64 (length (local out))))))
(fn floats entry (params (value pad i32) (value n i32) (value one i32)) (returns f64)
 (let 10 pads i32[] (newarray i32 (local pad)))
 (let 11 xs f32[] (newarray f32 (local n)))
 (for 12 i (i32 0) (local n) (set 13 (index (local xs) (local i)) (bin sub f32 (bin mul f32 (conv i32 f32 (local i)) (f32 1.1)) (f32 300.0))))
 (let 14 out f64[+] (newlist f64 (i32 64)))
 (do 15 (list.add (local out) (f64 7.0)))
 (if 16 (bin ne i32 (local one) (i32 0))
  ((for 17 i (i32 0) (local n) (do 18 (list.add (local out) (conv f32 f64 (index (local xs) (local i)))))))
  ((do 19 (list.addall (local out) (local xs)))))
 (return 20 (call sum (local out))))
(fn wholes entry (params (value n i32) (value one i32)) (returns f64)
 (let 30 xs i32[] (newarray i32 (local n)))
 (for 31 i (i32 0) (local n) (set 32 (index (local xs) (local i)) (bin mul i32 (local i) (i32 -1640531535))))
 (let 33 out f64[+] (newlist f64 (i32 0)))
 (if 34 (bin ne i32 (local one) (i32 0))
  ((for 35 i (i32 0) (local n) (do 36 (list.add (local out) (conv i32 f64 (index (local xs) (local i)))))))
  ((do 37 (list.addall (local out) (local xs)))))
 (return 38 (call sum (local out))))
(fn unsigned entry (params (value n i32) (value one i32)) (returns f64)
 (let 40 xs u32[+] (newlist u32 (i32 3)))
 (for 41 i (i32 0) (local n) (do 42 (list.add (local xs) (conv i32 u32 (bin mul i32 (local i) (i32 -1640531535))))))
 (let 43 out f64[+] (newlist f64 (i32 5)))
 (do 44 (list.add (local out) (f64 1.0)))
 (if 45 (bin ne i32 (local one) (i32 0))
  ((for 46 i (i32 0) (local n) (do 47 (list.add (local out) (conv u32 f64 (index (local xs) (local i)))))))
  ((do 48 (list.addall (local out) (local xs)))))
 (return 49 (call sum (local out))))
(fn doubles entry (params (value n i32) (value one i32)) (returns f64)
 (let 50 xs f64[] (newarray f64 (local n)))
 (for 51 i (i32 0) (local n) (set 52 (index (local xs) (local i)) (bin div f64 (conv i32 f64 (local i)) (f64 -3.0))))
 (let 53 out f64[+] (newlist f64 (i32 4)))
 (if 54 (bin ne i32 (local one) (i32 0))
  ((for 55 i (i32 0) (local n) (do 56 (list.add (local out) (index (local xs) (local i))))))
  ((do 57 (list.addall (local out) (local xs)))))
 (return 58 (call sum (local out))))
"#;

#[test]
fn a_list_given_every_element_at_once_holds_what_an_add_an_element_held_and_asks_the_arena_for_no_more() {
    let ways = ["floats", "wholes", "unsigned", "doubles"];
    let module = crate::fusion::island(ADDED, &ways).unwrap();
    if !Command::new("node").arg("--version").output().is_ok_and(|out| out.status.success()) {
        eprintln!("skipped the arena's node run: node is not on PATH");
        return;
    }
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost-fusion-addall-node-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    let path = out.join("added.wasm");
    std::fs::write(&path, module).unwrap();
    let mut calls = Vec::new();
    for n in [0, 1, 2, 3, 4, 5, 7, 8, 9, 63, 64, 65, 66, 1000, 4099] {
        for one in [1, 0] {
            calls.push(format!("floats,0,{n},{one}"));
        }
        for way in &ways[1..] {
            for one in [1, 0] {
                calls.push(format!("{way},{n},{one}"));
            }
        }
    }
    // At the arena's edge: 100,000 floats added to a list of one, after `pad` whole numbers
    // and the floats themselves took their part of the 8 MiB. One an element grows the list
    // through every array from 128 to 131,072 doubles, about 2 MiB in all; at once, only the
    // last, 1 MiB. Wherever the one-by-one adds fit, the adds at once fit and hold the same.
    let pads = [0, 1_000_000, 1_400_000, 1_500_000, 1_550_000, 1_600_000, 1_700_000, 1_800_000, 1_900_000];
    for pad in pads {
        for one in [1, 0] {
            calls.push(format!("floats,{pad},100000,{one}"));
        }
    }
    let mut command = Command::new("node");
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion_oracle");
    command.arg(here.join("heap.mjs")).arg(&path).args(&calls);
    let output = command.output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}{}", String::from_utf8_lossy(&output.stderr));
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), calls.len(), "{said}");
    let got = |at: usize| lines[at].strip_prefix(&format!("{} ", calls[at])).unwrap().to_owned();
    let full = crate::fusion::ARENA_FULL;
    let (mut only_at_once, mut both) = (0, 0);
    for at in (0..calls.len()).step_by(2) {
        let (each, all) = (got(at), got(at + 1));
        if each.starts_with("= ") {
            assert_eq!(all, each, "{} and at once: {said}", calls[at]);
        } else if all.starts_with("= ") {
            // Only the adds one by one ran out, at their own line, the arena's mark on it.
            assert_eq!(each, format!("stop {}", full | 18), "{}: {said}", calls[at]);
            only_at_once += 1;
        } else {
            // Both out of the arena, each at its own line.
            assert_eq!(
                (each, all),
                (format!("stop {}", full | 18), format!("stop {}", full | 19)),
                "{}: {said}",
                calls[at]
            );
            both += 1;
        }
    }
    assert!(only_at_once > 0 && both > 0, "the edge was not reached both ways: {said}");
    std::fs::remove_dir_all(out).unwrap();
}

/// `list.addall` against a `list.add` a digit from the highest (`one` not 0), after `pre`
/// characters in a builder that starts with no room: every character in its place (a sum
/// that weighs each by where it is) and as many of them.
const DIGITS: &str = r#"
(fn digits entry (params (value hi i32) (value lo i32) (value pre i32) (value one i32)) (returns i32)
 (let 1 n u64 (bin or u64 (bin shl u64 (conv u32 u64 (conv i32 u32 (local hi))) (u64 32)) (conv u32 u64 (conv i32 u32 (local lo)))))
 (let 2 out char[+] (newlist char (i32 0)))
 (for 3 i (i32 0) (local pre) (do 3 (list.add (local out) (char 120))))
 (if 4 (bin ne i32 (local one) (i32 0))
  ((let 5 place u64 (u64 1))
   (while 6 (bin ge u64 (bin div u64 (local n) (local place)) (u64 10)) (set 6 (local place) (bin mul u64 (local place) (u64 10))))
   (while 7 (bool 1)
    (let 8 digit u64 (bin div u64 (local n) (local place)))
    (do 9 (list.add (local out) (conv i32 char (bin add i32 (i32 48) (conv u64 i32 (local digit))))))
    (set 10 (local n) (bin sub u64 (local n) (bin mul u64 (local digit) (local place))))
    (if 11 (bin eq u64 (local place) (u64 1)) ((break 11)) ())
    (set 12 (local place) (bin div u64 (local place) (u64 10)))))
  ((do 13 (list.addall (local out) (local n)))))
 (do 14 (list.add (local out) (char 46)))
 (let 15 s i32 (length (local out)))
 (for 16 i (i32 0) (length (local out)) (set 17 (local s) (bin add i32 (bin mul i32 (local s) (i32 31)) (conv char i32 (index (local out) (local i))))))
 (return 18 (local s)))
"#;

#[test]
fn a_whole_number_s_digits_added_at_once_are_the_digits_added_one_by_one() {
    let module = crate::fusion::island(DIGITS, &["digits"]).unwrap();
    if !Command::new("node").arg("--version").output().is_ok_and(|out| out.status.success()) {
        eprintln!("skipped the digits' node run: node is not on PATH");
        return;
    }
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost-fusion-addwhole-node-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    let path = out.join("digits.wasm");
    std::fs::write(&path, module).unwrap();
    // Every count of digits from one to twenty, each power of ten and the number before it.
    let mut numbers = vec![0u64, 7, u64::MAX, 1 << 63, 1 << 32, (1 << 32) - 1, 1_234_567_890_123_456_789];
    let mut ten = 1u64;
    for _ in 0..19 {
        ten *= 10;
        numbers.extend([ten - 1, ten, ten + 1]);
    }
    let mut calls = Vec::new();
    for number in &numbers {
        for pre in [0, 1, 3, 4, 5, 13, 16, 31] {
            for one in [1, 0] {
                calls.push(format!(
                    "digits,{},{},{pre},{one}",
                    (number >> 32) as u32 as i32,
                    *number as u32 as i32
                ));
            }
        }
    }
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion_oracle");
    let output = Command::new("node").arg(here.join("heap.mjs")).arg(&path).args(&calls).output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}{}", String::from_utf8_lossy(&output.stderr));
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), calls.len(), "{said}");
    for at in (0..calls.len()).step_by(2) {
        let got = |at: usize| lines[at].strip_prefix(&format!("{} ", calls[at])).unwrap().to_owned();
        assert!(got(at).starts_with("= "), "{}: {said}", calls[at]);
        assert_eq!(got(at + 1), got(at), "{} and at once", calls[at]);
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// `a[x % a.Length]` of unsigned numbers is inside `a` (`emit/sure.rs`, a remainder by the
/// length): its index is not compared, and one by another array's length is. What it gives
/// and where it stops are as before: an array of none stops at the division.
const BUCKETS: &str = r#"
(fn own entry (params (value n i32) (value hash i32)) (returns i32)
 (let 1 a i32[] (newarray i32 (local n)))
 (for 2 i (i32 0) (local n) (set 2 (index (local a) (local i)) (bin add i32 (local i) (i32 100))))
 (return 3 (index (local a) (conv u32 i32 (bin rem u32 (conv i32 u32 (local hash)) (conv i32 u32 (length (local a))))))))
(fn other entry (params (value n i32) (value hash i32)) (returns i32)
 (let 5 a i32[] (newarray i32 (local n)))
 (let 6 b i32[] (newarray i32 (i32 2)))
 (return 7 (index (local b) (conv u32 i32 (bin rem u32 (conv i32 u32 (local hash)) (conv i32 u32 (length (local a))))))))
"#;

#[test]
fn an_index_that_is_a_remainder_by_its_array_s_length_is_not_compared_and_another_array_s_is() {
    use crate::fusion::emit::CHECKS;
    let counted = |way: &str| {
        CHECKS.with(|checks| checks.set([0; 5]));
        let module = crate::fusion::island(BUCKETS, &[way]).unwrap();
        (module, CHECKS.with(std::cell::Cell::get))
    };
    // Compared and proved, of the one index that is no loop's counter.
    let (_, own) = counted("own");
    let (_, other) = counted("other");
    assert!(own[1] > other[1] && own[0] < other[0], "{own:?} {other:?}");
    let module = crate::fusion::island(BUCKETS, &["own", "other"]).unwrap();
    if !Command::new("node").arg("--version").output().is_ok_and(|out| out.status.success()) {
        eprintln!("skipped the buckets' node run: node is not on PATH");
        return;
    }
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost-fusion-buckets-node-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    let path = out.join("buckets.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = [
        "own,7,0",
        "own,7,6",
        "own,7,7",
        "own,7,-1",
        "own,1,12345",
        "own,0,5",
        "other,7,1",
        "other,7,2",
        "other,0,1",
    ];
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion_oracle");
    let output = Command::new("node").arg(here.join("heap.mjs")).arg(&path).args(calls).output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}{}", String::from_utf8_lossy(&output.stderr));
    // 4294967295 % 7 is 3.
    let gave = ["= 100", "= 106", "= 100", "= 103", "= 100", "stop 3", "= 0", "stop 7", "stop 7"];
    let lines: Vec<String> = calls.iter().zip(gave).map(|(call, gave)| format!("{call} {gave}")).collect();
    assert_eq!(said.lines().collect::<Vec<_>>(), lines, "{said}");
    std::fs::remove_dir_all(out).unwrap();
}
