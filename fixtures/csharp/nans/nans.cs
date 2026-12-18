using System;
using Coldwave;

// A number's bits, read the same on every machine (docs/fusion-native.md, "Reading the
// bits"). Each step makes not-a-numbers several ways: zero over zero, the infinities taken from each
// other and times zero, the root of a number below zero, read from bits with a payload and
// with the sign set, a double narrowed to a float and a float widened, each negated. A
// processor gives some of them a sign or a payload of its own: Arm one, x86 another. Their bits, read every way `BitConverter` reads them, are folded into
// what is kept with those of numbers that are no not-a-number (both zeros, the least, the
// infinities), so the world's checksum after every step holds every one: the same under
// `frost run`, compiled ahead of time for a desktop, in a browser's .NET and as Fusion's
// module in a page and as machine code, on Arm and x86.
[State] public struct Kept
{
    public int Steps;
    public int Hash;
    public int Nans;
}

[FusionCompile]
public static class Nans
{
    static void Fold(ref Kept kept, double d)
    {
        long bits = BitConverter.DoubleToInt64Bits(d);
        ulong whole = BitConverter.DoubleToUInt64Bits(d);
        kept.Hash = unchecked(kept.Hash * 31 + (int)bits) ^ (int)(whole >> 32);
        if (double.IsNaN(d)) kept.Nans++;
        // A number made of the bits read is that number again, or the one not-a-number.
        if (BitConverter.DoubleToInt64Bits(BitConverter.Int64BitsToDouble(bits)) != bits) kept.Hash ^= 0x5bd1e995;
    }

    static void Fold(ref Kept kept, float f)
    {
        int bits = BitConverter.SingleToInt32Bits(f);
        uint whole = BitConverter.SingleToUInt32Bits(f);
        kept.Hash = unchecked(kept.Hash * 37 + bits) ^ (int)(whole >> 7);
        if (float.IsNaN(f)) kept.Nans++;
        if (BitConverter.SingleToInt32Bits(BitConverter.Int32BitsToSingle(bits)) != bits) kept.Hash ^= 0x27d4eb2d;
    }

    // Each number three ways, and the same of a float: itself, negated, and as the other width.
    static void Three(ref Kept kept, double d)
    {
        Fold(ref kept, d);
        Fold(ref kept, -d);
        Fold(ref kept, (float)d);
    }

    static void Three(ref Kept kept, float f)
    {
        Fold(ref kept, f);
        Fold(ref kept, -f);
        Fold(ref kept, (double)f);
    }

    public static void Step(float dt, ref Kept kept)
    {
        kept.Steps++;
        // Nothing a compiler can work out first: zero and one made of the step. No
        // not-a-number is ever stored in the module's memory, so that the step's memory is
        // the same bytes on every processor, and a replay as x86-64 holds it byte for byte.
        double zero = kept.Steps - kept.Steps, one = zero + 1;
        float zf = (float)zero, onef = (float)one;
        double inf = one / zero;
        float inff = onef / zf;
        Three(ref kept, zero / zero);
        Three(ref kept, inf - inf);
        Three(ref kept, inf * zero);
        Three(ref kept, Math.Sqrt(zero - one));
        Three(ref kept, BitConverter.Int64BitsToDouble(0x7FF0000000000001L + kept.Steps));
        Three(ref kept, BitConverter.Int64BitsToDouble(unchecked((long)0xFFF8000000000123UL) + kept.Steps));
        Three(ref kept, BitConverter.UInt64BitsToDouble(0xFFF0000000000000UL + (ulong)kept.Steps));
        Three(ref kept, zero);
        Three(ref kept, -zero);
        Three(ref kept, double.Epsilon * kept.Steps);
        Three(ref kept, inf);
        Three(ref kept, one / 3);
        Three(ref kept, -one * 1e308 * kept.Steps);
        Three(ref kept, zf / zf);
        Three(ref kept, inff - inff);
        Three(ref kept, inff * zf);
        Three(ref kept, MathF.Sqrt(zf - onef));
        Three(ref kept, BitConverter.Int32BitsToSingle(0x7FA00000 + kept.Steps));
        Three(ref kept, BitConverter.Int32BitsToSingle(unchecked((int)0xFFC00042) - kept.Steps));
        Three(ref kept, BitConverter.UInt32BitsToSingle(0xFF800000u + (uint)kept.Steps));
        Three(ref kept, float.Epsilon * kept.Steps);
        Three(ref kept, onef / 3);
    }
}
