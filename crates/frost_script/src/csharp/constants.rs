//! A number written in a list's walk, held in a register for the loop (docs/fusion-native.md,
//! "A walk's numbers held in registers").
//!
//! On arm64 a C compiler makes a floating-point constant that `fmov`'s eight-bit immediate
//! cannot hold as two instructions: its bits into a whole-number register, then `fmov` into
//! a floating-point one. LLVM's loop pass (MachineLICM) lifts the first out of a loop, being
//! something it can always make again, but the second only while it judges the pressure on
//! registers low, which in a function with a deep nest of loops and many live doubles it
//! does not: Boids' list walk moved six such constants from whole-number registers on every
//! candidate (six of its 39 instructions) while eight floating-point registers stood unused.
//!
//! Fusion's emitter writes such a constant inside a `while` (a walk, which no C compiler makes
//! lanes of: holding a constant of a loop it does make lanes of put the lanes' copy back into
//! the loop, 7% more in the `nested` kernel; `fusion/emit/binary.rs`, `held_bits`) as its bits made
//! a float, which wasm2c writes as two lines: `var_jK = BITSull;` then
//! `var_dN = f64_reinterpret_i64(var_jK);` (`var_iK = BITSu;`, `f32_reinterpret_i32` for a
//! float). Each such pair in a loop is given a variable of the function's, set from the same
//! bits before the outermost loop around it and passed through an empty `asm` that says it is
//! in a floating-point register ([`HELD`]), and the second line reads the variable. The same
//! bits made a float the same way, and the `asm` does nothing to them. Every other machine
//! keeps wasm2c's: the macro is empty, and the C compiler folds the bits into the constant.
//!
//! A loop four rows at a time has the same trouble with a vector: a float written in the
//! code spread over the lanes is a constant to the C compiler, made again at each use in the
//! loop (`dup` from a whole-number register; the sprite scene's loop made 524.0 so every
//! turn). The emitter spreads such a float from its bits as whole numbers
//! (`wide/shape.rs`, `held_lanes`), and the local it is kept in is held where it is set.

use std::collections::HashMap;

use super::machine::BEGUN;

/// The macro that holds a value in a floating-point register, empty but on arm64 (and where
/// the compiler is given one, as the oracle gives the empty one to compare the two C): put in
/// before wasm2c's `wasm_floor`, which is in the top of the file that every unit includes.
const HELD: &str = r#"#ifndef FROST_HELD
#if defined(__aarch64__)
#define FROST_HELD(x) __asm__("" : "+w"(x))
#else
#define FROST_HELD(x) (void)0
#endif
#endif

"#;

/// Before this line of wasm2c's C, [`HELD`] is defined.
const BEFORE: &str = "static double wasm_floor(double x) {";

/// Of two lines `var_jK = BITSull;` and `var_dN = f64_reinterpret_i64(var_jK);` (or a
/// float's): the type, the float's name `var_dN` and the bits made a float, as C.
fn made(bits: &str, float: &str) -> Option<(char, String, String)> {
    let (whole, number) = bits.trim().strip_suffix(';')?.split_once(" = ")?;
    let (name, made) = float.trim().strip_suffix(';')?.split_once(" = ")?;
    let (kind, suffix, how) = match &whole[..whole.len().min(5)] {
        "var_j" => ('d', "ull", "f64_reinterpret_i64"),
        "var_i" => ('f', "u", "f32_reinterpret_i32"),
        _ => return None,
    };
    let digits = number.strip_suffix(suffix)?;
    let plain = |text: &str, start: &str| {
        text.strip_prefix(start)
            .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
    };
    let fits = plain(whole, &whole[..5])
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && plain(name, &format!("var_{kind}"))
        && made == format!("{how}({whole})");
    fits.then(|| (kind, name.to_owned(), format!("{how}({number})")))
}

/// The loops of a function's lines: each from its label to its last `goto`.
fn loops(lines: &[&str]) -> Vec<(usize, usize)> {
    let mut last: HashMap<&str, usize> = HashMap::new();
    for (at, line) in lines.iter().enumerate() {
        let mut rest = *line;
        while let Some(found) = rest.find("goto ") {
            rest = &rest[found + 5..];
            last.extend(rest.find(';').map(|end| (&rest[..end], at)));
        }
    }
    let begun = lines.iter().enumerate().filter_map(|(at, line)| {
        let label = line.trim().strip_suffix(':').filter(|label| label.starts_with("var_L"))?;
        Some((at, *last.get(label).filter(|end| **end >= at)?))
    });
    begun.collect()
}

/// Of three lines `var_jK = BITSull;`, `var_oN = simde_wasm_i64x2_splat(var_jK);` and
/// `var_lM = var_oN;`: the local `var_lM`. Fusion's emitter spreads a float written in the
/// code over a loop's four rows so, and only so (`fusion/emit/wide/shape.rs`, `held_lanes`).
fn spread(bits: &str, splat: &str, kept: &str) -> Option<String> {
    let (whole, number) = bits.trim().strip_suffix(';')?.split_once(" = ")?;
    let (vector, made) = splat.trim().strip_suffix(';')?.split_once(" = ")?;
    let (local, from) = kept.trim().strip_suffix(';')?.split_once(" = ")?;
    let digits = |text: &str, start: &str| {
        text.strip_prefix(start)
            .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
    };
    let fits = digits(whole, "var_j")
        && number.strip_suffix("ull").is_some_and(|n| digits(n, ""))
        && digits(vector, "var_o")
        && made == format!("simde_wasm_i64x2_splat({whole})")
        && digits(local, "var_l")
        && from == vector;
    fits.then(|| local.to_owned())
}

/// The top of wasm2c's C with [`HELD`] in it.
pub(super) fn top(c: &str) -> String {
    match c.find(BEFORE) {
        Some(at) => format!("{}{HELD}{}", &c[..at], &c[at..]),
        None => c.to_owned(),
    }
}

/// One function of wasm2c's C with each walk's constants held in registers (above), and
/// each float a loop of four rows spreads over its lanes held in a vector register from
/// where it is spread: a C compiler sees such a vector as a constant and makes it again at
/// each use in the loop (on arm64 a `dup` from a whole-number register, which its loop pass
/// leaves in the loop as it leaves a float's `fmov`), where held it is made once.
pub(super) fn function(c: &str) -> String {
    let lines: Vec<&str> = c.split_inclusive('\n').collect();
    let spread_at = |at: usize| {
        let first = at.checked_sub(2)?;
        spread(lines[first], lines[first + 1], lines[at])
    };
    let begun = lines.iter().position(|line| line.trim() == BEGUN.trim()).unwrap_or(lines.len());
    let end = (begun..lines.len()).find(|at| lines[*at].starts_with('}')).unwrap_or(lines.len());
    let nests = if REINTERPRETED.iter().any(|made| c.contains(made)) {
        loops(&lines[begun..end])
    } else {
        Vec::new()
    };
    let outermost = |at: usize| {
        let around = nests.iter().map(|(from, to)| (begun + from, begun + to));
        around.filter(|(from, to)| *from <= at && at <= *to).map(|(from, _)| from).min()
    };
    let mut held: Vec<(char, String)> = Vec::new();
    let mut changed: HashMap<usize, (String, usize)> = HashMap::new();
    let mut before: Vec<(usize, usize)> = Vec::new();
    if !nests.is_empty() {
        for at in begun + 1..end {
            let Some((kind, name, bits)) = made(lines[at - 1], lines[at]) else { continue };
            let Some(outer) = outermost(at) else { continue };
            let index = match held.iter().position(|(k, b)| *k == kind && *b == bits) {
                Some(index) => index,
                None => {
                    held.push((kind, bits));
                    held.len() - 1
                }
            };
            changed.insert(at, (name, index));
            if !before.contains(&(outer, index)) {
                before.push((outer, index));
            }
        }
    }
    let mut out = String::with_capacity(c.len());
    for (at, line) in lines.iter().enumerate() {
        let indent = &line[..line.len() - line.trim_start().len()];
        for (_, index) in before.iter().filter(|(outer, _)| *outer == at) {
            out += &format!("  frost_k{index} = {}; FROST_HELD(frost_k{index});\n", held[*index].1);
        }
        match changed.get(&at) {
            Some((name, index)) => out += &format!("{indent}{name} = frost_k{index};\n"),
            None => out += line,
        }
        if at == begun {
            for (index, (kind, _)) in held.iter().enumerate() {
                out += &format!("  {} frost_k{index};\n", if *kind == 'd' { "f64" } else { "f32" });
            }
        }
        if let Some(local) = spread_at(at) {
            out += &format!("{indent}FROST_HELD({local});\n");
        }
    }
    out
}

/// What [`made`] looks for in its second line.
const REINTERPRETED: [&str; 2] = ["f64_reinterpret_i64(var_j", "f32_reinterpret_i32(var_i"];

#[cfg(test)]
mod tests {
    use super::*;

    /// The rewrites of the top and of one function, of a text with both.
    fn c(c: &str) -> String {
        function(&top(c))
    }

    const FUNCTION: &str = r#"static double wasm_floor(double x) {
}
void w2c_game_f1(w2c_game* instance) {
  f64 var_d0, var_d1;
  FUNC_PROLOGUE;
  var_j1 = 4647151865492930560ull;
  var_d1 = f64_reinterpret_i64(var_j1);
  var_i0 = var_d0 > var_d1;
  var_L1:
    var_j1 = 4647151865492930560ull;
    var_d1 = f64_reinterpret_i64(var_j1);
    var_i0 = var_d0 > var_d1;
    var_i1 = 1150681088u;
    var_f1 = f32_reinterpret_i32(var_i1);
    var_f0 *= var_f1;
    var_j2 = 4647151865492930560ull;
    var_d2 = f64_reinterpret_i64(var_j3);
    var_d1 = 480.0;
    if (var_i0) {goto var_L1;}
  FUNC_EPILOGUE;
}
"#;

    #[test]
    fn a_walk_s_constant_is_held_before_its_loop_with_its_bits() {
        let made = c(FUNCTION);
        assert!(made.contains("#define FROST_HELD(x) __asm__(\"\" : \"+w\"(x))"), "{made}");
        assert!(made.contains("  f64 frost_k0;\n  f32 frost_k1;\n"), "{made}");
        let first = made
            .find("frost_k0 = f64_reinterpret_i64(4647151865492930560ull); FROST_HELD(frost_k0);")
            .expect("held");
        assert!(first < made.find("var_L1:").unwrap(), "{made}");
        assert!(
            made.contains("frost_k1 = f32_reinterpret_i32(1150681088u); FROST_HELD(frost_k1);"),
            "{made}"
        );
        // Outside the loop the bits are made there; inside it the variable is read.
        assert!(made.contains("  var_d1 = f64_reinterpret_i64(var_j1);\n  var_i0"), "{made}");
        assert!(made.contains("    var_d1 = frost_k0;\n    var_i0 = var_d0 > var_d1;"), "{made}");
        assert!(made.contains("    var_f1 = frost_k1;\n"), "{made}");
        // Bits of another local, and a literal, are as wasm2c wrote them.
        assert!(made.contains("    var_d2 = f64_reinterpret_i64(var_j3);\n    var_d1 = 480.0;\n"), "{made}");
    }

    #[test]
    fn a_float_spread_over_lanes_is_held_where_it_is_spread_and_nothing_else_is() {
        let function = "static double wasm_floor(double x) {\n}\nvoid w2c_game_f2(w2c_game* instance) {\n  FUNC_PROLOGUE;\n  var_j0 = 4651514727631945728ull;\n  var_o0 = simde_wasm_i64x2_splat(var_j0);\n  var_l45 = var_o0;\n  var_i0 = 7919u;\n  var_o0 = simde_wasm_i32x4_splat(var_i0);\n  var_l64 = var_o0;\n  var_d0 = 944.0;\n  var_o0 = simde_wasm_f64x2_splat(var_d0);\n  var_l50 = var_o0;\n  var_j0 = var_l3;\n  var_o0 = simde_wasm_i64x2_splat(var_j0);\n  var_l9 = var_o0;\n  FUNC_EPILOGUE;\n}\n";
        let made = c(function);
        assert!(made.contains("  var_l45 = var_o0;\n  FROST_HELD(var_l45);\n  var_i0 = 7919u;"), "{made}");
        assert_eq!(made.matches("FROST_HELD(var_l").count(), 1, "{made}");
        assert!(
            spread("var_j1 = 5ull;", "var_o2 = simde_wasm_i64x2_splat(var_j1);", "var_l7 = var_o2;")
                .as_deref()
                == Some("var_l7")
        );
        for (bits, splat, kept) in [
            ("var_j1 = 5ull;", "var_o2 = simde_wasm_i64x2_splat(var_j1);", "var_l7 = var_o3;"),
            ("var_j1 = 5ull;", "var_o2 = simde_wasm_i64x2_splat(var_j2);", "var_l7 = var_o2;"),
            ("var_j1 = 5u;", "var_o2 = simde_wasm_i64x2_splat(var_j1);", "var_l7 = var_o2;"),
            ("var_i1 = 5u;", "var_o2 = simde_wasm_i32x4_splat(var_i1);", "var_l7 = var_o2;"),
            ("var_j1 = var_l4;", "var_o2 = simde_wasm_i64x2_splat(var_j1);", "var_l7 = var_o2;"),
            ("var_j1 = 5ull;", "var_o2 = simde_wasm_i64x2_splat(var_j1);", "var_p7 = var_o2;"),
        ] {
            assert!(spread(bits, splat, kept).is_none(), "{bits} {splat} {kept}");
        }
    }

    #[test]
    fn only_a_whole_number_s_bits_made_a_float_in_two_lines_is_held() {
        assert!(made("var_j1 = 5ull;", "var_d2 = f64_reinterpret_i64(var_j1);").is_some());
        assert!(made("var_i1 = 5u;", "var_f2 = f32_reinterpret_i32(var_i1);").is_some());
        for (bits, float) in [
            ("var_j1 = var_l5;", "var_d2 = f64_reinterpret_i64(var_j1);"),
            ("var_j1 = 5ull;", "var_d2 = f64_reinterpret_i64(var_j2);"),
            ("var_i1 = 5u;", "var_d2 = f64_reinterpret_i64(var_i1);"),
            ("var_j1 = 5u;", "var_d2 = f64_reinterpret_i64(var_j1);"),
            ("var_j1 = 5ull;", "var_d2 = f64_reinterpret_i64(var_j1) + 1.0;"),
            ("var_l1 = 5ull;", "var_d2 = f64_reinterpret_i64(var_l1);"),
        ] {
            assert!(made(bits, float).is_none(), "{bits} {float}");
        }
    }
}
