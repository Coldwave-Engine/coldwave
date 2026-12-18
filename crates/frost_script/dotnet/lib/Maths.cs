// The engine's maths for C#, in two parts.
//
// The first is what every machine computes to the last bit: each is a few comparisons
// and one or two of `+ - * /`, written out here in what Fusion compiles, so it is the same number under
// .NET, in a browser and on every chip. `Min`, `Max`, `Clamp`, `Sign` and `Lerp` are
// Luau's `math.min`, `max`, `clamp`, `sign` and `lerp` operation for operation, `Remap`
// its `math.map`, `Radians` and `Degrees` its `math.rad` and `deg`.
//
// The second, at the end, is what no two systems compute alike when left to them
// (measured: the system's sine differs in the last digit between two systems on one
// chip): the sixteen of a `double` from `Sin` to `Cbrt`, each the very bits a Luau script
// gets from its `math` (`src/math.rs`). Eight are musl's routines in C# (`Musl.cs`: `Sin`,
// `Cos`, `Tan`, `Atan`, `Atan2`, `Exp`, `Log`, `Pow`), the same lines under .NET and in a
// `[FusionCompile]` class's module, where the system's `Math.Sin` is pointed too. The other
// eight, marked `[Engine]`, the engine carries out itself with the routines it gives Luau:
// a call each into the engine (`Fusion.Engine.cs`). Of a `float` they are
// `(float)Maths.Sin(x)`: the `float` is a `double` exactly, and one rounding back is the
// same everywhere.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote: a script
// calls `Maths.Clamp(x, 0f, 1f)` with `using Coldwave;` and nothing else.
namespace Coldwave
{
    /// Maths that is the same number on every machine.
    [FusionCompile]
    public static class Maths
    {
        /// The smaller of two. When one is not a number, the first.
        public static float Min(float a, float b) => b < a ? b : a;
        /// The smaller of two. When one is not a number, the first.
        public static double Min(double a, double b) => b < a ? b : a;
        /// The smaller of two.
        public static int Min(int a, int b) => b < a ? b : a;

        /// The larger of two. When one is not a number, the first.
        public static float Max(float a, float b) => b > a ? b : a;
        /// The larger of two. When one is not a number, the first.
        public static double Max(double a, double b) => b > a ? b : a;
        /// The larger of two.
        public static int Max(int a, int b) => b > a ? b : a;

        /// `x`, or `low` when it is under it, or `high` when it is over it.
        public static float Clamp(float x, float low, float high)
        {
            float held = x < low ? low : x;
            return held > high ? high : held;
        }
        /// `x`, or `low` when it is under it, or `high` when it is over it.
        public static double Clamp(double x, double low, double high)
        {
            double held = x < low ? low : x;
            return held > high ? high : held;
        }
        /// `x`, or `low` when it is under it, or `high` when it is over it.
        public static int Clamp(int x, int low, int high)
        {
            int held = x < low ? low : x;
            return held > high ? high : held;
        }

        /// 1 for more than nothing, -1 for less, 0 for nothing and for what is not a number.
        public static float Sign(float x) => x > 0f ? 1f : x < 0f ? -1f : 0f;
        /// 1 for more than nothing, -1 for less, 0 for nothing and for what is not a number.
        public static double Sign(double x) => x > 0.0 ? 1.0 : x < 0.0 ? -1.0 : 0.0;
        /// 1 for more than nothing, -1 for less, 0 for nothing.
        public static int Sign(int x) => x > 0 ? 1 : x < 0 ? -1 : 0;

        /// From `a` to `b` by `t`: `a` at 0, `b` at 1, and on past either end.
        public static float Lerp(float a, float b, float t) => t == 1f ? b : a + (b - a) * t;
        /// From `a` to `b` by `t`: `a` at 0, `b` at 1, and on past either end.
        public static double Lerp(double a, double b, double t) => t == 1.0 ? b : a + (b - a) * t;

        /// 0 up to `from`, 1 from `to` on, and between them a curve that starts and ends level.
        public static float Smooth(float from, float to, float x)
        {
            float t = Clamp((x - from) / (to - from), 0f, 1f);
            return t * t * (3f - 2f * t);
        }
        /// 0 up to `from`, 1 from `to` on, and between them a curve that starts and ends level.
        public static double Smooth(double from, double to, double x)
        {
            double t = Clamp((x - from) / (to - from), 0.0, 1.0);
            return t * t * (3.0 - 2.0 * t);
        }

        /// Where `x` of `fromLow..fromHigh` is in `toLow..toHigh`, and on past either end.
        public static float Remap(float x, float fromLow, float fromHigh, float toLow, float toHigh)
            => toLow + (x - fromLow) * (toHigh - toLow) / (fromHigh - fromLow);
        /// Where `x` of `fromLow..fromHigh` is in `toLow..toHigh`, and on past either end.
        public static double Remap(double x, double fromLow, double fromHigh, double toLow, double toHigh)
            => toLow + (x - fromLow) * (toHigh - toLow) / (fromHigh - fromLow);

        /// An angle in degrees, as radians.
        public static float Radians(float degrees) => degrees * (float)(3.141592653589793 / 180.0);
        /// An angle in degrees, as radians.
        public static double Radians(double degrees) => degrees * (3.141592653589793 / 180.0);
        /// An angle in radians, as degrees.
        public static float Degrees(float radians) => radians * (float)(180.0 / 3.141592653589793);
        /// An angle in radians, as degrees: divided, as Luau divides, which is not the
        /// same number as multiplied by the other way round for one angle in a few.
        public static double Degrees(double radians) => radians / (3.141592653589793 / 180.0);

        /// The sine of an angle in radians. The same on every machine, Luau's bits.
        public static double Sin(double radians) => Musl.Sin(radians);
        /// The cosine of an angle in radians. The same on every machine, Luau's bits.
        public static double Cos(double radians) => Musl.Cos(radians);
        /// The tangent of an angle in radians. The same on every machine, Luau's bits.
        public static double Tan(double radians) => Musl.Tan(radians);
        /// The angle in radians whose sine is `x`. The same on every machine, Luau's bits, a call each.
        [Engine] public static unsafe double Asin(double x) => EngineRoutines.Asin(x);
        /// The angle in radians whose cosine is `x`. The same on every machine, Luau's bits, a call each.
        [Engine] public static unsafe double Acos(double x) => EngineRoutines.Acos(x);
        /// The angle in radians whose tangent is `x`. The same on every machine, Luau's bits.
        public static double Atan(double x) => Musl.Atan(x);
        /// The angle in radians from the x axis to the point (`x`, `y`): Luau's `math.atan2(y, x)`.
        /// The same on every machine, Luau's bits.
        public static double Atan2(double y, double x) => Musl.Atan2(y, x);
        /// The hyperbolic sine of `x`. The same on every machine, Luau's bits, a call each.
        [Engine] public static unsafe double Sinh(double x) => EngineRoutines.Sinh(x);
        /// The hyperbolic cosine of `x`. The same on every machine, Luau's bits, a call each.
        [Engine] public static unsafe double Cosh(double x) => EngineRoutines.Cosh(x);
        /// The hyperbolic tangent of `x`. The same on every machine, Luau's bits, a call each.
        [Engine] public static unsafe double Tanh(double x) => EngineRoutines.Tanh(x);
        /// e to the power `x`. The same on every machine, Luau's bits.
        public static double Exp(double x) => Musl.Exp(x);
        /// The natural logarithm of `x`. The same on every machine, Luau's bits.
        public static double Log(double x) => Musl.Log(x);
        /// The logarithm of `x` to the base 2: Luau's `math.log(x, 2)`.
        /// The same on every machine, Luau's bits, a call each.
        [Engine] public static unsafe double Log2(double x) => EngineRoutines.Log2(x);
        /// The logarithm of `x` to the base 10. The same on every machine, Luau's bits, a call each.
        [Engine] public static unsafe double Log10(double x) => EngineRoutines.Log10(x);
        /// `x` to the power `y`. The same on every machine, Luau's bits.
        public static double Pow(double x, double y) => Musl.Pow(x, y);
        /// The cube root of `x`. The same on every machine, a call each (Luau has none).
        [Engine] public static unsafe double Cbrt(double x) => EngineRoutines.Cbrt(x);
    }
}
