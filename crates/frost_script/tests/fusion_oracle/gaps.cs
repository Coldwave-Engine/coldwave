// What a whole action game asked for and Fusion had not, against .NET (docs/fusion-native.md,
// "The maths of .NET", "Patterns", "Text"): the maths every machine agrees on (`lib/Exact.cs`),
// a pattern of any value, and a number laid out by `0`, `#` and `,`. `RunGaps.cs` is .NET's
// side, `flow.mjs` node's; each method gives a whole number.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Gaps
{
    static ulong Next(ulong x)
    {
        x ^= x << 13;
        x ^= x >> 7;
        return x ^ x << 17;
    }

    // Any 64 bits, a number near a whole one or a half, one near a power of ten's digits, the
    // smallest there are, and what has no size.
    static double Made(ulong x)
    {
        double small = (double)(long)(x >> 8 & 0xFFFFF) - 524288.0;
        return (x & 7) switch
        {
            0 => BitConverter.Int64BitsToDouble((long)x),
            1 => small * 0.5,
            2 => small / 1000.0,
            3 => (small + 0.5) * 0.0009765625,
            4 => BitConverter.Int64BitsToDouble((long)(x >> 14)) * (small < 0.0 ? -1.0 : 1.0),
            5 => (x >> 40 & 7) switch { 0 => 0.0, 1 => -0.0, 2 => double.PositiveInfinity, 3 => double.NegativeInfinity, 4 => double.NaN, 5 => double.MaxValue, 6 => 1.0, _ => -1.0 },
            6 => small * 1e10 + (x >> 40 & 0xFFFF) / 65536.0,
            _ => 1.0 + small * 2.220446049250313E-16,
        };
    }
    static float Single(ulong x) => (x & 7) == 0 ? BitConverter.Int32BitsToSingle((int)(x >> 20)) : (x & 7) == 4 ? BitConverter.Int32BitsToSingle((int)(x >> 43)) : (float)Made(x);

    static ulong Fold(ulong hash, double x) => (hash ^ (x != x ? 0x7FF8000000000000UL : (ulong)BitConverter.DoubleToInt64Bits(x))) * 1099511628211UL;
    static ulong Fold(ulong hash, float x) => (hash ^ (x != x ? 0x7FC00000UL : (ulong)(uint)BitConverter.SingleToInt32Bits(x))) * 1099511628211UL;

    // 256 numbers, or pairs, or threes, of one seed through one of them.
    public static ulong Doubles(int which, int seed)
    {
        ulong hash = 14695981039346656037UL, s = (ulong)seed * 0x9E3779B97F4A7C15UL + 1;
        for (int at = 0; at < 256; at++)
        {
            double x = Made(s = Next(s)), y = Made(s = Next(s)), z = Made(s = Next(s));
            // Half the time the third is close to the product of the first two, or its like.
            if ((s & 256) != 0) z = -(x * y) * ((s & 512) != 0 ? 1.0 : 1.0000000000000002);
            double got = which switch
            {
                0 => Math.CopySign(x, y),
                1 => Math.BitIncrement(x),
                2 => Math.BitDecrement(x),
                3 => Math.MaxMagnitude(x, (s & 1) == 0 ? y : -x),
                4 => Math.MinMagnitude(x, (s & 1) == 0 ? y : -x),
                5 => Math.ILogB(x),
                6 => Math.ScaleB(x, (int)(s >> 20) % 2200),
                7 => Math.Round(x, MidpointRounding.AwayFromZero),
                8 => Math.Round(x, MidpointRounding.ToZero) + Math.Round(x, MidpointRounding.ToNegativeInfinity) * 3.0 + Math.Round(x, MidpointRounding.ToPositiveInfinity) * 7.0,
                9 => Math.Round(x, (int)(s >> 20 & 31) % 20),
                10 => Math.Round(x, (int)(s >> 20 & 7), MidpointRounding.AwayFromZero),
                11 => Math.IEEERemainder(x, (s & 1) == 0 ? y : 3.0),
                12 => Math.FusedMultiplyAdd(x, y, z),
                13 => double.CopySign(x, y) + double.Max(x, y) * double.Min(1.0, y) + double.Abs(y),
                14 => Math.Round(x, MidpointRounding.ToEven) + Math.Round(x, 3, MidpointRounding.ToZero) + Math.Round(x, 1, MidpointRounding.ToPositiveInfinity) * 3.0 + Math.Round(y, 2, MidpointRounding.ToNegativeInfinity),
                _ => Both(x),
            };
            hash = Fold(hash, got);
        }
        return hash;
    }
    static double Both(double x)
    {
        (double sine, double cosine) = Math.SinCos(x);
        return sine * 3.0 + cosine;
    }

    public static ulong Singles(int which, int seed)
    {
        ulong hash = 14695981039346656037UL, s = (ulong)seed * 0x9E3779B97F4A7C15UL + 1;
        for (int at = 0; at < 256; at++)
        {
            float x = Single(s = Next(s)), y = Single(s = Next(s)), z = Single(s = Next(s));
            if ((s & 256) != 0) z = -(x * y) * ((s & 512) != 0 ? 1f : 1.0000001f);
            float got = which switch
            {
                0 => MathF.CopySign(x, y),
                1 => MathF.BitIncrement(x),
                2 => MathF.BitDecrement(x),
                3 => MathF.MaxMagnitude(x, (s & 1) == 0 ? y : -x),
                4 => MathF.MinMagnitude(x, (s & 1) == 0 ? y : -x),
                5 => MathF.ILogB(x),
                6 => MathF.ScaleB(x, (int)(s >> 20) % 400),
                7 => MathF.Round(x, MidpointRounding.AwayFromZero),
                8 => MathF.Round(x, MidpointRounding.ToZero) + MathF.Round(x, MidpointRounding.ToNegativeInfinity) * 3f + MathF.Round(x, MidpointRounding.ToPositiveInfinity) * 7f,
                9 => MathF.Round(x, (int)(s >> 20 & 31) % 20),
                10 => MathF.Round(x, (int)(s >> 20 & 3), MidpointRounding.AwayFromZero),
                11 => MathF.IEEERemainder(x, (s & 1) == 0 ? y : 3f),
                12 => MathF.FusedMultiplyAdd(x, y, z),
                13 => float.CopySign(x, y) + float.Max(x, y) * float.Min(1f, y) + float.Abs(y) + float.Clamp(x, -2f, 2f),
                14 => MathF.Round(x, MidpointRounding.ToEven) + MathF.Round(x, 3, MidpointRounding.ToZero) + MathF.Round(x, 1, MidpointRounding.ToPositiveInfinity) * 3f + MathF.Round(y, 2, MidpointRounding.ToNegativeInfinity),
                _ => Both(x),
            };
            hash = Fold(hash, got);
        }
        return hash;
    }
    static float Both(float x)
    {
        var (sine, cosine) = MathF.SinCos(x);
        return sine * 3f + cosine;
    }

    public static int Whole(int a, int b) => int.Max(a, b) * 100 + int.Min(a, b) * 10 + int.Clamp(a, -1, b < 0 ? 1 : b) + int.Abs(a);

    // Less than no places stop the step there.
    public static int Places(int digits) => (int)(Math.Round(1.23456789, digits) * 1e9); // stop: places
    public static int Places32(int digits) => (int)(MathF.Round(1.23456789f, digits, MidpointRounding.AwayFromZero) * 1e6f); // stop: places32

    // ---- Patterns. What is tested is asked for once, however many parts the pattern has.
    static int asked;
    static int Ask(int n) { asked++; return n * 7 % 11 - 3; }
    static string Word(int n) => n < 0 ? null! : n == 0 ? "" : n % 3 == 0 ? "ember" : "w" + n;
    static float? Maybe(int n) => n % 4 == 0 ? null : n * 0.5f - 3f;
    static Crate Box(int n) => n < 0 ? null! : new Crate(n, n % 2 == 0 ? null : new Crate(n * 2, null));
    static (int Row, string Name) Pair(int n) => (n % 5, Word(n));
    static Side Turn(int n) => (Side)(n % 3);
    static Spot Stand(int n) => new Spot { X = n * 0.5f, On = Turn(n + 1), Under = (n, n * 2) };

    public static int Named(int n)
    {
        asked = 0;
        int sum = 0;
        if (Ask(n) is >= 0 and int c) sum += c * 10;
        if (Ask(n + 1) is int d and < 4 and not 2) sum += d * 100;
        if (Ask(n + 2) is < 0 or > 5) sum += 1000;
        if (Ask(n + 3) is var e && e > 1) sum += e * 10000;
        if (!(Ask(n + 4) is > 2 and var f)) f = -1;
        return sum + f * 100000 + asked * 7;
    }

    public static int Texts(int n)
    {
        int sum = 0;
        if (Word(n) is { Length: > 2 } word) sum += word.Length;
        if (Word(n) is "ember" or "w1") sum += 10;
        if (Word(n) is string some and not "") sum += some[0];
        if (Word(n) is { Length: var long_ and >= 2 }) sum += long_ * 1000;
        if (Word(n) is null) sum += 5;
        return sum;
    }

    public static int Nullables(int n)
    {
        int sum = 0;
        if (Maybe(n) is > 1f and float x) sum += (int)(x * 2f);
        if (Maybe(n) is not null and < 0f) sum += 100;
        if (Maybe(n) is { } y and not 0.5f) sum += (int)(y * 200f);
        return sum + (Maybe(n + 1) is null or 1f ? 100000 : 0);
    }

    public static int Objects(int n)
    {
        int sum = 0;
        if (Box(n) is { Weight: > 3 and var weight, Within: null }) sum += weight;
        if (Box(n) is { Within: { Weight: > 9 } inner }) sum += inner.Weight * 100;
        if (Box(n) is { Within.Weight: 6, Twice: 6 }) sum += 7;
        if (Box(n) is not { Weight: >= 2 }) sum += 10000;
        return sum;
    }

    public static int Structs(int n)
    {
        int sum = 0;
        if (Pair(n) is (> 1 and var row, { Length: 5 } name)) sum += row * 10 + name.Length;
        if (Pair(n) is (0, _)) sum += 1000;
        if (Stand(n) is { X: > 1f and < 4f, On: Side.Left or Side.Up, Under: (var a, > 4) }) sum += a * 10000;
        if (Stand(n) is { Under.B: 6 } spot) sum += (int)spot.X;
        return sum;
    }

    // The same of a `switch`: an expression's arms and a statement's sections, of a text, an
    // object, a tuple, what may be none, and two sections that name what they matched alike.
    public static int Arms(int n) => Pair(n) switch
    {
        (0, null) => 1,
        (0, var name) => name.Length * 10,
        ( > 2, "ember") => 3,
        (var row, { Length: > 2 } name) when row != 1 => row * 100 + name.Length,
        _ => 4,
    } + Box(n) switch { null => 1000, { Within: { } inner } => inner.Weight * 10000, { Weight: var w } => w * 1000 }
      + Maybe(n) switch { null => 1, < 0f => 2, > 2f and var x => (int)x, _ => 3 };

    public static int Sections(int n)
    {
        int sum = 0;
        switch (Box(n))
        {
            case null: sum = 1; break;
            case { Within: { Weight: var w } } when w > 8: sum = w; break;
            case { Weight: var w }: sum = w * 100; break;
        }
        switch (Maybe(n))
        {
            case null: sum += 1000; break;
            case 1.5f: sum += 2000; break;
            case > 1f and var w: sum += (int)w * 10000; break;
            default: sum += 3000; break;
        }
        switch (Word(n))
        {
            case null: sum += 100000; break;
            case { Length: > 2 } word: sum += word.Length * 100000; break;
        }
        return sum;
    }

    // ---- Formats: every number type by each, and a hole as wide as it says.
    static ulong Mix(ulong hash, string text)
    {
        for (int at = 0; at < text.Length; at++) hash = (hash ^ text[at]) * 1099511628211UL;
        return (hash ^ 10UL) * 1099511628211UL;
    }

    public static string Laid(int kind, double x, float f, int i, long l, ulong u) => kind switch
    {
        0 => $"{i:000}|{x:000}|{l:0000000}|{u:00}|{(uint)i:000}|{(byte)i:000}",
        1 => $"{i:#,##0}|{x:#,##0}|{l:#,##0}|{u:#,#}|{f:#,##0.00}",
        2 => $"{i:N0}|{x:N2}|{l:N1}|{u:N0}|{f:N3}|{x:N}",
        3 => $"{x:0.0#}|{f:0.0##}|{x:.00}|{i:0.0}|{x:#.##}|{f:00.0}",
        4 => $"{i:#}|{x:#}|{l:##}|{x:0.}|{f:#.0}",
        5 => $"{i:F0}|{i:F2}|{l:F1}|{u:F3}|{x:F}|{f:F}",
        6 => $"{i:D3}|{i:D}|{l:D9}|{u:D4}|{(uint)i:D12}|{i:X4}",
        7 => $"[{i,8}|{i,-8}|{x,12:0.00}|{l,-24:N0}|{Word(i & 15),6}|{(i & 1) == 0,6}|{'c',3}]",
        8 => i.ToString("000") + f.ToString("0.0") + l.ToString("#,##0") + x.ToString("00.00"),
        _ => $"{x:0,0.0}|{i:0,000}|{l:00,000,000}",
    };

    public static ulong Formats(int kind, int seed)
    {
        ulong hash = 14695981039346656037UL, s = (ulong)seed * 0x9E3779B97F4A7C15UL + 1;
        for (int at = 0; at < 64; at++)
        {
            double x = Made(s = Next(s));
            float f = Single(s = Next(s));
            s = Next(s);
            int shift = (int)(s >> 58);
            hash = Mix(hash, Laid(kind, x, f, (int)s >> (shift & 31), (long)s >> shift, s >> shift));
        }
        return hash;
    }

    // ---- A place counted from the end, and a part of a text, an array and a span.
    public static int Ends(int n, int m)
    {
        string text = "target.main_tip";
        var list = new List<int> { 3, n, 5 };
        int[] row = { 1, 2, n, 4, 5 };
        Span<int> span = row.AsSpan(1);
        return text[(text.IndexOf('.') + 1)..].Length * 1000 + text[..^n].Length + (text[^2] - 'a') * 100000 + list[^1] + list[^2] * 7 + span[^m] * 11; // stop: ends
    }
    public static int Cut(int from, int to) => "0123456789"[from..to].Length; // stop: cut
    public static int CutBack(int from, int to) { string part = "0123456789"[^from..^to]; return part.Length * 10 + (part.Length > 0 ? part[0] - '0' : 0); } // stop: cutback
    public static int Parted(int from, int back)
    {
        int[] all = { 3, 1, 4, 1, 5, 9, 2, 6 };
        int[] part = all[from..^back]; // stop: parted
        all[3] = 100;
        Span<int> left = all.AsSpan()[1..], less = left[from..(from + 2)]; // stop: spanned
        less[0] += 10;
        int sum = part.Length * 1000 + all[from + 1] * 10000;
        foreach (int one in part) sum += one;
        return sum + all[..].Length;
    }

    // A conversion the script writes, both ways.
    public static int Turned(int n)
    {
        Metres far = n;
        float x = far;
        return (int)(x * 10f) + ((Metres)(n + 1)).Whole;
    }
}

public enum Side { Left, Right, Up }

[FusionCompile]
public struct Spot { public float X; public Side On; public (int A, int B) Under; }

[FusionCompile]
public struct Metres
{
    public float Of;
    public int Whole => (int)Of;
    public static implicit operator Metres(int n) => new Metres { Of = n * 1.5f };
    public static implicit operator float(Metres from) => from.Of;
}

[FusionCompile]
public sealed class Crate
{
    public int Weight;
    public Crate? Within { get; }
    public int Twice => Weight * 2;
    public Crate(int weight, Crate? within) { Weight = weight; Within = within; }
}
