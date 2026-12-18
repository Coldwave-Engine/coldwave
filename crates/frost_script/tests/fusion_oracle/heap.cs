// What a step makes, from the step's arena, against .NET: arrays, `Span<T>` and
// `stackalloc`, `List<T>`, a class's objects, a struct whose methods change it, a `ref`
// local, `Array.Copy` and `Array.Clear`, and a seeded `Random`. Every method takes and
// gives whole numbers, so that node and .NET can be held to each other call by call
// (`RunHeap.cs` is .NET's side). No method is marked: every one is tried.
using System;
using System.Collections.Generic;

public struct Pt
{
    public int X, Y;
    public Pt(int x, int y) { X = x; Y = y; }
    public void Move(int dx, int dy) { X += dx; Y += dy; }
    public readonly int Sum() => X + Y * 3;
}

public sealed class Bag
{
    readonly List<Pt> points = new List<Pt>();
    public int Moves { get; private set; }
    public Bag(int count)
    {
        for (int i = 0; i < count; i++) points.Add(new Pt(i, i * 2));
    }
    public void Shift(int by)
    {
        for (int i = 0; i < points.Count; i++)
        {
            Pt moved = points[i];
            moved.Move(by, -by);
            points[i] = moved;
            Moves++;
        }
    }
    public int Total()
    {
        int total = 0;
        foreach (Pt point in points) total = total * 7 + point.Sum();
        return total;
    }
}

public sealed class Node
{
    public int Value;
    public Node? Next;
}

public static class Heap
{
    public static int Squares(int n)
    {
        var xs = new int[n];
        for (int i = 0; i < n; i++) xs[i] = i * i;
        int total = 0;
        foreach (int x in xs) total += x;
        return total + xs.Length * 1000000;
    }

    public static int Listed(int n)
    {
        var xs = new List<int> { 5, 6 };
        for (int i = 0; i < n; i++) xs.Add(i * 3 + 7);
        xs.RemoveAt(1);
        xs[0] += 100;
        int total = 0;
        foreach (int x in xs) total = total * 3 + x;
        xs.Clear();
        xs.Add(9);
        return total + xs.Count * 1000 + xs[0];
    }

    public static int Bags(int n, int by)
    {
        var bag = new Bag(n);
        bag.Shift(by);
        bag.Shift(by + 1);
        return bag.Total() * 31 + bag.Moves;
    }

    public static int Spans(int n)
    {
        Span<int> all = stackalloc int[n];
        for (int i = 0; i < all.Length; i++) all[i] = i * 5;
        Span<int> middle = all.Slice(1, n - 2);
        ReadOnlySpan<int> tail = all.Slice(n / 2);
        Span<int> made = stackalloc int[] { 4, 5, 6 };
        int[] array = new int[4];
        Span<int> over = array;
        over[2] = 11;
        int total = 0;
        foreach (int x in middle) total += x;
        return total * 100 + tail.Length * 10 + tail[0] + made[2] * 1000 + array[2] * 100000 + array.AsSpan(1, 2)[1];
    }

    public static int Refs(int n)
    {
        var cells = new Pt[n];
        ref Pt cell = ref cells[n / 2];
        cell.Move(3, 4);
        cell.X += 1;
        cells[0].Move(1, 1);
        return cells[n / 2].Sum() * 100 + cells[0].Sum();
    }

    public static int Copied(int n)
    {
        int[] from = new int[n], to = new int[n];
        for (int i = 0; i < n; i++) from[i] = i + 1;
        Array.Copy(from, 1, to, 0, n - 1);
        Array.Copy(from, from, 2);
        Array.Clear(from, 0, n / 2);
        int total = 0;
        for (int i = 0; i < n; i++) total = total * 2 + to[i] + from[i] * 1000;
        Array.Clear(to);
        return total + to[0];
    }

    public static int Chain(int n)
    {
        Node? first = null;
        for (int i = 0; i < n; i++) first = new Node { Value = i, Next = first };
        int total = 0;
        for (Node? at = first; at != null; at = at.Next) total = total * 3 + at.Value;
        return total;
    }

    public static int Pairs(int n)
    {
        var pairs = new List<(int x, int y)>();
        for (int i = 0; i < n; i++) pairs.Add((i, n - i));
        int total = 0;
        foreach (var (x, y) in pairs) total = total * 5 + x * y;
        return total + (pairs[0] == (0, n) ? 1 : 0);
    }

    public static int Dice(int seed, int n)
    {
        var dice = new Random(seed);
        int total = 0;
        for (int i = 0; i < n; i++) total = total * 31 + dice.Next(100);
        total += dice.Next(-50, 50) + dice.Next();
        return total + (int)(dice.NextDouble() * 1000);
    }

    public static long Wide(int seed)
    {
        var dice = new Random(seed);
        long total = 0;
        for (int i = 0; i < 10; i++) total = total * 7 + dice.Next(int.MinValue, int.MaxValue);
        return total;
    }

    // Where .NET throws, Fusion stops on the same line.
    public static int Outside(int at)
    {
        var xs = new int[3];
        return xs[at];
    }

    public static int None(int n)
    {
        Bag? bag = n > 0 ? new Bag(n) : null;
        return bag!.Moves;
    }

    public static int Changed(int n)
    {
        var xs = new List<int> { n };
        foreach (int x in xs) xs.Add(x);
        return xs.Count;
    }

    public static int Negative(int n)
    {
        var xs = new int[n - 10];
        return xs.Length;
    }

    public static int Nothing(int seed)
    {
        var dice = new Random(seed);
        return dice.Next(-1);
    }

    // Writing an element is a change to the list too.
    public static int Rewritten(int n)
    {
        var xs = new List<int> { 1, 2, n };
        foreach (int x in xs) xs[0] = x;
        return xs[0];
    }

    // Objects compared for being the same one, and looked for in a list and an array, where
    // .NET's comparer asks the same of a class that does not say what equal is; and the
    // items a method says yes to, as a new list.
    public static int Same(int n)
    {
        var tags = new List<Tag>();
        for (int i = 0; i < n; i++) tags.Add(new Tag(i % 3));
        Tag first = tags[0], again = tags[0], last = tags[n - 1];
        Tag? none = null;
        int bits = (first == again ? 1 : 0) | (first != last ? 2 : 0) | (none == null ? 4 : 0) | (none != first ? 8 : 0);
        bits += tags.IndexOf(tags[n / 2]) * 16 + (tags.Contains(new Tag(0)) ? 1000 : 0) + (tags.Contains(last) ? 2000 : 0);
        bits += Array.IndexOf(tags.ToArray(), last) * 10000 + (tags.IndexOf(none) + 1) * 3000;
        List<Tag> twos = tags.FindAll(t => t.N == 2);
        bits += twos.Count * 100000 + (twos.Count > 0 && twos[0] == tags[2] ? 1000000 : 0);
        tags.Add(none);
        return bits + tags.IndexOf(none) * 10000000;
    }

    // A method's own `StringBuilder`: what is added is in it, in order, and what is added
    // after reads what is in it so far.
    public static int Built(int n)
    {
        var b = new System.Text.StringBuilder();
        for (int i = 0; i < n; i++) b.Append(i > 0 ? ", " : "").Append("n").Append((char)('a' + i % 26));
        string? none = null;
        b.Append(none).Append("x").Append((char)('A' + b.ToString().Length % 26));
        string s = b.ToString();
        int h = s.Length;
        foreach (char c in s) h = h * 31 + c;
        return h;
    }
}

public sealed class Tag
{
    public int N;
    public Tag(int n) { N = n; }
}
