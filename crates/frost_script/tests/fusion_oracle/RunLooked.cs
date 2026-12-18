// .NET's side of `looked.cs`: each entry on the worlds `looked.mjs` and `looked.c` make, two
// steps each, and one hash an entry over every column it leaves, whether a step stopped and
// the line .NET throws on (the first of the script's own frames, as the host says it).
using System;
using System.Diagnostics;
using System.Linq;
using Coldwave;

public static unsafe class RunAll
{
    const int Block = 4096;
    static readonly int[] Counts = { 0, 1, 3, 4, 5, 7, 8, 9, 17, 64, 1001 };
    static readonly uint[] Awkward = { 0x7fc00000, 0x80000000, 0, 0x41800000, 0x446c0000, 0x44030000, 0x7f7fffff, 0xff7fffff,
        0x7f800000, 0xff800000, 0x00000001, 0x80000001, 0x3f800000, 0xbf800000, 0x4f000000, 0xcf000001 };
    static uint h1, h2;
    static void Word(uint w) { h1 = unchecked((h1 ^ w) * 16777619u); h2 = unchecked((h2 ^ w) * 2246822519u + 374761393u); }
    static uint Single(uint w) => (w & 0x7f800000) == 0x7f800000 && (w & 0x007fffff) != 0 ? 0x7fc00000u : w;

    static uint Number(int i, int which, int world)
    {
        int pick = (i * 7 + which * 13 + world * 5) % 48;
        if (pick < Awkward.Length) return Awkward[pick];
        uint h = unchecked((uint)i * 2654435761u + (uint)which * 40503u + (uint)world * 977u);
        return BitConverter.SingleToUInt32Bits(((int)(h >> 20) % 2000 - 500) * 0.5f);
    }

    public static int Main()
    {
        // The twelve lists: critter vx, vy, seen, SlotOfRow, RowOfSlot, UsesOfSlot; transform x, y, hits, and its three.
        uint[][] memory = Enumerable.Range(0, 12).Select(_ => new uint[Block]).ToArray();
        var entries = new (string Name, Action<float, CritterColumns, TransformColumns> Run)[] {
            ("looked_slots", Looked.Slots), ("looked_things", Looked.Things), ("looked_same", (dt, c, t) => Looked.Same(dt, c)),
            ("looked_held", (dt, c, t) => Looked.Held(dt, c)),
            ("looked_boids", (dt, c, t) => Looked.Boids(dt, c)), ("looked_spoilt", (dt, c, t) => Looked.Spoilt(dt, c)) };
        foreach (var entry in entries)
        {
            (h1, h2) = (2166136261u, 0u);
            int stops = 0;
            uint lines = 0;
            foreach (int count in Counts)
                for (int world = 0; world < 16; world++)
                {
                    var (rows, slots) = Looked_World.Make(memory, count, world, Number);
                    fixed (uint* c0 = memory[0], c1 = memory[1], c2 = memory[2], c3 = memory[3], c4 = memory[4], c5 = memory[5])
                    fixed (uint* t0 = memory[6], t1 = memory[7], t2 = memory[8], t3 = memory[9], t4 = memory[10], t5 = memory[11])
                    {
                        void** ofCritter = stackalloc void*[] { c0, c1, c2, c3, c4, c5 };
                        void** ofTransform = stackalloc void*[] { t0, t1, t2, t3, t4, t5 };
                        int* critterRows = stackalloc int[] { count, slots };
                        int* transformRows = stackalloc int[] { rows, slots };
                        var critter = new CritterColumns(ofCritter, critterRows, slots);
                        var transform = new TransformColumns(ofTransform, transformRows, slots);
                        bool stopped = false;
                        try { for (int step = 0; step < 2; step++) entry.Run(1f / 60f, critter, transform); }
                        catch (IndexOutOfRangeException e)
                        {
                            stopped = true;
                            var frame = new StackTrace(e, true).GetFrames().First(f => f.GetMethod()?.DeclaringType?.Name == "Looked");
                            lines = unchecked(lines * 31u + (uint)frame.GetFileLineNumber());
                        }
                        if (stopped) stops++;
                        for (int i = 0; i < count; i++) { Word(Single(memory[0][i])); Word(Single(memory[1][i])); Word(memory[2][i]); }
                        for (int i = 0; i < rows; i++) { Word(Single(memory[6][i])); Word(Single(memory[7][i])); Word(memory[8][i]); }
                        Word(stopped ? 1u : 0u);
                    }
                }
            Console.WriteLine($"{entry.Name}: {h1:x8}{h2:x8} stops={stops} lines={lines:x8}");
        }
        return 0;
    }
}

// The worlds, the same in `looked.mjs` and `looked.c`: `count` critters and a transform
// for nearly every slot, each part's lists as the world keeps them, and in world 1 to 9 one
// thing out of place: a critter with no transform at lanes 0 to 3 of the second turn and at
// the last row, a slot past the lists, a row past the transforms, two critters of one slot,
// a thing used again since, and the critters' own lists saying two of them are each other;
// in world 11 to 15 the transforms in the critters' order after 0 to 3 others, and three of
// those with a transform missing, a thing used again, two critters of one slot.
public static class Looked_World
{
    public static (int Rows, int Slots) Make(uint[][] m, int count, int world, Func<int, int, int, uint> number)
    {
        int slots = 2 * count + 7;
        while (slots % 3 == 0 || slots % 5 == 0) slots++;
        int at(int r) => Math.Min(r, Math.Max(count - 1, 0));
        int Slot(int r) => (r * 5 + 3) % slots;
        int missing = world >= 1 && world <= 4 ? Slot(at(4 + world - 1)) : world == 5 ? Slot(at(count - 1)) : world == 13 ? Slot(at(6)) : -1;
        if (count == 0) missing = -1;
        foreach (var list in m) Array.Fill(list, 0u);
        for (int s = 0; s < slots; s++) { m[4][s] = 0xffffffff; m[10][s] = 0xffffffff; m[5][s] = (uint)(s % 3 + 1); m[11][s] = (uint)(s % 3 + 1); }
        for (int r = 0; r < count; r++) { m[3][r] = (uint)Slot(r); m[4][Slot(r)] = (uint)r; }
        int rows = 0;
        void Place(int s) { if (s != missing && m[10][s] == 0xffffffff) { m[9][rows] = (uint)s; m[10][s] = (uint)rows; rows++; } }
        int lead = world >= 11 ? new[] { 0, 3, 1, 2, 0 }[world - 11] : -1;
        if (lead >= 0)
        {
            for (int t = 0, n = 0; t < slots; t++) { int s = (t * 3 + 1) % slots; if (n < lead && m[4][s] == 0xffffffff) { Place(s); n++; } }
            for (int r = 0; r < count; r++) Place(Slot(r));
        }
        for (int t = 0; t < slots; t++) Place((t * 3 + 1) % slots);
        if (count > 0 && world == 6) m[3][at(5)] = (uint)(slots + 5);
        if (count > 0 && world == 7) m[10][Slot(at(6))] = (uint)(rows + 2);
        if (count > 1 && world == 8) m[3][at(6)] = (uint)Slot(at(5));
        if (count > 0 && world == 9) m[11][Slot(at(7))] += 1;
        if (count > 0 && world == 14) m[11][Slot(at(5))] += 1;
        if (count > 1 && world == 15) m[3][at(6)] = (uint)Slot(at(5));
        if (count > 5 && world == 10) (m[4][Slot(4)], m[4][Slot(5)]) = (m[4][Slot(5)], m[4][Slot(4)]);
        for (int i = 0; i < count; i++) { m[0][i] = number(i, 0, world); m[1][i] = number(i, 1, world); m[2][i] = (uint)(i * 3 - 7); }
        for (int i = 0; i < rows; i++) { m[6][i] = number(i, 2, world); m[7][i] = number(i, 3, world); m[8][i] = (uint)(i * 5 - 11); }
        return (rows, slots);
    }
}
