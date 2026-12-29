//! Mathematics that gives the same bits on every machine.
//!
//! Luau's `math.sin` and its kin call the C library of the machine they run on, and C
//! libraries do not agree in the last digit: measured, macOS on arm64 and the browser
//! build differ in thousands of results of every one of them (`fixtures/math`). A game
//! that turns or aims with them would replay differently from machine to machine. So
//! the sandbox replaces each with one implementation in Rust, the `libm` crate, which is
//! plain arithmetic and so the same everywhere. What Luau computes exactly already
//! (`sqrt`, `floor`, `fmod`, `abs` and the like) is left alone.
//!
//! Two things cannot be replaced from outside the interpreter, and are replaced by a
//! way around: the compiler turns a call of a function it knows into an instruction
//! that never looks the function up, so those are named to it as not built in
//! ([`REPLACED`]); and the `^` operator calls the C library's `pow` itself, for which
//! scripts have `math.pow`.

use mlua::chunk::Compiler;
use mlua::{Lua, Result, Table, Value, Vector};

/// The functions of `math` this file replaces, as the compiler is told of them.
pub(crate) const REPLACED: [&str; 14] = [
    "math.sin",
    "math.cos",
    "math.tan",
    "math.asin",
    "math.acos",
    "math.atan",
    "math.atan2",
    "math.sinh",
    "math.cosh",
    "math.tanh",
    "math.exp",
    "math.log",
    "math.log10",
    "math.pow",
];

/// A function of one number.
type OneNumber = fn(f64) -> f64;

/// The logarithm of `x`: natural, or to `base`, as Luau's `math.log` has it.
fn log(x: f64, base: Option<f64>) -> f64 {
    match base {
        None => libm::log(x),
        Some(2.0) => libm::log2(x),
        Some(10.0) => libm::log10(x),
        Some(base) => libm::log(x) / libm::log(base),
    }
}

/// The angle from `a` to `b` in radians: with an `axis`, below 0 where they turn against it.
fn between(a: Vector, b: Vector, axis: Option<Vector>) -> f64 {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let [a, b] = [a, b].map(|v| [v.x(), v.y(), v.z()]);
    let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let angle = libm::atan2(f64::from(dot(cross, cross).sqrt()), f64::from(dot(a, b)));
    match axis {
        Some(axis) if dot(cross, [axis.x(), axis.y(), axis.z()]) < 0.0 => -angle,
        _ => angle,
    }
}

/// A number as a 32-bit word, the way Luau's own `bit32` takes one (`luai_num2unsigned`:
/// truncated to a whole number, then its low 32 bits).
fn word(x: f64) -> u32 {
    x as i64 as u32
}

/// One draw as `math.random(first?, second?)` gives it.
pub(crate) fn drawn(rng: &mut frost_core::Rng, first: Option<f64>, second: Option<f64>) -> Result<f64> {
    let (low, high) = match (first, second) {
        (None, _) => return Ok(f64::from(rng.next_f32())),
        (Some(high), None) => (1.0, high),
        (Some(low), Some(high)) => (low, high),
    };
    let span = high - low + 1.0;
    if low.fract() != 0.0 || high.fract() != 0.0 || !(1.0..=f64::from(u32::MAX)).contains(&span) {
        return Err(mlua::Error::runtime(
            "math.random(m, n) needs whole numbers with m <= n. Call math.random() for a number from 0 to 1.",
        ));
    }
    Ok(low + f64::from(rng.below(span as u32)))
}

/// Puts the portable functions into `math` and tells the compiler they are not Luau's,
/// and adds the two whole-number helpers Luau lacks: `bit32.mul`, the product of two
/// 32-bit words that wraps (a plain `a * b` of two words passes 2^53, where a double
/// keeps no low bits, so hashes and seeded generators ported from C, C# or JavaScript
/// come out wrong without a sign), and `math.roundeven`, the nearest whole number with
/// halves to the even one (what C#'s `Math.Round` and IEEE's default rounding do;
/// `math.round` takes halves away from zero). Both are exact, so the same everywhere.
pub(crate) fn install(lua: &Lua, globals: &Table) -> Result<()> {
    let bit32: Table = globals.raw_get("bit32")?;
    bit32.raw_set(
        "mul",
        lua.create_function(|_, (a, b): (f64, f64)| Ok(f64::from(word(a).wrapping_mul(word(b)))))?,
    )?;
    let math: Table = globals.raw_get("math")?;
    let one: [(&str, OneNumber); 11] = [
        ("sin", libm::sin),
        ("cos", libm::cos),
        ("tan", libm::tan),
        ("asin", libm::asin),
        ("acos", libm::acos),
        ("atan", libm::atan),
        ("sinh", libm::sinh),
        ("cosh", libm::cosh),
        ("tanh", libm::tanh),
        ("exp", libm::exp),
        ("log10", libm::log10),
    ];
    for (name, function) in one {
        math.raw_set(name, lua.create_function(move |_, x: f64| Ok(function(x)))?)?;
    }
    math.raw_set("atan2", lua.create_function(|_, (y, x): (f64, f64)| Ok(libm::atan2(y, x)))?)?;
    math.raw_set("pow", lua.create_function(|_, (x, y): (f64, f64)| Ok(libm::pow(x, y)))?)?;
    math.raw_set("log", lua.create_function(|_, (x, base): (f64, Option<f64>)| Ok(log(x, base)))?)?;
    // Luau's `vector.angle`, which asks the C library for its arc tangent too.
    let vector: Table = globals.raw_get("vector")?;
    let angle = |_: &Lua, (a, b, axis): (Vector, Vector, Option<Vector>)| Ok(between(a, b, axis));
    vector.raw_set("angle", lua.create_function(angle)?)?;
    math.raw_set("roundeven", lua.create_function(|_, x: f64| Ok(x.round_ties_even()))?)?;
    Ok(())
}

/// How every script is compiled, in a tool and in a shipped game alike: what a test
/// ran is what a player runs. Only an attached debugger compiles otherwise (with the
/// names of locals), and only for as long as it is attached. Read from the machine's
/// globals as they stand (the table the sandbox made read-only), so call it once they
/// are all there.
///
/// A script's environment is safe ([`safe`]): Luau then uses what a global was when the
/// script was loaded (`get`, `math.floor`) without looking it up again, which is right
/// because the globals and Luau's libraries are read-only. Two things follow.
///
/// - A safe environment also lets Luau run a function it knows (`math.floor`, `type`,
///   `select`) with no call. The step budget counts calls, and a recorded game is held
///   to its count (`work`), so every function there is, [`REPLACED`] among them, is
///   named to the compiler as not built in: each is called and counted as it was.
/// - What a global table holds is only kept from the load when it cannot change: a
///   read-only table of nothing but functions and plain values, with no metatable. Any other (`tuning`,
///   whose values are read through a metatable) is named as mutable and read each time.
pub(crate) fn compiler(globals: &Table) -> Result<Compiler> {
    let mut called: Vec<String> = REPLACED.iter().map(|name| (*name).to_owned()).collect();
    let mut mutable = Vec::new();
    for pair in globals.pairs::<String, Value>() {
        let (name, value) = pair?;
        match value {
            Value::Function(_) => called.push(name),
            Value::Table(library) => {
                let mut fixed = library.is_readonly() && library.metatable().is_none();
                for member in library.pairs::<Value, Value>() {
                    match member? {
                        (Value::String(member), Value::Function(_)) => {
                            called.push(format!("{name}.{}", member.to_str()?));
                        }
                        // A number (`math.pi`), a text or a truth in a read-only table
                        // is as fixed as a function there.
                        (_, Value::Boolean(_) | Value::Integer(_) | Value::Number(_) | Value::String(_)) => {}
                        _ => fixed = false,
                    }
                }
                if !fixed {
                    mutable.push(name);
                }
            }
            Value::Nil | Value::Boolean(_) | Value::Integer(_) | Value::Number(_) | Value::String(_) => {}
            _ => mutable.push(name),
        }
    }
    Ok(Compiler::new().set_disabled_builtins(called).set_mutable_globals(mutable))
}

/// Makes a script's or a library's environment safe, in Luau's word: see [`compiler`].
/// Luau takes it back by itself for a script that reaches for its environment
/// (`getfenv`, `setfenv`).
pub(crate) fn safe(environment: &Table) {
    environment.set_safeenv(true);
}
