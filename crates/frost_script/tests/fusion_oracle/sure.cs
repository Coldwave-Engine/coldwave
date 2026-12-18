// The edges of what the optimiser proves (docs/fusion-native.md, "The optimiser"), against
// .NET: each method is one way a proof could be wrong, and gives a whole number, or stops
// where .NET throws, on the line marked `// stop: NAME`. `RunSure.cs` is .NET's side.
// A loop's own bound, an index one past the end on the last turn only, a list that grows
// or is made shorter under the loop by another name or by a call, a bound or an array
// written inside the loop, none met on the second turn, an index below zero.
using System;
using System.Collections.Generic;

public sealed class Link
{
    public int Value;
    public Link? Next;
    public Link(int value, Link? next) { Value = value; Next = next; }
}

public sealed class Halt : Exception { }

public sealed class Shelf
{
    public int[] Items;
    public int Count;
    public Shelf(int n, int count) { Items = new int[n]; Count = count; }
}

public struct Spot
{
    public int X, Y;
}

// A small object of the kind a step makes and drops: fields, a struct among them, and
// methods small enough to be folded into who calls them.
public sealed class Tally
{
    public int N;
    public Spot At;
    public Tally? Other;
    public Tally(int n) { N = n; }
    public void Add(int by) { N += by; At.X += by; }
    public int Sum() => N * 100 + At.X * 10 + At.Y;
    // Calls itself, so it stays a call: what it is given leaves the method that made it.
    public int Deep(int depth) { if (depth > 0) return Deep(depth - 1); N += 7; return N; }
    public int Early(int limit) { if (N > limit) return -1; N++; return N; }
}

public static class Sure
{
    // The loop's own bound: every index is there.
    public static int Own(int n)
    {
        var a = new int[n];
        for (int i = 0; i < a.Length; i++) a[i] = i * 3 + 1;
        int total = 0;
        for (int i = 0; i < a.Length; i++) total += a[i];
        return total;
    }

    // One past the end, on the last turn only.
    public static int Past(int n, int more)
    {
        var a = new int[n];
        int total = 0;
        int to = n + more;
        for (int i = 0; i < to; i++) total += a[i] + i; // stop: past
        return total;
    }

    // The number an array was made with, written before the loop that goes up to it.
    public static int Grown(int n, int more)
    {
        var a = new int[n];
        n += more;
        int total = 0;
        for (int i = 0; i < n; i++) total += a[i] + 1; // stop: grown
        return total;
    }

    // The same, written inside an outer loop: right on the first turn, not on the second.
    public static int Later(int n, int turns)
    {
        var a = new int[n];
        int total = 0;
        for (int r = 0; r < turns; r++)
        {
            for (int i = 0; i < n; i++) total += a[i] + 1; // stop: later
            n++;
        }
        return total;
    }

    // Two arrays made with one number, and a third made after the number changed.
    public static int Twins(int n, int more)
    {
        var a = new int[n];
        var b = new int[n];
        n += more;
        var c = new int[n]; // stop: twins made
        int total = 0;
        for (int i = 0; i < a.Length; i++) { b[i] = i; total += a[i] + b[i] + c[i]; } // stop: twins short
        for (int i = 0; i < c.Length; i++) total += b[i] + 1; // stop: twins
        return total;
    }

    // The array's local written inside the loop that goes over it.
    public static int Swapped(int n, int at)
    {
        var a = new int[n];
        int total = 0;
        for (int i = 0; i < n; i++)
        {
            total += a[i] + 2; // stop: swapped
            if (i == at) a = new int[1];
        }
        return total;
    }

    // The array's local written in an outer loop, after the inner one in the text.
    public static int Shrunk(int n, int turns)
    {
        var a = new int[n];
        int total = 0;
        for (int r = 0; r < turns; r++)
        {
            for (int i = 0; i < n; i++) total += a[i] + 3; // stop: shrunk
            a = new int[n - 1];
        }
        return total;
    }

    // A written index into an array of a written length, and into one put in its place.
    public static int Written(int which)
    {
        var a = new int[4];
        a[0] = 5; a[3] = 7;
        if (which == 1) a = new int[2];
        if (which == 2) return a[4]; // stop: written far
        return a[0] * 10 + a[3]; // stop: written
    }

    // A list gone over by its count while it grows.
    public static int Adds(int n)
    {
        var xs = new List<int>();
        for (int i = 0; i < n; i++) xs.Add(i + 1);
        int total = 0;
        for (int i = 0; i < xs.Count; i++)
        {
            total += xs[i];
            if (xs.Count < n * 2) xs.Add(100);
        }
        return total;
    }

    // A list made shorter under the loop by another name.
    public static int Shorter(int n, int at)
    {
        var xs = new List<int>();
        for (int i = 0; i < n; i++) xs.Add(i + 1);
        var ys = xs;
        int count = xs.Count;
        int total = 0;
        for (int i = 0; i < count; i++)
        {
            total += xs[i]; // stop: shorter
            if (i == at) ys.RemoveAt(0);
        }
        return total;
    }

    static void Trim(List<int> list) { if (list.Count > 2) list.RemoveAt(list.Count - 1); }

    // A list made shorter under the loop by a call, the loop going by its count each turn.
    public static int Trimmed(int n)
    {
        var xs = new List<int>();
        for (int i = 0; i < n; i++) xs.Add(i + 1);
        int total = 0;
        for (int i = 0; i < xs.Count; i++)
        {
            total += xs[i];
            Trim(xs);
        }
        return total * 100 + xs.Count;
    }

    // A list emptied under a loop that goes to a count read before.
    public static int Emptied(int n, int at)
    {
        var xs = new List<int>();
        for (int i = 0; i < n; i++) xs.Add(i + 1);
        int count = xs.Count;
        int total = 0;
        for (int i = 0; i < count; i++)
        {
            if (i == at) xs.Clear();
            total += xs[i]; // stop: emptied
        }
        return total;
    }

    // A list's element written by its index under its own count.
    public static int Doubled(int n)
    {
        var xs = new List<int>();
        for (int i = 0; i < n; i++) xs.Add(i + 1);
        for (int i = 0; i < xs.Count; i++) xs[i] = xs[i] * 2;
        int total = 0;
        foreach (int x in xs) total = total * 3 + x;
        return total;
    }

    // None on the second turn: the first use says nothing of the next.
    public static int Chain(int n, int turns)
    {
        Link? at = null;
        for (int i = 0; i < n; i++) at = new Link(i + 1, at);
        int total = 0;
        for (int i = 0; i < turns; i++)
        {
            total += at!.Value; // stop: chain
            at = at.Next;
        }
        return total;
    }

    // None found out in one arm of an `if` says nothing after it.
    public static int Arm(int which)
    {
        Link? at = which == 0 ? null : new Link(4, null);
        int total = 0;
        if (which == 2) total += at!.Value;
        total += at!.Value * 10; // stop: arm
        return total;
    }

    // Nor on the right of `&&`, which may not have run.
    public static int Right(int which)
    {
        Link? at = which == 0 ? null : new Link(6, null);
        bool big = which == 2 && at!.Value > 5;
        return at!.Value + (big ? 100 : 0); // stop: right
    }

    // Nor in a loop that may not turn once.
    public static int Turns(int turns)
    {
        Link? at = turns < 0 ? new Link(9, null) : null;
        int total = 0;
        for (int i = 0; i < turns; i++) total += at!.Value; // stop: turns in
        return total + at!.Value; // stop: turns
    }

    // Nor in a `try` that stopped before it got there.
    public static int Tried(int which)
    {
        Link? at = which == 1 ? new Link(3, null) : null;
        int total = 0;
        try
        {
            if (which == 2) throw new Halt();
            total += at!.Value; // stop: tried in
        }
        catch (Halt) { total += 50; }
        return total + at!.Value; // stop: tried
    }

    // A local written after it was found not to be none.
    public static int Rewritten(int which)
    {
        Link? at = new Link(2, null);
        int total = at.Value;
        if (which > 0) at = at.Next;
        return total + at!.Value; // stop: rewritten
    }

    // An object's array and a count that is not its length.
    public static int Shelved(int n, int count)
    {
        var shelf = new Shelf(n, count);
        int total = 0;
        for (int i = 0; i < shelf.Count; i++) total += shelf.Items[i] + 1; // stop: shelved
        return total;
    }

    // An index below zero: a loop that starts below, and one that counts down.
    public static int Below(int n, int from)
    {
        var a = new int[n];
        int total = 0;
        for (int i = from; i < a.Length; i++) total += a[i] + 1; // stop: below
        return total;
    }

    public static int Down(int n, int to)
    {
        var a = new int[n];
        int total = 0;
        for (int i = n - 1; i >= to; i--) total += a[i] + i; // stop: down
        return total;
    }

    // By twos, and to one more than the length.
    public static int Steps(int n, int more)
    {
        var a = new int[n];
        int total = 0;
        for (int i = 0; i < a.Length + more; i += 2) total += a[i] + i; // stop: steps
        return total;
    }

    public static int Equal(int n)
    {
        var a = new int[n];
        int total = 0;
        for (int i = 0; i <= a.Length; i++) total += a[i] + i; // stop: equal
        return total;
    }

    // A span over part of an array, and a string's letters.
    public static int Spanned(int n, int cut)
    {
        var a = new int[n];
        for (int i = 0; i < a.Length; i++) a[i] = i + 1;
        Span<int> s = a.AsSpan().Slice(cut); // stop: spanned first
        int total = 0;
        for (int i = 0; i < s.Length; i++) total += s[i];
        s = s.Slice(1); // stop: spanned cut
        for (int i = 0; i < n - cut; i++) total += s[i] * 2; // stop: spanned
        return total;
    }

    public static int Letters(int more)
    {
        string s = "lantern";
        int total = 0;
        for (int i = 0; i < s.Length; i++) total = total * 3 + s[i];
        for (int i = 0; i < 7 + more; i++) total += s[i]; // stop: letters
        return total;
    }

    // A loop inside a loop, each index by its own bound, and by the other's.
    public static int Crossed(int n, int m)
    {
        var a = new int[n];
        var b = new int[m];
        int total = 0;
        for (int i = 0; i < a.Length; i++)
            for (int j = 0; j < b.Length; j++)
            {
                a[i] += j;
                b[j] += i;
                total += a[i] + b[j];
            }
        for (int i = 0; i < a.Length; i++)
            for (int j = 0; j < b.Length; j++)
                total += a[j] + b[i]; // stop: crossed
        return total;
    }

    // A counter of the same name in a loop after, over another array.
    public static int Again(int n, int m)
    {
        var a = new int[n];
        var b = new int[m];
        int total = 0;
        for (int i = 0; i < a.Length; i++) total += a[i] + 1;
        for (int i = 0; i < b.Length; i++) total += a[i] + 2; // stop: again
        return total;
    }

    // An object that never leaves: its fields start at zero at every turn.
    public static int Fresh(int n)
    {
        int total = 0;
        for (int i = 0; i < n; i++)
        {
            var t = new Tally(i);
            t.Add(total & 3);
            t.At.Y += i;
            total += t.Sum();
        }
        return total;
    }

    // Two names for one object: a write through one is read through the other.
    public static int Same(int n)
    {
        var a = new Tally(n);
        var b = a;
        b.N += 5;
        a.Add(2);
        var c = b;
        c.At.Y = 9;
        return a.Sum() * 3 + b.N + c.At.X;
    }

    // A struct copied out of an object's field before the field is written.
    public static int Copied(int n)
    {
        var t = new Tally(n);
        t.At.X = 4;
        Spot before = t.At;
        t.At.X = 8;
        t.Add(1);
        return before.X * 1000 + t.At.X * 10 + before.Y;
    }

    // An object made before a loop and changed in it, and one made in an arm of an `if`.
    public static int Kept(int n)
    {
        var t = new Tally(1);
        int total = 0;
        for (int i = 0; i < n; i++)
        {
            t.Add(i);
            if ((i & 1) == 0)
            {
                var odd = new Tally(i);
                odd.Add(t.N);
                total += odd.Sum();
            }
        }
        return total + t.Sum();
    }

    // An object that leaves by a call that is not folded: it is still one object.
    public static int Left(int n)
    {
        var t = new Tally(n);
        var u = t;
        int deep = t.Deep(3);
        u.N += 1;
        return deep * 1000 + t.N;
    }

    // An object in a list, and one in another object's field.
    public static int Held(int n)
    {
        var all = new List<Tally>();
        var t = new Tally(n);
        all.Add(t);
        t.N += 3;
        var outer = new Tally(1);
        var inner = new Tally(2);
        outer.Other = inner;
        inner.N += 40;
        return all[0].N * 1000 + outer.Other!.N + outer.N;
    }

    // One of two objects, by a condition; and a name given another object later.
    public static int Picked(int which)
    {
        var a = new Tally(1);
        var b = new Tally(2);
        var c = which == 0 ? a : b;
        c.N += 10;
        var d = a;
        d.N += 100;
        d = b;
        d.N += 1000;
        return a.N * 10000 + b.N;
    }

    // An object written in a `try` before it stopped, and a method that leaves early.
    public static int Caught(int which)
    {
        var t = new Tally(which);
        try
        {
            t.N += 10;
            if (which == 1) throw new Halt();
            t.N += 100;
        }
        catch (Halt) { t.N += 1000; }
        int early = t.Early(50);
        return t.N * 10 + early;
    }

    // None where an object's name is: compared, and given none.
    public static int Noned(int which)
    {
        Tally? t = new Tally(which);
        int total = t == null ? 1 : 2;
        var u = new Tally(5);
        Tally? v = u;
        if (which == 1) v = null;
        return total + v!.N; // stop: noned
    }

    // The same name in two blocks, each its own object.
    public static int Twice(int n)
    {
        int total = 0;
        if (n > 0) { var t = new Tally(n); t.Add(1); total += t.Sum(); }
        if (n > 1) { var t = new Tally(n * 2); t.At.Y = 3; total += t.Sum(); }
        for (int i = 0; i < n; i++) { var t = new Tally(i); total += t.N; }
        return total;
    }

    // An object's own array, by a count that is not its length.
    public static int Boxed(int n, int count)
    {
        var shelf = new Shelf(n, count);
        var same = shelf;
        same.Count += 1;
        int total = 0;
        for (int i = 0; i < shelf.Count - 1; i++) total += shelf.Items[i] + 1; // stop: boxed
        return total + same.Items.Length;
    }

    // An array of no elements, and one that is none.
    public static int Nothing(int which)
    {
        int[]? a = which == 0 ? null : new int[which - 1];
        int total = 7;
        for (int i = 0; i < a!.Length; i++) total += a[i] + 1; // stop: nothing
        return total;
    }

    // A static field's array or list read once a loop (`once.rs`): the field written by
    // the loop itself, by a method folded into it, by one that stays a call (a `ref` to a
    // static field the walk refuses), a field that holds none, and a list made shorter by
    // another name.
    static int[] marks = new int[4];
    static int[]? never;
    static List<int> rows = new List<int>();

    static void Swap(int n) { marks = new int[n]; }

    static int Away(int deep)
    {
        if (deep > 0) return Away(deep - 1) + 1;
        marks = new int[1];
        return 0;
    }

    public static int Marked(int n, int at)
    {
        marks = new int[n];
        int total = 0;
        for (int i = 0; i < marks.Length; i++)
        {
            total += marks[i] + i;
            if (i == at) marks = new int[1];
        }
        return total + marks.Length;
    }

    public static int Swapped2(int n, int at)
    {
        marks = new int[n + 2];
        int total = 0;
        for (int i = 0; i < n + 2; i++)
        {
            if (i == at) Swap(1);
            total += marks[i] + i; // stop: swapped2
        }
        return total;
    }

    public static int Far(int n, int at)
    {
        marks = new int[n + 2];
        int total = 0;
        for (int i = 0; i < n + 2; i++)
        {
            if (i == at) total += Away(2);
            total += marks[i] + i; // stop: far
        }
        return total;
    }

    public static int Never(int n)
    {
        int total = 1;
        for (int i = 0; i < n; i++) total += never![i]; // stop: never
        return total;
    }

    public static int Rows(int n, int at)
    {
        rows = new List<int>();
        for (int i = 0; i < n; i++) rows.Add(i * 3);
        var same = rows;
        int total = 0;
        for (int i = 0; i < n; i++)
        {
            total += rows[i]; // stop: rows
            if (i == at) same.Clear();
        }
        return total;
    }

    public static int Marks(int n, int reps)
    {
        marks = new int[n];
        for (int i = 0; i < marks.Length; i++) marks[i] = i * 3 + 1;
        int total = 0;
        for (int r = 0; r < reps; r++)
            for (int i = 0; i < marks.Length; i++) total += marks[i];
        return total;
    }

    // A local the left side of `||` declares, read on the right: the right is not worked out
    // when the left is true, so a field of none is never read (`emit/expr.rs`, `light`).
    public static int Declared(int n)
    {
        Tally? found = n > 0 ? new Tally(n) : null;
        if (found is not Tally held || held.N <= 1) return -1;
        return held.N;
    }
}
