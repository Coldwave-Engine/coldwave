// What `System.Math` and `System.MathF` do that is the same number on every machine and has
// no instruction of its own in a module: each is defined to the last bit (a rounding, a
// power of two, the number next to another, a sum rounded once), so .NET keeps its own and
// Fusion compiles these in its place (`Fusion.Library.cs`, `Mathed`), held to .NET's bits by
// `tests/fusion_oracle/gaps.cs`. A script that calls none of them has none.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// `Math` and `MathF` where every machine agrees, written in what Fusion compiles.
    [FusionCompile]
    internal static class Exact
    {
#pragma warning disable CS1718 // compared with itself on purpose: what is not a number is not itself
        static int Bits(float x) => System.BitConverter.SingleToInt32Bits(x);
        static long Bits(double x) => System.BitConverter.DoubleToInt64Bits(x);
        static double Of(long bits) => System.BitConverter.Int64BitsToDouble(bits);

        /// Both of one angle, each its own routine's bits (`Musl`), on every route.
        public static (float Sin, float Cos) SinCos(float x) => (Musl.Sin(x), Musl.Cos(x));
        public static (double Sin, double Cos) SinCos(double x) => (Musl.Sin(x), Musl.Cos(x));

        /// `MathF.CopySign` and `Math.CopySign`: the size of `x` with the sign of `y`, on every
        /// route. What is not a number has the one not-a-number's sign, which is none: its own
        /// is the processor's (`0f / 0f` is below zero on x86 and not on Arm; `NumberBits`).
        public static float CopySign(float x, float y) => NumberBits.Int32BitsToSingle(NumberBits.SingleToInt32Bits(x) & int.MaxValue | NumberBits.SingleToInt32Bits(y) & int.MinValue);
        public static double CopySign(double x, double y) => NumberBits.Int64BitsToDouble(NumberBits.DoubleToInt64Bits(x) & long.MaxValue | NumberBits.DoubleToInt64Bits(y) & long.MinValue);

        /// The next number up; what is not a number and the infinity above are themselves.
        public static float BitIncrement(float x)
        {
            if (x != x || x == float.PositiveInfinity) return x;
            return x == 0f ? float.Epsilon : System.BitConverter.Int32BitsToSingle(Bits(x) + (x < 0f ? -1 : 1));
        }
        public static double BitIncrement(double x)
        {
            if (x != x || x == double.PositiveInfinity) return x;
            return x == 0.0 ? double.Epsilon : Of(Bits(x) + (x < 0.0 ? -1 : 1));
        }
        /// The next number down.
        public static float BitDecrement(float x) => -BitIncrement(-x);
        public static double BitDecrement(double x) => -BitIncrement(-x);

        /// The one farther from zero; of two as far, the one above it.
        public static float MaxMagnitude(float x, float y)
        {
            float a = System.MathF.Abs(x), b = System.MathF.Abs(y);
            return a > b || a != a ? x : a == b && Bits(x) >= 0 ? x : y;
        }
        public static double MaxMagnitude(double x, double y)
        {
            double a = System.Math.Abs(x), b = System.Math.Abs(y);
            return a > b || a != a ? x : a == b && Bits(x) >= 0 ? x : y;
        }
        /// The one nearer to zero; of two as near, the one below it.
        public static float MinMagnitude(float x, float y)
        {
            float a = System.MathF.Abs(x), b = System.MathF.Abs(y);
            return a < b || a != a ? x : a == b && Bits(x) < 0 ? x : y;
        }
        public static double MinMagnitude(double x, double y)
        {
            double a = System.Math.Abs(x), b = System.Math.Abs(y);
            return a < b || a != a ? x : a == b && Bits(x) < 0 ? x : y;
        }

        /// The power of two in a number: the least `int` for zero, the greatest for what has none.
        public static int ILogB(float x) => ILogB((double)x);
        public static int ILogB(double x)
        {
            if (x == 0.0) return int.MinValue;
            if (x - x != 0.0) return int.MaxValue;
            int power = (int)(Bits(x) >> 52 & 0x7FF);
            // One below the least whole exponent is brought up by 2^54 first.
            return power != 0 ? power - 1023 : (int)(Bits(x * 18014398509481984.0) >> 52 & 0x7FF) - 1077;
        }
        /// `x` times two to the power `n`, rounded once.
        public static float ScaleB(float x, int n) => (float)(x * Of((long)(1023 + System.Math.Clamp(n, -400, 400)) << 52));
        public static double ScaleB(double x, int n)
        {
            // In steps no larger than one power holds, the last alone rounding: down by 2^-969,
            // which leaves every digit of a number above it.
            for (int step = 0; step < 2 && n > 1023; step++) { x *= 8.98846567431158E+307; n -= 1023; }
            for (int step = 0; step < 2 && n < -1022; step++) { x *= 2.004168360008973E-292; n += 969; }
            return x * Of((long)(1023 + System.Math.Clamp(n, -1022, 1023)) << 52);
        }

        /// To a whole number by a rule (`MidpointRounding`'s number): a tie to the even one, a
        /// tie away from zero, towards zero, down, up.
        public static float Round(float x, int mode) => mode switch
        {
            0 => System.MathF.Round(x),
            1 => (float)Away(x),
            2 => System.MathF.Truncate(x),
            3 => System.MathF.Floor(x),
            _ => System.MathF.Ceiling(x),
        };
        public static double Round(double x, int mode) => mode switch
        {
            0 => System.Math.Round(x),
            1 => Away(x),
            2 => System.Math.Truncate(x),
            3 => System.Math.Floor(x),
            _ => System.Math.Ceiling(x),
        };
        static double Away(double x)
        {
            double whole = System.Math.Truncate(x);
            return System.Math.Abs(x - whole) >= 0.5 ? whole + (x < 0.0 ? -1.0 : 1.0) : whole;
        }
        /// The same to `digits` places: the number a rounding of all its digits gives, and the
        /// nearest to that there is, so `Round(2.675, 2)` is 2.67 (it is a little under 2.675).
        /// Up to nineteen places, past which .NET's own works in numbers of any length.
        public static float Round(float x, int digits, int mode)
        {
            if (!(System.MathF.Abs(x) < 8388608f)) return x;
            ulong ten = Placed(x, digits, mode, out ulong high, out ulong low);
            // Both of 24 bits: their quotient of 53 rounds to a `float` as if it were whole.
            float size = high == 0 && low < 1UL << 24 && digits < 11 ? (float)((double)low / (double)ten) : (float)Divided(high, low, ten, 38);
            return Bits(x) < 0 ? -size : size;
        }
        public static double Round(double x, int digits, int mode)
        {
            if (!(System.Math.Abs(x) < 4503599627370496.0)) return x;
            ulong ten = Placed(x, digits, mode, out ulong high, out ulong low);
            double size = high == 0 && low < 1UL << 53 ? (double)low / (double)ten : Divided(high, low, ten, 0);
            return Bits(x) < 0 ? -size : size;
        }
        // The size of a number below 2^52 times ten to the power `digits`, to a whole number:
        // its 53 bits times the power, in 128, and two bits more: a half, and anything less.
        static ulong Placed(double x, int digits, int mode, out ulong high, out ulong low)
        {
            ulong ten = 1;
            for (int at = 0; at < digits; at++) ten *= 10;
            high = 0;
            low = 0;
            if (x == 0.0) return ten;
            low = Times(Mantissa(x, out int power), ten, out high);
            high = high << 2 | low >> 62;
            low <<= 2;
            Down(ref high, ref low, -power);
            int rest = (int)(low & 3);
            low = low >> 2 | high << 62;
            high >>= 2;
            bool more = mode switch { 0 => rest == 3 || rest == 2 && (low & 1) != 0, 1 => rest > 1, 2 => false, 3 => rest != 0 && x < 0.0, _ => rest != 0 && x > 0.0 };
            if (more && ++low == 0) high++;
            return ten;
        }
        // One whole number by another, bit by bit to 64, of which the last says whether there
        // are more; less `drop` of them, so that the next rounding is of what was left.
        static double Divided(ulong high, ulong low, ulong by, int drop)
        {
            if ((high | low) == 0) return 0.0;
            ulong all = 0, left = 0;
            int after = -128;
            while (all >> 63 == 0)
            {
                bool over = left >> 63 != 0;
                left = left << 1 | high >> 63;
                high = high << 1 | low >> 63;
                low <<= 1;
                all <<= 1;
                after++;
                if (!over && left < by) continue;
                left -= by;
                all |= 1;
            }
            if ((left | high | low) != 0) all |= 1;
            if (drop > 0) all = all >> drop | ((all & (1UL << drop) - 1) != 0 ? 1UL : 0UL);
            return (double)all * Of((long)(1023 + drop - after) << 52);
        }

        /// What is left of `x` once the nearest whole times `y` is taken off it.
        public static float IEEERemainder(float x, float y)
        {
            if (x != x) return x;
            if (y != y) return y;
            float left = x % y;
            if (left != left) return left;
            if (left == 0f) return Bits(x) < 0 ? -0f : left;
            float other = left - System.MathF.Abs(y) * (x < 0f ? -1f : 1f), a = System.MathF.Abs(other), b = System.MathF.Abs(left);
            if (a != b) return a < b ? other : left;
            float times = x / y;
            return System.MathF.Abs(System.MathF.Round(times)) > System.MathF.Abs(times) ? other : left;
        }
        public static double IEEERemainder(double x, double y)
        {
            if (x != x) return x;
            if (y != y) return y;
            double left = x % y;
            if (left != left) return left;
            if (left == 0.0) return Bits(x) < 0 ? -0.0 : left;
            double other = left - System.Math.Abs(y) * (x < 0.0 ? -1.0 : 1.0), a = System.Math.Abs(other), b = System.Math.Abs(left);
            if (a != b) return a < b ? other : left;
            double times = x / y;
            return System.Math.Abs(System.Math.Round(times)) > System.Math.Abs(times) ? other : left;
        }

        /// `x * y + z`, rounded once. Of `float`s the product is a `double` exactly; the sum is
        /// made odd where it was rounded, so that rounding it again to a `float` is one rounding.
        public static float FusedMultiplyAdd(float x, float y, float z)
        {
            double product = (double)x * y, sum = product + z;
            if (sum - sum != 0.0 || (Bits(sum) & 1) != 0) return (float)sum;
            double back = sum - product, lost = product - (sum - back) + (z - back);
            if (lost != 0.0) sum = Of(Bits(sum) + ((lost > 0.0) == (sum > 0.0) ? 1 : -1));
            return (float)sum;
        }
        /// Of `double`s: the product whole, in 128 bits, the third number beside it, one sum.
        public static double FusedMultiplyAdd(double x, double y, double z)
        {
            if (x - x != 0.0 || y - y != 0.0 || x == 0.0 || y == 0.0) return x * y + z;
            if (z - z != 0.0) return z;
            if (z == 0.0) return x * y;
            ulong a = Mantissa(x, out int powerX), b = Mantissa(y, out int powerY), c = Mantissa(z, out int powerZ);
            bool below = x < 0.0 != y < 0.0, belowZ = z < 0.0;
            // The product's 106 bits and the third's 53, both from bit 125 or 124 of 128 down.
            ulong low = Times(a, b, out ulong high);
            high = high << 20 | low >> 44;
            low <<= 20;
            ulong highZ = c << 9, lowZ = 0;
            int power = powerX + powerY - 20, other = powerZ - 73;
            // The smaller moves down to the larger's place; what falls off its end is one bit there.
            if (power >= other) Down(ref highZ, ref lowZ, power - other);
            else
            {
                Down(ref high, ref low, other - power);
                power = other;
            }
            if (below == belowZ)
            {
                low += lowZ;
                high += highZ + (low < lowZ ? 1UL : 0UL);
            }
            else
            {
                if (high < highZ || high == highZ && low < lowZ)
                {
                    ulong most = highZ, least = lowZ;
                    (highZ, lowZ) = (high, low);
                    (high, low) = (most, least);
                    below = belowZ;
                }
                ulong borrow = low < lowZ ? 1UL : 0UL;
                low -= lowZ;
                high -= highZ + borrow;
            }
            if (high == 0 && low == 0) return 0.0;
            // Up to the top bit; then the top 64 with whether anything is under them.
            if (high == 0) { high = low; low = 0; power -= 64; }
            while (high >> 63 == 0)
            {
                high = high << 1 | low >> 63;
                low <<= 1;
                power--;
            }
            if (low != 0) high |= 1;
            // The number is `high` times two to the power `power + 64`: its first bit's own power is this.
            int first = power + 127;
            if (first > 1023) return below ? double.NegativeInfinity : double.PositiveInfinity;
            // How many bits go: eleven, and one more for each power below the least whole one.
            int cut = first < -1022 ? 11 - 1022 - first : 11;
            ulong kept = cut > 63 ? 0 : high >> cut, half = cut > 64 ? 0 : 1UL << cut - 1, rest = cut > 63 ? high : high & (1UL << cut) - 1;
            if (half != 0 && (rest > half || rest == half && (kept & 1) != 0)) kept++;
            long bits = (long)kept + (first < -1022 ? 0 : (long)(first + 1022) << 52);
            return Of(below ? bits | long.MinValue : bits);
        }
        // A number's 53 bits, the first of them set, and the power of two of the last.
        static ulong Mantissa(double x, out int power)
        {
            power = (int)(Bits(x) >> 52 & 0x7FF);
            if (power == 0)
            {
                x *= 18014398509481984.0;
                power = (int)(Bits(x) >> 52 & 0x7FF) - 54;
            }
            power -= 1075;
            return (ulong)Bits(x) & 0xFFFFFFFFFFFFFUL | 0x10000000000000UL;
        }
        // Two whole numbers' product, in 128 bits.
        static ulong Times(ulong a, ulong b, out ulong high)
        {
            ulong low = (a & 0xFFFFFFFF) * (b & 0xFFFFFFFF), one = (a >> 32) * (b & 0xFFFFFFFF), two = (a & 0xFFFFFFFF) * (b >> 32);
            ulong middle = (low >> 32) + (one & 0xFFFFFFFF) + (two & 0xFFFFFFFF);
            high = (a >> 32) * (b >> 32) + (one >> 32) + (two >> 32) + (middle >> 32);
            return middle << 32 | low & 0xFFFFFFFF;
        }
        // 128 bits moved down; whether any that fell off was set is the last one.
        static void Down(ref ulong high, ref ulong low, int by)
        {
            if (by <= 0) return;
            bool lost;
            if (by > 127) { lost = (high | low) != 0; high = 0; low = 0; }
            else if (by > 63)
            {
                lost = low != 0 || (high & (1UL << by - 64) - 1) != 0;
                low = high >> by - 64;
                high = 0;
            }
            else
            {
                lost = (low & (1UL << by) - 1) != 0;
                low = low >> by | high << 64 - by;
                high >>= by;
            }
            if (lost) low |= 1;
        }
#pragma warning restore CS1718
    }
}
