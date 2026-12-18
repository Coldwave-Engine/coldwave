// `lanes.cs` under the .NET runtime, on the numbers hashall.mjs gives its
// module: for each entry, one hash over every run's columns, kept struct and whether it
// stopped. A not-a-number is hashed as one value whichever it is.
using System;
using Coldwave;

public static unsafe class RunAll
{
    const int Most = 4099;
    static uint seed = 12345;
    static double Random() { seed = unchecked(seed * 1664525u + 1013904223u); return seed / 4294967296.0; }

    static readonly float[] Awkward = { 0f, -0f, 1f, -1f, 0.5f, 319.99f, 320f, 320.01f, -0.001f, 1e-38f, 1e-45f, -1e-45f, 3.4e38f, -3.4e38f,
        float.PositiveInfinity, float.NegativeInfinity, BitConverter.UInt32BitsToSingle(0x7fc00000), 999999f, 1000000f, 1000001f, -999999f, -1000000f,
        1e9f, (float)Math.PI, (float)-Math.PI, (float)(Math.PI / 2), 1e-7f, 16777216f, 2147483648f, -2147483649f, 4294967296f };

    static void Fill(float[] x, float[] vx, int round)
    {
        for (int i = 0; i < Most; i++)
        {
            int pick = (i * 7 + round * 13) % (Awkward.Length * 3);
            x[i] = pick < Awkward.Length ? Awkward[pick] : (float)((Random() - 0.5) * Math.Pow(2, (i + round) % 40 - 10));
            int other = (i * 11 + round * 5) % (Awkward.Length * 3);
            vx[i] = other < Awkward.Length ? Awkward[other] : (float)((Random() - 0.5) * Math.Pow(2, (i * 3 + round) % 30 - 8));
        }
    }

    static uint h1, h2;
    static void Word(uint w) { h1 = unchecked((h1 ^ w) * 16777619u); h2 = unchecked((h2 ^ w) * 2246822519u + 374761393u); }
    static void Single(float f) => Word(float.IsNaN(f) ? 0x7fc00000u : BitConverter.SingleToUInt32Bits(f));

    delegate void Entry(float dt, ref Game game, BodyColumns body);

    public static int Main()
    {
        float[] x = new float[Most], vx = new float[Most];
        var entries = new (string Name, Entry Run)[] { ("lanes_masks", Lanes.Masks), ("lanes_rounds", Lanes.Rounds), ("lanes_returns", Lanes.Returns), ("lanes_sums", Lanes.Sums), ("lanes_near", Lanes.Near), ("lanes_counts", Lanes.Counts), ("lanes_some", Lanes.Some) };
        int[] counts = { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 63, 1001, Most };
        float[] dts = { 1f / 60f, 0f, -1f, 1e30f, 2f };
        fixed (float* px = x, pvx = vx)
        {
            void** columns = stackalloc void*[5];
            columns[0] = px;
            columns[1] = pvx;
            columns[2] = columns[3] = columns[4] = null;
            int* countsOfPart = stackalloc int[2];
            foreach (var entry in entries)
            {
                (h1, h2) = (2166136261u, 0u);
                int stops = 0;
                foreach (int rows in counts)
                    for (int round = 0; round < 6; round++)
                        foreach (float dt in dts)
                        {
                            Fill(x, vx, round);
                            var game = new Game();
                            countsOfPart[0] = rows; countsOfPart[1] = 0;
                            var body = new BodyColumns(columns, countsOfPart, 0);
                            bool stopped = false;
                            try { for (int step = 0; step < 3; step++) entry.Run(dt, ref game, body); }
                            catch (Exception e) when (e is IndexOutOfRangeException or DivideByZeroException or OverflowException) { stopped = true; }
                            if (stopped) stops++;
                            for (int i = 0; i < Most; i++) Single(x[i]);
                            for (int i = 0; i < Most; i++) Single(vx[i]);
                            Word((uint)game.Turns);
                            ulong t = double.IsNaN(game.Travelled) ? 0x7ff8000000000000ul : BitConverter.DoubleToUInt64Bits(game.Travelled);
                            Word((uint)t);
                            Word((uint)(t >> 32));
                            Word(game.Bits);
                            Word(game.Odd ? 1u : 0u);
                            Single(game.Last);
                            Word(stopped ? 1u : 0u);
                        }
                Console.WriteLine($"{entry.Name}: {h1:x8}{h2:x8} ({stops} runs stop)");
            }
        }
        return 0;
    }
}
