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
//! lines that write a vector or a float may stand (a store's value). Nothing else is
//! touched: a sum of any other shape, a whole number written between, a checked access.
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

/// A line that writes one vector or float local (`var_o`, `var_f`, `var_d`): between a sum
/// and its access, as wasm2c writes a store's value after its address. Such a line cannot
/// write the sum, its base or its index, which are whole numbers.
fn aside(line: &str) -> bool {
    let Some((to, _)) = line.trim().strip_suffix(';').and_then(|line| line.split_once(" = ")) else {
        return false;
    };
    let kind = ["var_o", "var_f", "var_d"].iter().any(|kind| to.starts_with(kind));
    kind && to.len() > 5 && to[5..].bytes().all(|b| b.is_ascii_digit()) && line.matches(';').count() == 1
}

/// The base and index locals and the shift of the sum the lines before `at` leave in
/// `var`: `A = base; C = index; D = size; C *= D; A += C;` (or `D = shift; C <<= (D & 31);`,
/// as a loop four rows at a time writes it) then at most `T = A; A = T;`, then any lines
/// [`aside`]. The base and the index are locals or parameters.
fn summed<'a>(lines: &[&'a str], at: usize, var: &str) -> Option<(&'a str, &'a str, u32)> {
    let mut end = at;
    while end > 0 && aside(lines[end - 1]) {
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
    (locals && fits).then_some((base, index, shift))
}

/// wasm2c's C with each covered element access of that shape scaled (above).
pub(super) fn c(c: &str, held: bool) -> String {
    let lines: Vec<&str> = c.split_inclusive('\n').collect();
    let mut out = String::with_capacity(c.len());
    for (at, line) in lines.iter().enumerate() {
        let covered = if held {
            at > 0 && lines[at - 1].ends_with(&format!("{HELD}\n"))
        } else {
            line.contains(UNCHECKED)
        };
        let found = covered.then(|| {
            let after = line.find(if held { "(wasm_rt_local_memory_base, " } else { UNCHECKED })?;
            let rest = &line[after..];
            let open = rest.find("(u64)(")? + after;
            let close = line[open + 6..].find(')')? + open + 6;
            let var = &line[open + 6..close];
            let (base, index, shift) = summed(&lines, if held { at - 1 } else { at }, var)?;
            Some((open, close, var, base, index, shift))
        });
        match found.flatten() {
            Some((_, _, var, base, index, shift)) if held => {
                out += &format!(
                    "  if ((u64){base} + ((u64){index} << {shift}) != (u64)({var})) __builtin_trap();\n"
                );
                out += line;
            }
            Some((open, close, _, base, index, shift)) => {
                out += &line[..open];
                out += &format!("((u64){base} + ((u64){index} << {shift}))");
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
        // A shift past 16 bytes, a whole number written between, two statements on the line
        // between, a shift by another local: as written.
        for kept in [
            STORE.replace("var_i2 = 2u;", "var_i2 = 5u;"),
            STORE.replace("var_o1 = var_l14;", "var_i1 = var_l14;"),
            STORE.replace("var_o1 = var_l14;", "var_o1 = var_l14; var_l13 = var_i1;"),
            STORE.replace("var_i2 = 2u;", "var_i2 = var_l2;"),
            STORE.replace("<<= (var_i2 & 31)", "<<= var_i2"),
        ] {
            assert_eq!(c(&kept, false), kept);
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
