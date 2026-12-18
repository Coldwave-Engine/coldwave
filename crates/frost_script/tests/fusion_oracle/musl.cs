// musl's maths in C# (`dotnet/lib/Musl.cs`; docs/fusion-native.md, "Maths in the module")
// against the engine's own (`musl.rs`): each method folds the bits of 256 answers into one
// number, which .NET, Fusion's module and the `libm` crate must each give. `Number` is
// written again in Rust there, line for line. `RunMusl.cs` is .NET's side.
using System;
using Coldwave;

public static class Musls
{
    // SplitMix64, in a `long` that wraps.
    static long Mix(long z)
    {
        z += -7046029254386353131L;
        z = (z ^ ((z >> 30) & 0x3FFFFFFFFL)) * -4658895280553007687L;
        z = (z ^ ((z >> 27) & 0x1FFFFFFFFFL)) * -7723592293110705685L;
        return z ^ ((z >> 31) & 0x1FFFFFFFFL);
    }

    // The high words the routines turn on, each met with three low words and both signs.
    static long Edge(int at) => at switch
    {
        0 => 0x3fe921fb, 1 => 0x3e500000, 2 => 0x3e46a09e, 3 => 0x3e400000, 4 => 0x4002d97c, 5 => 0x400f6a7a,
        6 => 0x4012d97c, 7 => 0x4015fdbc, 8 => 0x401921fb, 9 => 0x401c463b, 10 => 0x413921fb, 11 => 0x4086232b,
        12 => 0x3fd62e42, 13 => 0x3ff0a2b2, 14 => 0x3e300000, 15 => 0x44100000, 16 => 0x3fdc0000, 17 => 0x3ff30000,
        18 => 0x3fe60000, 19 => 0x40038000, 20 => 0x41e00000, 21 => 0x43f00000, 22 => 0x43400000, 23 => 0x3fefffff,
        24 => 0x3ff00000, 25 => 0x40900000, 26 => 0x4090cc00, 27 => 0x7fefffff, 28 => 0x000fffff, 29 => 0x00100000,
        30 => 0x7ff00000, 31 => 0x3fe00000, 32 => 0x40000000, 33 => 0x3ff80000, 34 => 0x40862e42, 35 => 0x40874910,
        36 => 0x40080000, 37 => 0x3ff921fb, 38 => 0x400921fb, _ => 0,
    };

    // The number for `at` of a family: 0 the edges, 1 about a turn, 2 up to a million, 3 any
    // 64 bits, 4 beside a multiple of half of pi, 5 what an exponential takes, 6 any above
    // nothing, 7 beside 1, 8 small wholes and halves.
    public static double Number(int family, int at)
    {
        long r = Mix((long)at * 16 + family);
        double u = (double)(r & 0x1FFFFFFFFFFFFFL) / 9007199254740992.0;
        if (family == 0)
        {
            long low = (at / 40) % 3 == 0 ? 0 : (at / 40) % 3 == 1 ? 0xFFFFFFFFL : 0x54442D18L;
            long sign = (at / 120) % 2 == 0 ? 0 : long.MinValue;
            return BitConverter.Int64BitsToDouble((Edge(at % 40) << 32) | low | sign);
        }
        if (family == 1) return (u - 0.5) * 8.0;
        if (family == 2) return (u - 0.5) * 2.0e6;
        if (family == 3) return BitConverter.Int64BitsToDouble(r);
        if (family == 4)
        {
            double near = (double)(r >> 56) * 1.5707963267948966;
            return BitConverter.Int64BitsToDouble(BitConverter.DoubleToInt64Bits(near) + ((r >> 40) & 15) - 8);
        }
        if (family == 5) return (u - 0.5) * 1500.0;
        if (family == 6) return BitConverter.Int64BitsToDouble(r & long.MaxValue);
        if (family == 7) return 1.0 + (u - 0.5) * 1.0e-5;
        return (double)(r >> 58) * 0.5;
    }

    // One more answer folded in: its bits, any not-a-number's the one.
    static long Fold(long sum, double answer) => (sum ^ BitConverter.DoubleToInt64Bits(answer)) * 1099511628211L;

    public static long Sin(int family, int block)
    {
        long sum = 1469598103934665603L;
        for (int i = 0; i < 256; i++) sum = Fold(sum, Maths.Sin(Number(family, block * 256 + i)));
        return sum;
    }

    public static long Cos(int family, int block)
    {
        long sum = 1469598103934665603L;
        for (int i = 0; i < 256; i++) sum = Fold(sum, Maths.Cos(Number(family, block * 256 + i)));
        return sum;
    }

    public static long Tan(int family, int block)
    {
        long sum = 1469598103934665603L;
        for (int i = 0; i < 256; i++) sum = Fold(sum, Maths.Tan(Number(family, block * 256 + i)));
        return sum;
    }

    public static long Atan(int family, int block)
    {
        long sum = 1469598103934665603L;
        for (int i = 0; i < 256; i++) sum = Fold(sum, Maths.Atan(Number(family, block * 256 + i)));
        return sum;
    }

    public static long Exp(int family, int block)
    {
        long sum = 1469598103934665603L;
        for (int i = 0; i < 256; i++) sum = Fold(sum, Maths.Exp(Number(family, block * 256 + i)));
        return sum;
    }

    public static long Log(int family, int block)
    {
        long sum = 1469598103934665603L;
        for (int i = 0; i < 256; i++) sum = Fold(sum, Maths.Log(Number(family, block * 256 + i)));
        return sum;
    }

    // Two numbers: the family's, and the family three on's (so every pair of kinds is met).
    public static long Atan2(int family, int block)
    {
        long sum = 1469598103934665603L;
        for (int i = 0; i < 256; i++) sum = Fold(sum, Maths.Atan2(Number(family, block * 256 + i), Number((family + 3) % 9, block * 256 + i)));
        return sum;
    }

    public static long Pow(int family, int block)
    {
        long sum = 1469598103934665603L;
        for (int i = 0; i < 256; i++) sum = Fold(sum, Maths.Pow(Number(family, block * 256 + i), Number((family + 3) % 9, block * 256 + i)));
        return sum;
    }

    // Named out of their order, what a routine is given is still worked out in the order written.
    public static long Named(int family, int block)
    {
        long sum = 1469598103934665603L;
        int at = block * 256;
        for (int i = 0; i < 128; i++) sum = Fold(sum, Maths.Pow(y: Number(8, at++), x: Number(family, at++)));
        return sum;
    }

    // The system's own names, which the engine points at the same routines.
    public static long Pointed(int family, int block)
    {
        long sum = 1469598103934665603L;
        for (int i = 0; i < 256; i++)
        {
            double x = Number(family, block * 256 + i), y = Number((family + 3) % 9, block * 256 + i);
            sum = Fold(sum, Math.Sin(x));
            sum = Fold(sum, Math.Cos(x));
            sum = Fold(sum, Math.Tan(x));
            sum = Fold(sum, Math.Atan(x));
            sum = Fold(sum, Math.Atan2(x, y));
            sum = Fold(sum, Math.Exp(x));
            sum = Fold(sum, Math.Log(x));
            sum = Fold(sum, Math.Pow(x, y));
        }
        return sum;
    }

    // And of a `float`: the `double`'s, rounded once.
    public static long Single(int family, int block)
    {
        long sum = 1469598103934665603L;
        for (int i = 0; i < 256; i++)
        {
            float x = (float)Number(family, block * 256 + i), y = (float)Number((family + 3) % 9, block * 256 + i);
            sum = Fold(sum, MathF.Sin(x));
            sum = Fold(sum, MathF.Cos(x));
            sum = Fold(sum, MathF.Tan(x));
            sum = Fold(sum, MathF.Atan(x));
            sum = Fold(sum, MathF.Atan2(x, y));
            sum = Fold(sum, MathF.Exp(x));
            sum = Fold(sum, MathF.Log(x));
            sum = Fold(sum, MathF.Pow(x, y));
        }
        return sum;
    }
}
