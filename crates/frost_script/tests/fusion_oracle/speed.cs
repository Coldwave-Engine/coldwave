// What Fusion's code costs: loops over arrays, lists and objects, as a game's step has
// them, each a method that takes how many elements and how many times over, and gives a
// whole number (so that .NET, node and the machine code can be held to one answer before
// anything is timed). `speed.rs` measures them; nothing here is in the gate's oracle.
using System;
using System.Collections.Generic;

public sealed class V2
{
    public int X, Y;
    public V2(int x, int y) { X = x; Y = y; }
    public V2 Plus(V2 other) => new V2(X + other.X, Y + other.Y);
    public int Dot(V2 other) => X * other.X + Y * other.Y;
}

public struct P2
{
    public int X, Y;
    public P2(int x, int y) { X = x; Y = y; }
}

public sealed class Crate
{
    public int[] Items;
    public int Count;
    public int Scale;
    public Crate(int n) { Items = new int[n]; Count = n; Scale = 3; }
}

public static class Speed
{
    static readonly int[] Table = { 3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8, 9, 7, 9, 3 };

    // An array gone over by its own length.
    public static int Sum(int n, int reps)
    {
        var a = new int[n];
        for (int i = 0; i < a.Length; i++) a[i] = i * 7 + 1;
        int total = 0;
        for (int r = 0; r < reps; r++)
            for (int i = 0; i < a.Length; i++) total += a[i];
        return total;
    }

    // An array gone over by the number it was made with.
    public static int Fill(int n, int reps)
    {
        var a = new int[n];
        int total = 0;
        for (int r = 0; r < reps; r++)
        {
            for (int i = 0; i < n; i++) a[i] = i ^ r;
            total += a[n - 1];
        }
        return total;
    }

    // A list gone over by its count.
    public static int Listed(int n, int reps)
    {
        var xs = new List<int>();
        for (int i = 0; i < n; i++) xs.Add(i * 5 + 2);
        int total = 0;
        for (int r = 0; r < reps; r++)
            for (int i = 0; i < xs.Count; i++) total += xs[i];
        return total;
    }

    // A list of structs gone over with `foreach`.
    public static int Each(int n, int reps)
    {
        var xs = new List<P2>();
        for (int i = 0; i < n; i++) xs.Add(new P2(i, i + 1));
        int total = 0;
        for (int r = 0; r < reps; r++)
            foreach (P2 p in xs) total += p.X * 3 + p.Y;
        return total;
    }

    // Two arrays and a third, by the first's length.
    public static int Pairs(int n, int reps)
    {
        var a = new int[n];
        var b = new int[n];
        var c = new int[n];
        for (int i = 0; i < a.Length; i++) { a[i] = i; b[i] = i * 3; }
        int total = 0;
        for (int r = 0; r < reps; r++)
        {
            for (int i = 0; i < a.Length; i++) c[i] = a[i] + b[i] + r;
            total += c[n - 1];
        }
        return total;
    }

    // A grid in one array, by row and column.
    public static int Grid(int n, int reps)
    {
        int w = n, h = 16;
        var g = new int[w * h];
        int total = 0;
        for (int r = 0; r < reps; r++)
            for (int y = 0; y < h; y++)
                for (int x = 0; x < w; x++)
                {
                    g[y * w + x] += x + y;
                    total += g[y * w + x];
                }
        return total;
    }

    // An object's array and count, read through the object at every turn.
    public static int Fields(int n, int reps)
    {
        var crate = new Crate(n);
        for (int i = 0; i < crate.Count; i++) crate.Items[i] = i + 2;
        int total = 0;
        for (int r = 0; r < reps; r++)
            total += Weigh(crate);
        return total;
    }

    static int Weigh(Crate crate)
    {
        int total = 0;
        for (int i = 0; i < crate.Count; i++) total += crate.Items[i] * crate.Scale;
        return total;
    }

    // Small objects made and dropped at every turn.
    public static int Vectors(int n, int reps)
    {
        int total = 0;
        for (int r = 0; r < reps; r++)
            for (int i = 0; i < n; i++)
            {
                var v = new V2(i, r);
                var w = v.Plus(new V2(1, 2));
                total += w.Dot(v);
            }
        return total;
    }

    // Divisions: by a number written in the code, and by one the loop does not change.
    public static int Divided(int n, int reps)
    {
        var a = new int[n];
        for (int i = 0; i < a.Length; i++) a[i] = i * 31 + 7;
        int by = reps + 2;
        int total = 0;
        for (int r = 0; r < reps; r++)
            for (int i = 0; i < a.Length; i++) total += a[i] / 3 + a[i] % 7 + a[i] / by;
        return total;
    }

    // A table of the class's own, looked up by a masked index.
    public static int Tabled(int n, int reps)
    {
        int total = 0;
        for (int r = 0; r < reps; r++)
            for (int i = 0; i < n; i++) total += Table[(i + r) & 15];
        return total;
    }

    // A static field's array, gone over by its length: read once a loop (`once.rs`), and
    // then its index is proved as a local array's is.
    static int[] Marks = new int[0];

    public static int Marked(int n, int reps)
    {
        if (Marks.Length != n)
        {
            Marks = new int[n];
            for (int i = 0; i < Marks.Length; i++) Marks[i] = i * 7 + 1;
        }
        int total = 0;
        for (int r = 0; r < reps; r++)
            for (int i = 0; i < Marks.Length; i++) total += Marks[i];
        return total;
    }
}
