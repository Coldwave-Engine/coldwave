//! The collector of the persistent heap (`collect.cs`, docs/fusion-native.md, "The
//! collector"): every method under .NET and as Fusion's module in node gives the same
//! number, whether the module collects when more than half of its heap is used, as a game's
//! does, or before every call. `collect.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn a_heap_collected_between_calls_gives_what_dotnet_gives_for_a_million_calls() {
    use super::{has_node, here, run, walk};
    use crate::fusion::game::island_collecting;
    use crate::fusion::Collecting;
    use std::process::Command;
    let Some((out, walked)) = walk("collect-walk") else { return };
    let source = here().join("collect.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("collect.ir"), &[]);
    assert!(finished, "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("collect.ir")).unwrap(),
        include_str!("collect.ir"),
        "collect.ir is stale; inspect the walk's changes before updating it"
    );
    let sources = format!("{source}+{}", here().join("RunCollect.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> =
        dotnet.lines().filter(|line| line.starts_with("held_") || line.starts_with("lk_")).collect();
    // Forty rounds of eleven calls, and the two loops; .NET stops at none.
    assert_eq!(dotnet.len(), 442, "{dotnet:?}");
    assert!(dotnet.iter().all(|line| !line.ends_with(" stop")), "{dotnet:?}");
    if !has_node() {
        return;
    }
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.retain(|name| *name != "lk_loop");
    alone.extend(["lk_rename", "lk_hud", "lk_mode"]);
    alone.sort_unstable();
    alone.dedup();
    let calls: Vec<&str> = dotnet.iter().map(|line| line.split(' ').next().unwrap()).collect();
    let node = |collecting: Collecting, calls: &[&str]| {
        let module = island_collecting(include_str!("collect.ir"), &alone, collecting).unwrap();
        let path = out.join("collect.wasm");
        std::fs::write(&path, module).unwrap();
        run(Command::new("node").arg(here().join("collect.mjs")).arg(&path).args(calls))
    };
    // As a game's module collects: only when more than half of the heap is used, which
    // the million calls of each of the review's three methods come to some hundreds of
    // times, with everything `Held` keeps moved each time and used again after.
    let half = node(Collecting::Half, &calls);
    assert_eq!(half.lines().collect::<Vec<_>>(), dotnet);
    // And only when half is used, the rule before 15 Dec 2026: the same numbers.
    let half_only = node(Collecting::HalfOnly, &calls);
    assert_eq!(half_only.lines().collect::<Vec<_>>(), dotnet);
    // Before every call: every shape `Held` keeps is moved between any two calls. The
    // long loop is left to the module above (it would be three million collections).
    let short: Vec<&str> = calls.iter().copied().filter(|call| *call != "lk_loop,1000000").collect();
    let every = node(Collecting::Every, &short);
    // (What `Held` keeps does not go by what the loop's class keeps: the rounds after the
    // loop give .NET's numbers without it.)
    for (ours, theirs) in every.lines().zip(dotnet.iter().filter(|line| !line.starts_with("lk_loop,1000000")))
    {
        assert_eq!(ours, *theirs);
    }
    assert_eq!(every.lines().count(), short.len(), "{every}");
    // With no collector the heap fills, as the review found, and the call that asks for
    // more stops with the heap's own mark: nothing goes on silently.
    let never = node(Collecting::Never, &["lk_loop,1000000"]);
    let stopped: Vec<&str> = never.trim().split(' ').collect();
    let [_, "stop", line, "at", at] = stopped[..] else { panic!("{never}") };
    assert_ne!(line.parse::<u32>().unwrap() & crate::fusion::LASTING_FULL, 0, "{never}");
    // Some thousands of calls a MiB of heap.
    assert!(at.parse::<u32>().unwrap() < 20_000 * (crate::fusion::LASTING_SIZE >> 20), "{never}");
    std::fs::remove_dir_all(out).unwrap();
}

/// What a collection costs, for a person to read (docs/fusion-native.md, "The collector",
/// has what it gave): `cargo test -p frost_script --test fusion the_cost_of -- --ignored
/// --nocapture`. `cost.mjs` times a call that makes nothing, in node, in a module that
/// collects before every call, one that collects as a game's does (when more than half of
/// the heap is used: never, here, but with 12,000 books kept, and then before every call)
/// and one with no collector, with nothing kept and with 100 to 12,000 books kept.
#[test]
#[ignore = "a measurement, not a check: it prints times"]
fn the_cost_of_a_collection_in_node() {
    use super::{folder, has_node, here, run};
    use crate::fusion::game::{island_collecting, Collecting};
    if !has_node() {
        return;
    }
    let out = folder("collect-cost");
    let mut command = std::process::Command::new("node");
    command.arg(here().join("cost.mjs"));
    for (name, collecting) in
        [("every", Collecting::Every), ("half", Collecting::Half), ("never", Collecting::Never)]
    {
        let alone = ["big_fill", "big_touch"];
        let module = island_collecting(include_str!("collect.ir"), &alone, collecting).unwrap();
        let path = out.join(format!("{name}.wasm"));
        std::fs::write(&path, module).unwrap();
        command.arg(path);
    }
    eprintln!("{}", run(&mut command));
    std::fs::remove_dir_all(out).unwrap();
}

/// A module whose static fields hold no address has no persistent heap and no collector:
/// it is byte for byte what it was before there was one, alone and as a game (the two
/// numbers are of the modules the code before the collector made of these trees, 6 Dec
/// 2026), whatever is said of collecting. One whose static field holds a list has the
/// collector, and is another module for each way of collecting.
#[test]
fn a_module_whose_static_fields_hold_no_address_has_no_collector_and_is_what_it_was() {
    use crate::fusion::game::{island_collecting, island_with, Collecting};
    use crate::fusion::passes::Passes;
    let fnv = |bytes: &[u8]| {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        })
    };
    let numbers = "(struct Pt (X f32) (Y f32))
(static S.count i32)
(static S.at Pt)
(static S.wide i64)
(fn begin (params) (returns)
  (set 1 (static S.count) (i32 7))
  (set 1 (static S.at) (new Pt (X (f32 0x3fc00000)) (Y (f32 0xbf000000)))))
(init begin)
(fn bump entry (params (value n i32)) (returns i32)
  (let 2 made i32[] (newarray i32 (local n)))
  (set 3 (static S.count) (bin add i32 (static S.count) (length (local made))))
  (set 4 (static S.wide) (bin add i64 (static S.wide) (conv i32 i64 (static S.count))))
  (set 5 (static S.at) (new Pt (X (field (static S.at) Y)) (Y (field (static S.at) X))))
  (return 6 (bin add i32 (static S.count) (conv f32 i32 (field (static S.at) X)))))
(fn step entry (params (value dt f32) (columns b (X f32 mut))) (returns)
  (set 8 (static S.count) (bin add i32 (static S.count) (i32 1)))
  (set 9 (at b X (i32 0)) (conv i32 f32 (static S.count))))
(step step (b Body))
";
    let ways = [Collecting::Half, Collecting::Every, Collecting::Never];
    for collecting in ways {
        // With none of the optimiser's passes, which came after: `bump` has a check one proves away.
        let module = island_with(numbers, &["bump"], collecting, Passes::NONE).unwrap();
        assert_eq!((module.len(), fnv(&module)), (501, 0x536e_166e_0700_7d8f));
    }
    let game = crate::fusion::game::game_with("Body x:f32", &[("main.cs", numbers)], Passes::NONE).unwrap();
    assert_eq!((game.bytes.len(), fnv(&game.bytes)), (3191, 0x07b9_819b_f77d_2795));
    let held = "(static S.seen i32[+])
(fn begin (params) (returns) (set 1 (static S.seen) (newlist i32 (i32 0))))
(init begin)
(fn see entry (params (value n i32)) (returns i32)
  (do 2 (list.add (static S.seen) (local n)))
  (return 3 (length (static S.seen))))
";
    let [half, every, never] = ways.map(|collecting| island_collecting(held, &["see"], collecting).unwrap());
    assert!(half != every && half != never && every != never);
    assert!(half.len() > never.len() && half.len() > every.len());
}
