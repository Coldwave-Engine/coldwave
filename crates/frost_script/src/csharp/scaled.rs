//! A covered element's address as one scaled sum (docs/fusion-native.md, "Checks proved
//! away, never dropped": a covered access as one scaled load).
//!
//! wasm2c writes an element's address in WebAssembly's 32-bit arithmetic, the array's
//! address plus the index times the element's size, and the access at that sum widened to
//! 64 bits. The C compiler must then make the 32-bit sum (a shift and an add) before an
//! access that widens it, where the sum made in 64 bits is one access with a scaled index
//! (arm64's `ldr d0, [x1, w2, uxtw #3]`), and in a loop a pointer walked from row to row
//! (`stp q0, q0, [x6], #0x40`: two stores paired, the pointer moved by the same
//! instruction), which a 32-bit sum that may wrap never is. The two sums are the same
//! address when the 32-bit one does not wrap, and for a covered access it does not: the
//! access lies inside a stretch of the memory a checked read already reached, and the
//! memory is shorter than 4 GiB.
//!
//! So a covered load or store (wasm2c's own unchecked one, `covered.rs`) whose address is
//! that sum, written in the lines just before it from two locals and a size of 1, 2, 4, 8
//! or 16 bytes (a product, or a shift as Fusion's loops four rows at a time write it), is
//! given the sum in 64 bits of the same two locals. Between the sum and the access only
//! lines that write one of wasm2c's own temporaries other than the sum's may stand (a
//! store's value, worked out after its address: loads of other elements and what is made
//! of them). Nothing else is touched: a sum of any other shape, a local or the sum itself
//! written between, a checked access.
//! With `held` (the oracle's C) nothing is rewritten; each covered access of that shape is
//! held to its sum not wrapping instead, and one that wraps ends the process.

/// What every covered load passes before its address, as `covered.rs` writes it.
const UNCHECKED: &str = "_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, ";
/// The line the oracle's C puts before a covered access (`covered.rs`).
const HELD: &str = " > frost_high) __builtin_trap();";

/// `var_X = var_Y;`: the two names.
fn moved(line: &str) -> Option<(&str, &str)> {
    let (to, from) = line.trim().strip_suffix(';')?.split_once(" = ")?;
    let plain = |name: &str| name.starts_with("var_") && name[4..].bytes().all(|b| b.is_ascii_alphanumeric());
    (plain(to) && plain(from)).then_some((to, from))
}

/// A line that writes one of wasm2c's temporaries other than `sum` (`var_i3`, `var_o1`:
/// what its stack holds, a letter for the type and the depth), in one statement: between
/// a sum and its access, as wasm2c writes a store's value after its address. Such a line
/// cannot write the sum, nor its base or its index, which are locals or parameters
/// (`var_l`, `var_p`) and which no call writes either.
fn aside(line: &str, sum: &str) -> bool {
    let line = line.trim();
    let Some((to, rest)) = line.split_once(' ') else { return false };
    let temporary = ["var_i", "var_j", "var_f", "var_d", "var_o"].iter().any(|kind| {
        to.strip_prefix(kind)
            .is_some_and(|depth| !depth.is_empty() && depth.bytes().all(|b| b.is_ascii_digit()))
    });
    let assigns = rest
        .split_once(' ')
        .is_some_and(|(op, _)| op.ends_with('=') && !matches!(op, "==" | "!=" | "<=" | ">="));
    temporary && to != sum && assigns && line.ends_with(';') && line.matches(';').count() == 1
}

/// The sum the lines before `end` leave in `var` where the module made it in 64 bits
/// itself, as a loop counted down writes a row's address (`fusion/emit/wide/down.rs`):
/// `A = base; J = (u64)(A); K = twin; M = shift; K <<= (M & 63); J += K; A = (u32)(J);`,
/// the base a 32-bit local and the twin a 64-bit one. The access is covered, so the
/// address it is at, the sum's low half, is inside the memory; and the sum has no high
/// half: before the loop one checked read found the base and every row's bytes below an
/// address's end (`reach`), and the twin is a row of those. The oracle's C holds every
/// such sum to that (`held`), as it does the others.
fn summed_wide(lines: &[&str], end: usize, var: &str) -> Option<String> {
    if end < 7 {
        return None;
    }
    let [l0, l1, l2, l3, l4, l5, l6] = [0, 1, 2, 3, 4, 5, 6].map(|k| lines[end - 7 + k].trim());
    let (a, base) = moved(l0)?;
    let (j, widened) = l1.strip_suffix(");")?.split_once(" = (u64)(")?;
    let (k, twin) = moved(l2)?;
    let (m, shift) = l3.strip_suffix("ull;")?.split_once(" = ")?;
    let shift = shift.parse::<u32>().ok().filter(|shift| *shift <= 4)?;
    let local = |name: &str| name.starts_with("var_l") || name.starts_with("var_p");
    let wide = |name: &str| name.starts_with("var_j");
    let fits = a == var
        && widened == a
        && a.starts_with("var_i")
        && wide(j)
        && wide(k)
        && wide(m)
        && j != k
        && k != m
        && j != m
        && local(base)
        && local(twin)
        && base != twin
        && l4 == format!("{k} <<= ({m} & 63);")
        && l5 == format!("{j} += {k};")
        && l6 == format!("{a} = (u32)({j});");
    fits.then(|| format!("((u64){base} + ({twin} << {shift}))"))
}

/// The base and index locals and the shift of the sum the lines before `at` leave in
/// `var`: `A = base; C = index; D = size; C *= D; A += C;` (or `D = shift; C <<= (D & 31);`,
/// as a loop four rows at a time writes it) then at most `T = A; A = T;`, then any lines
/// [`aside`] of it. The base and the index are locals or parameters.
fn summed(lines: &[&str], at: usize, var: &str) -> Option<String> {
    let mut end = at;
    while end > 0 && aside(lines[end - 1], var) {
        end -= 1;
    }
    let sum = end;
    if end >= 2 {
        if let (Some((tee, a)), Some((a2, tee2))) = (moved(lines[end - 2]), moved(lines[end - 1])) {
            if a2 == var && a == var && tee == tee2 && tee.starts_with("var_l") {
                end -= 2;
            }
        }
    }
    let tee = (end != sum).then(|| moved(lines[end]).map(|(tee, _)| tee)).flatten();
    if let Some(wide) = summed_wide(lines, end, var) {
        return Some(wide);
    }
    if end < 5 {
        return None;
    }
    let [l0, l1, l2, l3, l4] = [0, 1, 2, 3, 4].map(|k| lines[end - 5 + k].trim());
    let (a, base) = moved(l0)?;
    let (c, index) = moved(l1)?;
    let (d, size) = l2.strip_suffix("u;")?.split_once(" = ")?;
    let shift = if l3 == format!("{c} <<= ({d} & 31);") {
        size.parse::<u32>().ok().filter(|shift| *shift <= 4)?
    } else if l3 == format!("{c} *= {d};") {
        match size {
            "1" => 0,
            "2" => 1,
            "4" => 2,
            "8" => 3,
            "16" => 4,
            _ => return None,
        }
    } else {
        return None;
    };
    let local = |name: &str| name.starts_with("var_l") || name.starts_with("var_p");
    let locals = local(base) && local(index) && base != index;
    let fits = a == var
        && c.starts_with("var_i")
        && d.starts_with("var_i")
        && a != c
        && c != d
        && l4 == format!("{a} += {c};")
        && tee.is_none_or(|tee| tee != base && tee != index);
    (locals && fits).then(|| format!("((u64){base} + ((u64){index} << {shift}))"))
}

/// wasm2c's C with each covered element access of that shape scaled (above).
pub(super) fn c(c: &str, held: bool) -> String {
    let lines: Vec<&str> = c.split_inclusive('\n').collect();
    let mut out = String::with_capacity(c.len());
    for (at, line) in lines.iter().enumerate() {
        let covered = if held {
            at > 0 && lines[at - 1].ends_with(&format!("{HELD}\n"))
        } else {
            // Most lines have no room for one: to look for it is what this costs.
            line.len() > UNCHECKED.len() && line.contains(UNCHECKED)
        };
        let found = covered.then(|| {
            let after = line.find(if held { "(wasm_rt_local_memory_base, " } else { UNCHECKED })?;
            let rest = &line[after..];
            let open = rest.find("(u64)(")? + after;
            let close = line[open + 6..].find(')')? + open + 6;
            let var = &line[open + 6..close];
            let sum = summed(&lines, if held { at - 1 } else { at }, var)?;
            Some((open, close, var, sum))
        });
        match found.flatten() {
            Some((_, _, var, sum)) if held => {
                let sum = &sum[1..sum.len() - 1];
                out += &format!("  if ({sum} != (u64)({var})) __builtin_trap();\n");
                out += line;
            }
            Some((open, close, _, sum)) => {
                out += &line[..open];
                out += &sum;
                out += &line[close + 1..];
            }
            None => out += line,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOAD: &str = "  var_i0 = var_l25;
  var_i1 = var_l140;
  var_i2 = 8u;
  var_i1 *= var_i2;
  var_i0 += var_i1;
  var_l141 = var_i0;
  var_i0 = var_l141;
  var_d0 = f64_load_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, (u64)(var_i0) + 8u);
";

    #[test]
    fn a_covered_element_s_sum_is_made_in_64_bits_and_nothing_else_is() {
        let made = c(LOAD, false);
        assert!(made.ends_with("f64_load_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, ((u64)var_l25 + ((u64)var_l140 << 3)) + 8u);\n"), "{made}");
        assert_eq!(made.lines().count(), LOAD.lines().count());
        // A checked load, a size that is no power of two, the tee writing the base: as written.
        let checked = LOAD.replace("f64_load_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, ", "f64_load_default32(wasm_rt_local_memory_base, wasm_rt_local_memory_size, instance->w2c_env_memory, ");
        assert_eq!(c(&checked, false), checked);
        let twelve = LOAD.replace("8u;\n", "12u;\n");
        assert_eq!(c(&twelve, false), twelve);
        let written = LOAD.replace("var_l141", "var_l25");
        assert_eq!(c(&written, false), written);
        let same = LOAD.replace("var_l140", "var_l25");
        assert_eq!(c(&same, false), same);
    }

    /// A row's address in a loop counted down: the module's own sum in 64 bits, kept in a
    /// local on the way as a loop written by hand keeps it.
    const WALKED: &str = "    var_i0 = var_p3;
    var_j0 = (u64)(var_i0);
    var_j1 = var_l17;
    var_j2 = 2ull;
    var_j1 <<= (var_j2 & 63);
    var_j0 += var_j1;
    var_i0 = (u32)(var_j0);
    var_l8 = var_i0;
    var_i0 = var_l8;
    var_o1 = v128_load_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, (u64)(var_i0));
";

    #[test]
    fn a_sum_the_module_made_in_64_bits_is_the_address_and_nothing_else_is() {
        let made = c(WALKED, false);
        assert!(made.ends_with("v128_load_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, ((u64)var_p3 + (var_l17 << 2)));\n"), "{made}");
        assert_eq!(made.lines().count(), WALKED.lines().count());
        // A twin that is no local, a base that is no local, another shift, a sum not
        // narrowed to the address, a shift by the sum, a checked load: as written.
        for kept in [
            WALKED.replace("var_j1 = var_l17;", "var_j1 = var_j3;"),
            WALKED.replace("var_i0 = var_p3;", "var_i0 = var_i4;"),
            WALKED.replace("var_j2 = 2ull;", "var_j2 = 7ull;"),
            WALKED.replace("var_i0 = (u32)(var_j0);", "var_i0 = (u32)(var_j1);"),
            WALKED.replace("(var_j2 & 63)", "(var_j0 & 63)"),
            WALKED.replace("v128_load_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, ", "v128_load_default32(wasm_rt_local_memory_base, wasm_rt_local_memory_size, instance->w2c_env_memory, "),
        ] {
            assert_eq!(c(&kept, false), kept);
        }
    }

    /// A loop four rows at a time, as wasm2c writes it: the sum by a shift, and a store's
    /// value written between the sum and the store.
    const STORE: &str = "        var_i0 = var_l13;
        var_i1 = var_p9;
        var_i2 = 2u;
        var_i1 <<= (var_i2 & 31);
        var_i0 += var_i1;
        var_o1 = var_l14;
        v128_store_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, (u64)(var_i0) + 16u, var_o1);
";

    #[test]
    fn a_shifted_sum_is_made_in_64_bits_across_a_store_s_value_and_nothing_else_is() {
        let made = c(STORE, false);
        assert!(made.ends_with("v128_store_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, ((u64)var_l13 + ((u64)var_p9 << 2)) + 16u, var_o1);\n"), "{made}");
        assert_eq!(made.lines().count(), STORE.lines().count());
        // A shift past 16 bytes, the sum or a local written between, two statements on the
        // line between, a shift by another local: as written.
        for kept in [
            STORE.replace("var_i2 = 2u;", "var_i2 = 5u;"),
            STORE.replace("var_o1 = var_l14;", "var_i0 = var_l14;"),
            STORE.replace("var_o1 = var_l14;", "var_i0 += var_i1;\n        var_o1 = var_l14;"),
            STORE.replace("var_o1 = var_l14;", "var_l13 = var_i1;\n        var_o1 = var_l14;"),
            STORE.replace("var_o1 = var_l14;", "if (var_i1) {goto var_B4;}\n        var_o1 = var_l14;"),
            STORE.replace("var_o1 = var_l14;", "var_o1 = var_l14; var_l13 = var_i1;"),
            STORE.replace("var_i2 = 2u;", "var_i2 = var_l2;"),
            STORE.replace("<<= (var_i2 & 31)", "<<= var_i2"),
        ] {
            assert_eq!(c(&kept, false), kept);
        }
    }

    /// A store whose value is made of two loads, as wasm2c writes it: the store's address
    /// first, then each load's own sum in temporaries above it.
    const SUMMED: &str = "        var_i0 = var_l61;
        var_i1 = var_l57;
        var_i2 = 2u;
        var_i1 <<= (var_i2 & 31);
        var_i0 += var_i1;
        var_i1 = var_l64;
        var_i2 = var_l57;
        var_i3 = 2u;
        var_i2 <<= (var_i3 & 31);
        var_i1 += var_i2;
        var_o1 = v128_load_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, (u64)(var_i1));
        var_o2 = var_l70;
        var_o1 = simde_wasm_f32x4_add(var_o1, var_o2);
        v128_store_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, (u64)(var_i0), var_o1);
";

    #[test]
    fn a_store_s_sum_is_made_in_64_bits_across_the_loads_its_value_is_made_of() {
        let made = c(SUMMED, false);
        assert!(made.contains("v128_load_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, ((u64)var_l64 + ((u64)var_l57 << 2)));\n"), "{made}");
        assert!(made.ends_with("v128_store_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, ((u64)var_l61 + ((u64)var_l57 << 2)), var_o1);\n"), "{made}");
        assert_eq!(made.lines().count(), SUMMED.lines().count());
        // The store's base or index written while its value is made: the store as written.
        for local in ["var_l61", "var_l57"] {
            let written = SUMMED.replace(
                "        var_o2 = var_l70;",
                &format!("        {local} = var_i1;\n        var_o2 = var_l70;"),
            );
            assert!(c(&written, false).ends_with("(u64)(var_i0), var_o1);\n"));
        }
    }

    #[test]
    fn the_oracle_s_c_holds_each_such_sum_to_not_wrapping() {
        let held = LOAD.replace(
            "  var_d0 = f64_load_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, ",
            "  if ((u64)(var_i0) + 8u + 8u > frost_high) __builtin_trap();\n  var_d0 = f64_load_default32(wasm_rt_local_memory_base, wasm_rt_local_memory_size, instance->w2c_env_memory, ",
        );
        let made = c(&held, true);
        assert!(made.contains("  if ((u64)var_l25 + ((u64)var_l140 << 3) != (u64)(var_i0)) __builtin_trap();\n  var_d0 = f64_load_default32("), "{made}");
        let held = STORE.replace(
            "        v128_store_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, ",
            "        if ((u64)(var_i0) + 16u + 16u > frost_high) __builtin_trap();\n        v128_store_default32(wasm_rt_local_memory_base, wasm_rt_local_memory_size, instance->w2c_env_memory, ",
        );
        let made = c(&held, true);
        assert!(made.contains("frost_high) __builtin_trap();\n  if ((u64)var_l13 + ((u64)var_p9 << 2) != (u64)(var_i0)) __builtin_trap();\n        v128_store_default32("), "{made}");
    }
}
