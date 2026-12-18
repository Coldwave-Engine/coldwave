//! The engine's own maths, asked for by number.

/// The engine's own maths by their place among the routines C# is handed (`dotnet.rs`,
/// `dotnet/lib/Maths.cs`): `Sin` to `Cbrt`, the same bits on every machine. What a web
/// page's .NET and a Fusion module ask for by number.
pub(crate) fn maths(which: i32, x: f64, y: f64) -> f64 {
    match which {
        0 => libm::sin(x),
        1 => libm::cos(x),
        2 => libm::tan(x),
        3 => libm::asin(x),
        4 => libm::acos(x),
        5 => libm::atan(x),
        6 => libm::atan2(x, y),
        7 => libm::sinh(x),
        8 => libm::cosh(x),
        9 => libm::tanh(x),
        10 => libm::exp(x),
        11 => libm::log(x),
        12 => libm::log2(x),
        13 => libm::log10(x),
        14 => libm::pow(x, y),
        15 => libm::cbrt(x),
        _ => f64::NAN,
    }
}
