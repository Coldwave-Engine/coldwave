// Static fields against .NET: each method is called in turn, and what the classes keep
// goes on from call to call. `RunStatics.cs` is .NET's side, `statics.mjs` node's.
using System.Collections.Generic;
using Coldwave;
public struct Pt { public float X, Y; }
public enum Mode { Idle, Run, Done }

[FusionCompile]
public static class Statics
{
    public const int Limit = 9;
    static readonly float Half = 0.5f;
    static int count = 3;
    static double sum, last = 1.5;
    static bool odd;
    static Pt at = new Pt { X = 1f, Y = 2f };
    // Another class's static field, read as this class begins: that class begins first.
    static readonly int Twice = Base.Start * 2;
    static uint seed;
    static long wide = 1L << 40;
    static char letter = 'a';
    static Mode mode;

    static Statics()
    {
        seed = (uint)(count + Twice);
        at.Y = at.X + 4f;
    }

    public static int Bump(int by)
    {
        count += by;
        odd = !odd;
        sum += by * Half;
        last = sum;
        seed = seed * 1664525u + 1013904223u;
        return count + (odd ? 1 : 0) + (int)(seed >> 28) + Twice + (count > Limit ? 100 : 0);
    }

    public static int Sums() => (int)(sum * 8) + (int)(last * 4);

    public static long Wide(int by)
    {
        wide += by;
        wide *= 3;
        return wide;
    }

    public static int Letters(int many)
    {
        for (int i = 0; i < many; i++) letter++;
        return letter;
    }

    public static int Turn()
    {
        mode = mode == Mode.Done ? Mode.Idle : (Mode)((int)mode + 1);
        return (int)mode;
    }

    // A struct in a static field is changed where it is; a copy of it is a copy.
    public static int Moved(float dx)
    {
        at.X += dx;
        Pt copy = at;
        copy.Y += 100f;
        return (int)(at.X * 4f) + (int)at.Y + (int)copy.Y;
    }

    // A stop after a write: what was written before it stays written, as under .NET.
    public static int Over(int by)
    {
        count++;
        return count / by;
    }

    public static int Count() => count + Base.Next();
}

[FusionCompile]
public static class Base
{
    public static int Start = Five() + 1;
    static int Five() => 5;
    public static int Next() => ++Start;
}

[FusionCompile]
public class Book
{
    public int Pages;
    public string Title;
    public Book Next;
    public Book(int pages, string title) { Pages = pages; Title = title; }
}

// What static fields hold: made in the persistent heap, as the class begins or by a call,
// beside what a call makes for itself, which is the arena's.
[FusionCompile]
public static class Shelf
{
    static readonly List<int> seen = new List<int>();
    static int[] counts = new int[4];
    static readonly float[] gains = { 0.5f, 1f, 2f };
    static List<Book> books;
    static Book first;
    static string label = "shelf";
    static Pt[] corners = { new Pt { X = 1f, Y = 2f }, new Pt { X = 3f, Y = 4f } };
    static readonly string[] names = Names(3);

    static string[] Names(int many)
    {
        var made = new string[many];
        for (int i = 0; i < many; i++) made[i] = "n" + i;
        return made;
    }

    public static int See(int value)
    {
        seen.Add(value);
        counts[value & 3]++;
        int sum = 0;
        foreach (int one in seen) sum = sum * 31 + one;
        return sum + counts[0] * 1000 + counts[1] * 100 + seen.Count;
    }

    public static int Fill(int many)
    {
        if (books == null) books = new List<Book>();
        for (int i = 0; i < many; i++)
        {
            var book = new Book(i * 10 + books.Count, "b" + i);
            book.Next = first;
            first = book;
            books.Add(book);
        }
        int total = 0;
        for (Book at = first; at != null; at = at.Next) total += at.Pages + at.Title.Length;
        return total * 10 + books.Count;
    }

    public static int Label(int more)
    {
        label = label + more;
        return label.Length * 100 + label[label.Length - 1];
    }

    public static int Corners(float by)
    {
        corners[1].X += by;
        ref Pt corner = ref corners[0];
        corner.Y += by;
        return (int)(corners[0].Y * 2f + corners[1].X) + names[2].Length + (int)(gains[2] * 4f);
    }

    // What a call makes for itself is not kept: it is the step's.
    public static int Passing(int many)
    {
        var passing = new List<int>();
        for (int i = 0; i < many; i++) passing.Add(i * i);
        int[] copy = new int[many];
        for (int i = 0; i < many; i++) copy[i] = passing[i] + seen.Count;
        return copy[many - 1] + passing.Count;
    }

    public static int Again(int size)
    {
        counts = new int[size];
        counts[size - 1] = 9;
        seen.RemoveAt(0);
        return counts.Length + seen.Count;
    }
}

// The order a class's static fields are given their values in is C#'s, as written: a
// field given what a later field holds finds it as it is before it is given (0), whether it
// reads it through a method or out of a `static readonly` struct; the static constructor
// runs after them all.
[FusionCompile]
public static class Order
{
    static int early = Later();
    static int given = 5;
    static int first = (int)spot.X + 1;
    static readonly Pt spot = new Pt { X = 9f, Y = 2f };
    static int built;
    static Order() { built = given * 2 + early + (int)spot.Y; }
    static int Later() => given + 1;

    public static int Early() => early * 10 + given;
    public static int First() => first * 10 + (int)spot.X;
    public static int Built() => built;
}

// A field of a class above others, written through one class of the line and read through
// another: it is one field, so what a static field comes to hold through either lasts
// (read through the class above, it was left in the step's arena, and the static
// field read what the next call made there).
[FusionCompile] public class Leaf { public int Veins; public int[] Marks; public Leaf Next; public Leaf(int veins) { Veins = veins; } }
[FusionCompile] public abstract class Stem { public Leaf Tag; public int[] Data; public abstract int Area(); }
[FusionCompile] public class Bud : Stem { public Bud() { } public Bud(int n) { Tag = new Leaf(n); Data = new int[n]; Data[0] = 9; } public override int Area() => 1; }
[FusionCompile] public class Thorn : Stem { public override int Area() => 3; }

[FusionCompile]
public static class Kb
{
    static Leaf kept;
    static int[] data;
    public static int Put(int n)
    {
        Stem s = n > 100 ? new Thorn() : new Bud(n);
        kept = s.Tag;
        data = s.Data;
        return kept.Veins + data[0] + data.Length;
    }
    // What a call makes for itself takes the arena's first bytes again.
    public static int Churn(int n)
    {
        var junk = new int[n];
        for (int i = 0; i < n; i++) junk[i] = 777;
        var b = new Leaf(555);
        b.Marks = junk;
        b.Next = new Leaf(556);
        return junk[n - 1];
    }
    public static int Read() => kept.Veins + data[0] + data.Length;
}

[FusionCompile]
public static class Kc
{
    static Leaf kept;
    public static int Put(int n)
    {
        Bud q = new Bud();
        Stem s = q;
        s.Tag = new Leaf(n);
        kept = q.Tag;
        return kept.Veins;
    }
    public static int Read() => kept.Veins;
}

// A class that reads, as it begins, how long another class's array is: that class begins
// first, as under .NET, where reading the field begins it, and its array is the one its own
// beginning made, so the length is that of the array written there.
[FusionCompile]
public static class Sized
{
    static readonly int[] byKind = new int[Kinds.Names.Length];
    static int most = Kinds.Names.Length * 10;
    public static int Measured()
    {
        byKind[most % byKind.Length]++;
        return byKind.Length * 100 + most + Kinds.Names[1].Length + byKind[2];
    }
}

[FusionCompile]
public static class Kinds { public static readonly string[] Names = { "coin", "weapon", "trinket" }; }
