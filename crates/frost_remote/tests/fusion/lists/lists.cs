// Fusion's: lists kept from one step to the next in the `[State]` struct, one of each of
// the five kinds of number, beside a struct of numbers and a `uint`. Under .NET the host
// makes each list again before every step from what the world keeps and hands it back
// after; under Fusion the trees of `lists.rs` do, through the same call. The lists grow
// past twelve and past eleven numbers (one call's worth each way), shrink, are emptied and
// made anew, and hold a not-a-number, both zeros, the ends of `int` and `uint`, and a
// `double` no `float` holds. Each step writes what they hold into a text field and the motes.
using System.Collections.Generic;
using Coldwave;

public struct Spot
{
    public float X;
    public double Far;
    public int Turns;
    public bool Lit;
}

[State]
public struct Held
{
    public int Steps;
    public uint Mask;
    public Spot At;
    public List<bool> Flags;
    public List<int> Counts;
    public List<uint> Bits;
    public List<float> Speeds;
    public List<double> Times;
}

[FusionCompile]
public static class Lists
{
    static double Sum(List<double> times)
    {
        double sum = 0;
        foreach (double one in times) if (one == one && one < 1e30) sum += one;
        return sum;
    }

    static void Turn(ref Held kept, int n)
    {
        kept.At.Turns += kept.Flags.Count;
        kept.At.X = kept.At.X * 0.5f + n;
        kept.At.Far += 1.0 / n;
        kept.At.Lit = !kept.At.Lit;
        kept.Mask = kept.Mask * 2654435761u + (uint)n;
    }

    public static void Step(float dt, MoteColumns mote, ref Held kept)
    {
        int n = ++kept.Steps;
        Turn(ref kept, n);

        kept.Flags.Add(n % 3 == 0);
        if (n % 17 == 0) kept.Flags.RemoveRange(0, kept.Flags.Count - 2);

        kept.Counts.Add(n % 2 == 0 ? -n * 1000003 : n);
        if (n == 5) kept.Counts.Add(int.MinValue);
        if (n == 6) kept.Counts.Add(int.MaxValue);
        if (n % 29 == 0) kept.Counts.Clear();
        if (n % 4 == 0 && kept.Counts.Count > 3) kept.Counts.RemoveAt(1);

        kept.Bits.Add(kept.Mask);
        if (n == 7) kept.Bits.Add(uint.MaxValue);
        if (n % 23 == 0) kept.Bits = new List<uint> { 0u, 2147483648u };

        kept.Speeds.Add(n * 0.1f);
        if (n == 9) kept.Speeds.Add(float.NaN);
        if (n == 10) kept.Speeds.Add(-0.0f);
        if (n == 11) kept.Speeds.Add(float.PositiveInfinity);
        if (n % 37 == 0) kept.Speeds = new List<float>();
        for (int at = 0; at < kept.Speeds.Count; at++) kept.Speeds[at] = kept.Speeds[at] * 1.01f;

        kept.Times.Insert(0, n / 3.0);
        if (n == 12) kept.Times.Add(double.NaN);
        if (n == 13) kept.Times.Add(1e300);
        if (n == 14) kept.Times.Add(-0.0);
        if (n == 15) kept.Times.Add(double.Epsilon);
        if (n % 41 == 0) kept.Times.RemoveRange(11, kept.Times.Count - 11);
        if (n % 53 == 0) kept.Times.RemoveRange(12, kept.Times.Count - 12);

        int lit = 0;
        foreach (bool flag in kept.Flags) if (flag) lit++;
        long counted = 0;
        foreach (int count in kept.Counts) counted = counted * 31 + count;
        ulong bits = 0;
        foreach (uint bit in kept.Bits) bits = bits * 33 + bit;
        float fast = 0;
        foreach (float speed in kept.Speeds) if (speed == speed && speed < 1e30f) fast += speed;
        World.Set(World.Find("board"), "Text", "text",
            $"{n}: {kept.Flags.Count}/{lit} {kept.Counts.Count}/{counted} {kept.Bits.Count}/{bits} {kept.Speeds.Count}/{fast:F3} {kept.Times.Count}/{Sum(kept.Times):F6} {kept.Mask} {kept.At.Turns} {kept.At.X:F3} {kept.At.Far:F6} {(kept.At.Lit ? 1 : 0)}");
        for (int row = 0; row < mote.Rows; row++)
        {
            int at = n + row;
            mote.Seen[row] = (kept.Flags[at % kept.Flags.Count] ? 1000 : 0)
                + (kept.Counts.Count > 0 ? kept.Counts[at % kept.Counts.Count] % 97 : -1)
                + (float)(kept.Bits[at % kept.Bits.Count] % 89u)
                + (kept.Speeds.Count > 0 && kept.Speeds[at % kept.Speeds.Count] < 1e30f ? kept.Speeds[at % kept.Speeds.Count] : 0)
                + (float)(kept.Times[at % kept.Times.Count] < 1e30 ? kept.Times[at % kept.Times.Count] : 0);
        }
    }

    public static void OnScene(string scene, ref Held kept)
    {
        kept.Times.Add(-1.5);
        kept.Flags.Add(true);
    }
}
