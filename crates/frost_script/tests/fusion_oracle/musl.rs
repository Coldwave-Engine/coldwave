//! musl's maths in C# (`dotnet/lib/Musl.cs`, exercised by `musl.cs`; docs/fusion-native.md,
//! "Maths in the module"): the `libm` crate here, the C# under .NET (`RunMusl.cs`) and
//! Fusion's module in node each fold the bits of the same answers into the same numbers,
//! with every pass, with none and with each left out. So a sine is one number whether Luau
//! asks the engine for it, .NET runs the C# or the game's own machine code does.
//! `musl.ir` is held to the walk byte for byte.

/// SplitMix64, as `musl.cs` has it.
fn mix(z: i64) -> i64 {
    let z = z.wrapping_add(-7_046_029_254_386_353_131);
    let z = (z ^ ((z >> 30) & 0x3_FFFF_FFFF)).wrapping_mul(-4_658_895_280_553_007_687);
    let z = (z ^ ((z >> 27) & 0x1F_FFFF_FFFF)).wrapping_mul(-7_723_592_293_110_705_685);
    z ^ ((z >> 31) & 0x1_FFFF_FFFF)
}

/// `Musls.Number`, line for line.
fn number(family: i32, at: i32) -> f64 {
    const EDGES: [i64; 39] = [
        0x3fe9_21fb,
        0x3e50_0000,
        0x3e46_a09e,
        0x3e40_0000,
        0x4002_d97c,
        0x400f_6a7a,
        0x4012_d97c,
        0x4015_fdbc,
        0x4019_21fb,
        0x401c_463b,
        0x4139_21fb,
        0x4086_232b,
        0x3fd6_2e42,
        0x3ff0_a2b2,
        0x3e30_0000,
        0x4410_0000,
        0x3fdc_0000,
        0x3ff3_0000,
        0x3fe6_0000,
        0x4003_8000,
        0x41e0_0000,
        0x43f0_0000,
        0x4340_0000,
        0x3fef_ffff,
        0x3ff0_0000,
        0x4090_0000,
        0x4090_cc00,
        0x7fef_ffff,
        0x000f_ffff,
        0x0010_0000,
        0x7ff0_0000,
        0x3fe0_0000,
        0x4000_0000,
        0x3ff8_0000,
        0x4086_2e42,
        0x4087_4910,
        0x4008_0000,
        0x3ff9_21fb,
        0x4009_21fb,
    ];
    let from = |bits: i64| f64::from_bits(bits as u64);
    let r = mix(i64::from(at) * 16 + i64::from(family));
    let u = (r & 0x1F_FFFF_FFFF_FFFF) as f64 / 9_007_199_254_740_992.0;
    match family {
        0 => {
            let low = [0, 0xFFFF_FFFF, 0x5444_2D18][(at / 40 % 3) as usize];
            let sign = if at / 120 % 2 == 0 { 0 } else { i64::MIN };
            from((EDGES.get((at % 40) as usize).copied().unwrap_or(0) << 32) | low | sign)
        }
        1 => (u - 0.5) * 8.0,
        2 => (u - 0.5) * 2.0e6,
        3 => from(r),
        4 => from(
            (((r >> 56) as f64 * std::f64::consts::FRAC_PI_2).to_bits() as i64)
                .wrapping_add(((r >> 40) & 15) - 8),
        ),
        5 => (u - 0.5) * 1500.0,
        6 => from(r & i64::MAX),
        7 => 1.0 + (u - 0.5) * 1.0e-5,
        _ => (r >> 58) as f64 * 0.5,
    }
}

/// What `musl.cs`'s methods give with the `libm` crate for the routines: a line a call, as
/// `RunMusl.cs` and `statics.mjs` write them.
fn engine() -> Vec<String> {
    type One = fn(f64) -> f64;
    type Two = fn(f64, f64) -> f64;
    let ones: [(&str, One); 6] = [
        ("sin", libm::sin),
        ("cos", libm::cos),
        ("tan", libm::tan),
        ("atan", libm::atan),
        ("exp", libm::exp),
        ("log", libm::log),
    ];
    let twos: [(&str, Two); 2] = [("atan2", libm::atan2), ("pow", libm::pow)];
    // Any not-a-number's bits are the one's, as the engine reads a number's bits.
    let fold = |sum: i64, answer: f64| {
        let bits = if answer.is_nan() { 0x7FF8_0000_0000_0000 } else { answer.to_bits() as i64 };
        (sum ^ bits).wrapping_mul(1_099_511_628_211)
    };
    let narrow = |x: f64| f64::from(x as f32);
    // A line for each block of each family: `count` turns, each folding in what the turn's place gives.
    let blocks = |name: &str, count: i32, folded: &dyn Fn(i64, i32, i32) -> i64| -> Vec<String> {
        let block = |family: i32, block: i32| {
            (0..count).fold(1_469_598_103_934_665_603, |sum, i| folded(sum, family, block * 256 + i))
        };
        (0..9)
            .flat_map(|family| (0..4).map(move |at| (family, at)))
            .map(|(family, at)| format!("musls_{name},{family},{at} = {}", block(family, at) as u64))
            .collect()
    };
    // The family's number, and the family three on's.
    let each = |name: &str, folded: &dyn Fn(i64, f64, f64) -> i64| {
        blocks(name, 256, &|sum, family, at| folded(sum, number(family, at), number((family + 3) % 9, at)))
    };
    let mut lines = Vec::new();
    for (name, one) in ones {
        lines.extend(each(name, &|sum, x, _| fold(sum, one(x))));
    }
    for (name, two) in twos {
        lines.extend(each(name, &|sum, x, y| fold(sum, two(x, y))));
    }
    // `Named`: the power's second number is drawn first.
    lines.extend(blocks("named", 128, &|sum, family, at| {
        let first = at - at % 256 + 2 * (at % 256);
        fold(sum, libm::pow(number(family, first + 1), number(8, first)))
    }));
    // In the order `Pointed` and `Single` fold them.
    let all = |sum: i64, x: f64, y: f64, kept: &dyn Fn(f64) -> f64| {
        let sum = ones[..4].iter().fold(sum, |sum, (_, one)| fold(sum, kept(one(x))));
        let sum = fold(sum, kept(libm::atan2(x, y)));
        let sum = ones[4..].iter().fold(sum, |sum, (_, one)| fold(sum, kept(one(x))));
        fold(sum, kept(libm::pow(x, y)))
    };
    lines.extend(each("pointed", &|sum, x, y| all(sum, x, y, &|answer| answer)));
    lines.extend(each("single", &|sum, x, y| all(sum, narrow(x), narrow(y), &narrow)));
    lines
}

#[cfg(feature = "dotnet")]
#[test]
fn musl_s_maths_in_csharp_are_the_engine_s_bits_under_dotnet_and_in_the_module() {
    use super::{has_node, here, run, walk};
    use crate::fusion::game::{island_with, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    let Some((out, walked)) = walk("musl-walk") else { return };
    let (finished, said) = walked("musl.cs", &out.join("musl.ir"), &["--auto"]);
    let verdicts: Vec<&str> =
        said.lines().filter(|line| line.starts_with("musl.cs\t") || line.contains("\tMusl.")).collect();
    assert!(
        finished && verdicts.len() > 30 && verdicts.iter().all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("musl.ir")).unwrap(),
        include_str!("musl.ir"),
        "musl.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("musl.cs+RunMusl.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("musls_")).collect();
    let engine = engine();
    assert_eq!(engine.len(), 396);
    assert_eq!(dotnet, engine, ".NET's answers are not the `libm` crate's");
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.dedup();
    if !has_node() {
        return;
    }
    for (label, passes) in Passes::each() {
        let module = island_with(include_str!("musl.ir"), &alone, Collecting::Half, passes).unwrap();
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module).unwrap();
        let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
        let node = run(Command::new("node").arg(here().join("statics.mjs")).arg(&path).args(calls));
        let node: Vec<&str> = node.lines().collect();
        assert_eq!(node, dotnet, "with the passes `{label}`");
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// A game whose step asks a sine has musl's routine in its module, and says so for the list
/// of what an exported game is made with; one that does not, does not.
#[test]
fn a_game_that_asks_a_sine_carries_musl_s_and_says_so() {
    let step = "(fn step entry (params (value dt f32) (columns b (X f32 mut))) (returns) (set 9 (at b X (i32 0)) (conv f64 f32 (call maths_sin (conv f32 f64 (local dt)))))) (step step (b Body))";
    let asking = format!("{}{step}", include_str!("musl.ir"));
    assert!(crate::fusion::game("Body X:f32", &[("a.cs", &asking)]).unwrap().maths);
    let plain = "(fn step entry (params (value dt f32) (columns b (X f32 mut))) (returns) (set 2 (at b X (i32 0)) (local dt))) (step step (b Body))";
    assert!(!crate::fusion::game("Body X:f32", &[("a.cs", plain)]).unwrap().maths);
}

/// What a loop four rows at a time asks of musl's sine and cosine (`src/fusion/lanes.ir`):
/// both of two lanes at once, each the one-lane routine's bits. `lanes_turn` folds the answers for
/// `musl.cs`'s numbers of one family into the same sums `Musls.Sin` and `Musls.Cos` make,
/// from the lane it names, while the other lane holds another family's number at the same
/// place: tiny, small, near, medium, large, infinite and not a number side by side. Every
/// sum must be the `libm` crate's, with every pass, with none and with each left out. And
/// whole pairs of what a game asks for, both lanes of one kind, where the straight way is
/// taken or just is not, are the one-lane routines' own answers.
#[test]
fn musl_s_sine_and_cosine_two_lanes_at_a_time_are_the_one_lane_routine_s_bits() {
    use super::{has_node, run};
    use crate::fusion::game::{island_with, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    const HARNESS: &str = "
(fn lanes_turn (params (value family i32) (value block i32) (value cosine bool) (value high bool)) (returns i64)
  (let 0 sum i64 (i64 1469598103934665603))
  (let 0 other i32 (bin rem i32 (bin add i32 (local family) (if i32 (local high) (i32 6) (i32 3))) (i32 9)))
  (for 0 i (i32 0) (i32 256)
    (let 0 at i32 (bin add i32 (bin mul i32 (local block) (i32 256)) (local i)))
    (let 0 mine f64 (call musls_number (local family) (local at)))
    (let 0 beside f64 (call musls_number (local other) (local at)))
    (let 0 x f64x2 (if f64x2 (local high) (vec with.1 f64x2 (vec splat f64x2 (local beside)) (local mine)) (vec with.1 f64x2 (vec splat f64x2 (local mine)) (local beside))))
    (let 0 both musl_turned (call musl_turns (local x)))
    (let 0 y f64 (if f64 (local cosine) (if f64 (local high) (field (local both) C1) (field (local both) C0)) (if f64 (local high) (field (local both) S1) (field (local both) S0))))
    (set 0 (local sum) (call musls_fold (local sum) (local y))))
  (return 0 (local sum)))
; One of the numbers a game asks for: of any size from 2^-40 to 2^19, a turn or thirty round
; none, or within 2^-10 to 2^-52 of itself of an eighth of a turn, up to 2^17 of them.
(fn lanes_asked (params (value kind i32) (value at i32)) (returns f64)
  (let 0 r i64 (call musls_mix (bin add i64 (bin mul i64 (conv i32 i64 (local at)) (i64 16)) (conv i32 i64 (bin add i32 (local kind) (i32 10))))))
  (let 0 part f64 (call numberbits_int64bitstodouble (bin or i64 (bin and i64 (local r) (i64 4503599627370495)) (i64 4607182418800017408))))
  (let 0 e i32 (conv i64 i32 (bin and i64 (bin shr i64 (local r) (i64 52)) (i64 2047))))
  (let 0 two i64 (bin shl i64 (conv i32 i64 (bin add i32 (i32 983) (bin rem i32 (local e) (i32 60)))) (i64 52)))
  (let 0 sign f64 (if f64 (bin lt i64 (local r) (i64 0)) (f64 0xbff0000000000000) (f64 0x3ff0000000000000)))
  (if 0 (bin eq i32 (local kind) (i32 0)) ((return 0 (bin mul f64 (bin mul f64 (local part) (local sign)) (call numberbits_int64bitstodouble (local two))))) ())
  (if 0 (bin eq i32 (local kind) (i32 1)) ((return 0 (bin mul f64 (bin mul f64 (bin sub f64 (local part) (f64 0x3ff0000000000000)) (local sign)) (f64 0x4069000000000000)))) ())
  (let 0 eighth f64 (bin mul f64 (conv i64 f64 (bin and i64 (local r) (i64 131071))) (f64 0x3fe921fb54442d18)))
  (let 0 off i64 (bin shl i64 (conv i32 i64 (bin add i32 (i32 971) (bin rem i32 (local e) (i32 43)))) (i64 52)))
  (return 0 (bin mul f64 (bin mul f64 (local eighth) (local sign)) (bin add f64 (f64 0x3ff0000000000000) (bin mul f64 (bin sub f64 (local part) (f64 0x3ff8000000000000)) (call numberbits_int64bitstodouble (local off)))))))
(fn lanes_other (params (value a f64) (value b f64)) (returns i32)
  (return 0 (if i32 (bin eq i64 (call frost.bits.doubletoint64bits (local a)) (call frost.bits.doubletoint64bits (local b))) (i32 0) (i32 1))))
; How many answers of these pairs are not the one-lane routines', bit for bit.
(fn lanes_pairs (params (value kind i32) (value from i32) (value pairs i32)) (returns i32)
  (let 0 wrong i32 (i32 0))
  (for 0 i (i32 0) (local pairs)
    (let 0 at i32 (bin add i32 (local from) (bin mul i32 (local i) (i32 2))))
    (let 0 a f64 (call lanes_asked (local kind) (local at)))
    (let 0 b f64 (call lanes_asked (local kind) (bin add i32 (local at) (i32 1))))
    (let 0 both musl_turned (call musl_turns (vec with.1 f64x2 (vec splat f64x2 (local a)) (local b))))
    (set 0 (local wrong) (bin add i32 (local wrong) (bin add i32 (bin add i32 (call lanes_other (field (local both) S0) (call musl_sin_2 (local a))) (call lanes_other (field (local both) S1) (call musl_sin_2 (local b)))) (bin add i32 (call lanes_other (field (local both) C0) (call musl_cos_2 (local a))) (call lanes_other (field (local both) C1) (call musl_cos_2 (local b)))))))
  )
  (return 0 (local wrong)))
";
    let engine = engine();
    let mut calls = Vec::new();
    let mut want = Vec::new();
    for (cosine, name) in [(0, "sin"), (1, "cos")] {
        for family in 0..9 {
            for block in 0..4 {
                let line = format!("musls_{name},{family},{block} = ");
                let sum = engine.iter().find_map(|got| got.strip_prefix(&line)).expect("the engine's line");
                for high in 0..2 {
                    let call = format!("lanes_turn,{family},{block},{cosine},{high}");
                    want.push(format!("{call} = {sum}"));
                    calls.push(call);
                }
            }
        }
    }
    for kind in 0..3 {
        let call = format!("lanes_pairs,{kind},0,20000");
        want.push(format!("{call} = 0"));
        calls.push(call);
    }
    if !has_node() {
        return;
    }
    let source = format!("{}{}{HARNESS}", include_str!("../../src/fusion/lanes.ir"), include_str!("musl.ir"));
    let out = super::folder("musl-lanes");
    for (label, passes) in Passes::each() {
        let module = island_with(&source, &["lanes_turn", "lanes_pairs"], Collecting::Half, passes).unwrap();
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module).unwrap();
        let node = run(Command::new("node").arg(super::here().join("statics.mjs")).arg(&path).args(&calls));
        let node: Vec<&str> = node.lines().collect();
        assert_eq!(node, want, "with the passes `{label}`");
    }
    std::fs::remove_dir_all(out).unwrap();
}
