// The script's own generics, one copy for each list of types they are used with, and
// `Dictionary<TKey, TValue>` of `int`, `long` and `string` keys, against .NET. Every method
// of `Gen` takes and gives whole numbers, so that node and .NET can be held to each other
// call by call (`RunGeneric.cs` is .NET's side). No method is marked: every one is tried.
using System;
using System.Collections.Generic;
using System.Numerics;

public struct Pt : IComparable<Pt>, IEquatable<Pt>
{
    public int X, Y;
    public Pt(int x, int y) { X = x; Y = y; }
    public int CompareTo(Pt other) => X != other.X ? X.CompareTo(other.X) : Y.CompareTo(other.Y);
    public bool Equals(Pt other) => X == other.X && Y == other.Y;
}

public struct Pair<T> where T : struct
{
    public T A, B;
    public Pair(T a, T b) { A = a; B = b; }
    public void Swap() { T t = A; A = B; B = t; }
    public readonly T First() => A;
}

public sealed class Pile<T>
{
    T[] items = new T[2];
    int count;
    public int Count => count;
    public void Push(T item)
    {
        if (count == items.Length)
        {
            var more = new T[count * 2];
            Array.Copy(items, more, count);
            items = more;
        }
        items[count++] = item;
    }
    public T Pop()
    {
        count--;
        T item = items[count];
        return item;
    }
    public T Peek(int back) => items[count - 1 - back];
}

public sealed class Cell
{
    public int Value;
    public Cell(int value) { Value = value; }
}

public sealed class Ledger
{
    readonly Dictionary<string, int> totals = new Dictionary<string, int>();
    public void Note(string who, int amount)
    {
        totals.TryGetValue(who, out int had);
        totals[who] = had + amount;
    }
    public int Sum()
    {
        int sum = 0;
        foreach (var (who, total) in totals) sum = sum * 7 + total + who.Length;
        return sum;
    }
}

public static class Many<T>
{
    public static T[] Of(T item, int n)
    {
        var all = new T[n];
        for (int i = 0; i < n; i++) all[i] = item;
        return all;
    }
}

public static class Gen
{
    static T Max<T>(T a, T b) where T : IComparable<T> => a.CompareTo(b) >= 0 ? a : b;

    static T Sum<T>(T[] all) where T : INumber<T>
    {
        T total = T.Zero;
        foreach (T one in all) total += one;
        return total;
    }

    static int IndexOf<T>(T[] all, T wanted) where T : IEquatable<T>
    {
        for (int i = 0; i < all.Length; i++)
            if (all[i].Equals(wanted)) return i;
        return -1;
    }

    static (A, B) Both<A, B>(A a, B b) => (a, b);

    static int Count<T>(T[] all, int at) => at == all.Length ? 0 : 1 + Count(all, at + 1);

    static Pair<T> Twice<T>(T one) where T : struct
    {
        var pair = new Pair<T>(one, default);
        pair.Swap();
        pair.A = one;
        return pair;
    }

    static List<T> Filled<T>(T item, int n)
    {
        var all = new List<T>();
        for (int i = 0; i < n; i++) all.Add(item);
        return all;
    }

    static T? FirstOrNone<T>(List<T> all) where T : class => all.Count == 0 ? null : all[0];

    public static int Maxes(int a, int b)
    {
        long wide = Max(a * 3000000000L, (long)b);
        float f = Max(float.NaN, (float)b) + Max((float)a, float.NaN);
        double d = Max(-0.0, 0.0);
        Pt p = Max(new Pt(a, 1), new Pt(a, b));
        return Max(a, b) * 7 + (int)(wide % 1000) + (int)f + (int)(1 / (d == 0 ? 1 : d)) + p.Y * 100 + Max('a', 'b');
    }

    public static long Sums(int n)
    {
        var whole = new int[n];
        var wide = new long[n];
        var single = new float[n];
        for (int i = 0; i < n; i++)
        {
            whole[i] = i * i;
            wide[i] = i * 4000000000L;
            single[i] = i * 0.1f;
        }
        return Sum(whole) + Sum(wide) + (long)(Sum(single) * 1000) + (long)Sum(new double[] { 0.25, 1.5 });
    }

    public static int Found(int n)
    {
        var all = new int[n];
        for (int i = 0; i < n; i++) all[i] = i * 5 % 11;
        var points = new Pt[] { new Pt(1, 2), new Pt(n, 3), new Pt(4, n) };
        var words = new string[] { "a", "bb", n.ToString() };
        return IndexOf(all, 3) * 1000 + IndexOf(points, new Pt(n, 3)) * 100 + IndexOf(words, "7") * 10 + IndexOf(new long[] { 5L }, 6L);
    }

    public static int Pairs(int a)
    {
        var p = new Pair<int>(a, 7);
        p.Swap();
        var q = Twice(2.5f);
        var both = Both(a, (long)a * 2);
        var named = Both("x", new Pt(a, a));
        return p.A * 10 + p.B + (int)(q.A * 4) + (int)q.B + p.First() * 1000 + (int)both.Item2 * 3 + named.Item1.Length + named.Item2.Y + Count(new int[a], 0);
    }

    public static long Piles(int n)
    {
        var whole = new Pile<long>();
        var points = new Pile<Pt>();
        var words = new Pile<string>();
        var cells = new Pile<Cell>();
        for (int i = 0; i < n; i++)
        {
            whole.Push(i * 3L);
            points.Push(new Pt(i, -i));
            words.Push("w" + i);
            cells.Push(new Cell(i * i));
        }
        long total = points.Peek(1).Y + words.Peek(0).Length + cells.Peek(2).Value;
        while (whole.Count > 0) total = total * 3 + whole.Pop();
        return total;
    }

    public static int Lists(int n)
    {
        var cells = Filled(new Cell(n), 3);
        cells[0].Value++;
        var none = FirstOrNone(new List<Cell>());
        var some = FirstOrNone(cells);
        var points = Many<Pt>.Of(new Pt(n, 2), 4);
        return Filled(n, 5).Count + cells[2].Value + (none == null ? 100 : 0) + some!.Value * 1000 + points.Length + points[3].X;
    }

    // Where .NET throws inside a generic, Fusion stops on the same line.
    public static int Emptied(int n)
    {
        var pile = new Pile<int>();
        pile.Push(n);
        return pile.Pop() + pile.Pop();
    }

    public static int Ints(int n)
    {
        var d = new Dictionary<int, int>();
        for (int i = 0; i < n; i++) d[i * 7 % 13 - 6] = i;
        d.Remove(3);
        d.Remove(-6);
        d.Add(100, 1);
        d[101] = 2;
        d[3] = 9;
        d[100] += 5;
        d[101]++;
        int hash = 0;
        foreach (var pair in d) hash = hash * 31 + pair.Key * 3 + pair.Value;
        return hash + d.Count * 1000 + (d.ContainsKey(3) ? 1 : 0) + (d.ContainsKey(-6) ? 2 : 0) + (d.TryAdd(3, 4) ? 4 : 0) + (d.TryAdd(55, 4) ? 8 : 0);
    }

    public static long Longs(int n)
    {
        var d = new Dictionary<long, long>(n);
        for (int i = 0; i < n; i++) d.Add(i * 5000000011L - 7, i);
        for (int i = 0; i < n; i += 3) d.Remove(i * 5000000011L - 7);
        for (int i = 0; i < n; i += 2) d[-i * 9000000000L] = i * 2;
        long hash = 0;
        foreach (long key in d.Keys) hash = hash * 17 + key % 1000;
        foreach (long value in d.Values) hash = hash * 13 + value;
        return hash + d.Count;
    }

    public static int Texts(int n)
    {
        var d = new Dictionary<string, Pt> { { "one", new Pt(1, 1) }, { "two", new Pt(2, 2) } };
        for (int i = 0; i < n; i++) d["k" + i % 7] = new Pt(i, i * 2);
        d.Remove("k3");
        d.Remove("one");
        d.Add("k3", new Pt(-1, -1));
        int hash = 0;
        foreach (var (key, point) in d) hash = hash * 31 + key.Length * 100 + key[key.Length - 1] + point.X * 7 + point.Y;
        bool got = d.TryGetValue("two", out Pt two);
        Pt missing = new Pt(5, 5);
        bool gotNot = d.TryGetValue("three", out missing);
        d.TryGetValue("k1", out _);
        return hash + (got ? two.Y * 1000 : 0) + (gotNot ? 1 : 0) + missing.X * 10000 + d.Count;
    }

    public static int Objects(int n)
    {
        var d = new Dictionary<int, Cell>();
        for (int i = 0; i < n; i++) d[i % 4] = new Cell(i);
        d[2].Value += 10;
        var words = new Dictionary<long, string>();
        for (int i = 0; i < n; i++) words[i] = "v" + (i * i);
        var ledger = new Ledger();
        for (int i = 0; i < n; i++) ledger.Note(i % 3 == 0 ? "ann" : "bo", i);
        int hash = 0;
        foreach (Cell cell in d.Values) hash = hash * 5 + cell.Value;
        foreach (var pair in words) hash = hash * 3 + pair.Value.Length + (int)pair.Key;
        return hash + ledger.Sum() * 7 + Gather(d);
    }

    static int Gather(Dictionary<int, Cell> cells)
    {
        int sum = 0;
        foreach (int key in cells.Keys) sum += key * cells[key].Value;
        return sum;
    }

    // Many adds, removes and clears in an order a seed gives: .NET's order of going over
    // the entries after each, which depends only on what was added and removed.
    public static int Churn(int seed, int n)
    {
        var dice = new Random(seed);
        var d = new Dictionary<int, int>();
        int hash = 0;
        for (int i = 0; i < n; i++)
        {
            int key = dice.Next(0, 64), what = dice.Next(0, 100);
            if (what < 55) d[key] = i;
            else if (what < 90) d.Remove(key);
            else if (what < 92) d.Clear();
            else d.TryAdd(key + 64, i);
            if (i % 37 == 0)
                foreach (var pair in d) hash = hash * 31 + pair.Key * 7 + pair.Value;
        }
        foreach (var pair in d) hash = hash * 31 + pair.Key;
        return hash + d.Count;
    }

    public static int Words(int seed, int n)
    {
        var dice = new Random(seed);
        var d = new Dictionary<string, int>();
        int hash = 0;
        for (int i = 0; i < n; i++)
        {
            string key = "w" + dice.Next(0, 40);
            if (dice.Next(0, 3) == 0) d.Remove(key);
            else if (d.TryGetValue(key, out int count)) d[key] = count + 1;
            else d.Add(key, 1);
        }
        foreach (var pair in d) hash = hash * 31 + pair.Value * 1000 + pair.Key.Length + pair.Key[pair.Key.Length - 1];
        return hash + d.Count;
    }

    // Giving a key a new value, removing one and clearing do not stop a `foreach`.
    public static int Changing(int n)
    {
        var d = new Dictionary<int, int>();
        for (int i = 0; i < n; i++) d[i] = i;
        int hash = 0;
        foreach (var pair in d)
        {
            d[pair.Key] = pair.Value + 100;
            hash = hash * 7 + pair.Value + d[pair.Key];
            if (pair.Key == 2) d.Remove(3);
        }
        foreach (var pair in d)
            if (pair.Key == 1) d.Clear();
        return hash + d.Count;
    }

    public static int Missing(int n)
    {
        var d = new Dictionary<int, int> { [1] = 2 };
        return d[n];
    }

    public static int Doubled(int n)
    {
        var d = new Dictionary<int, int>();
        d.Add(n, 1);
        d.Add(1, 2);
        return d.Count;
    }

    public static int Grown(int n)
    {
        var d = new Dictionary<int, int> { [1] = 1, [2] = 2 };
        foreach (var pair in d) d[pair.Key + n] = 0;
        return d.Count;
    }

    public static int Nameless(int n)
    {
        var d = new Dictionary<string, int>();
        string? key = n > 0 ? "k" : null;
        d[key!] = 1;
        return d.Count;
    }

    public static int Sized(int n)
    {
        var d = new Dictionary<int, int>(n - 5);
        return d.Count;
    }

    static int Order<T>(T a, T b) where T : IComparable<T> => a.CompareTo(b);

    // A `char`'s and a `byte`'s `CompareTo` is how far apart the two are; any other number's is -1, 0 or 1.
    public static int Apart(int a, int b)
        => ((char)a).CompareTo((char)b) * 1000 + ((byte)a).CompareTo((byte)b) * 7 + Order((char)a, (char)b) + Order((byte)a, (byte)b) * 3
            + Order(a, b) * 100000 + Max((char)a, (char)b) + Max((byte)a, (byte)b);

    // Two instances the trees keep in one kind of number, a `byte`'s and a `uint`'s, are two functions.
    public static int Alike(int a, int b) => Order((byte)a, (byte)b) * 1000 + Order((uint)a, (uint)b);

    static int Tells<T>(T one) where T : ITold => one.Tell();

    static int Kind<T>(Told? one) where T : Told => (one is T ? 1 : 0) + (one as T == null ? 2 : 0);

    // A generic over classes above classes: the call through the constraint is chosen by the object's class.
    public static int Tolds(int which, int n)
    {
        Told one = which == 0 ? new Loud { N = n } : new Told { N = n };
        return Tells(one) * 100 + Tells(new Loud { N = n }) * 10 + Kind<Loud>(one) + Tells<ITold>(one);
    }

    static int Dropped(Dictionary<int, int> d, int key) => d.Remove(key) ? 3 : 1;

    static int Told(Dictionary<int, int> d)
    {
        int hash = d.Count;
        foreach (var (key, value) in d) hash = hash * 31 + key * 7 + value;
        return hash;
    }

    // A value given a key right after the key was looked up, where the slot found is still the
    // key's, and each way it is not: the key or the dictionary is another by then, the look-up
    // wrote the key, or what is given takes a key out or puts one in.
    public static int Looked(int seed, int n)
    {
        var random = new System.Random(seed);
        var d = new Dictionary<int, int>();
        var other = new Dictionary<int, int>();
        var words = new Dictionary<string, int>();
        var kept = new Tally();
        int hash = 0;
        for (int i = 0; i < n; i++)
        {
            int key = random.Next(24), from = key;
            switch (random.Next(14))
            {
                case 0: d.TryGetValue(key, out int had); d[key] = had + 1; break;
                case 1: if (d.TryGetValue(key, out int here)) d[key] = here + 2; else d[key] = 5; break;
                case 2: if (!d.ContainsKey(key)) d[key] = i; break;
                case 3: if (!d.TryGetValue(key, out int none)) { d[key] = none - 1; hash++; } else { d[key] = none * 3; } break;
                case 4: bool there = d.ContainsKey(key); d[key] = there ? i : -i; break;
                case 5: if (d.ContainsKey(key)) d[key] += 4; break;
                case 6: if (d.ContainsKey(key)) d[key]++; break;
                // The key is another one by then.
                case 7: d.TryGetValue(key, out int first); key++; d[key] = first; break;
                case 8: d.TryGetValue(key, out key); d[key] = 8; break;
                // The dictionary is.
                case 9: d.TryGetValue(key, out int one); other[key] = one + 9; break;
                // What is given, or added, takes the key out, or a statement between does.
                case 10: d.TryGetValue(key, out int gone); d[key] = gone + Dropped(d, key); break;
                case 11: if (d.ContainsKey(key)) d[key] += Dropped(d, key); break;
                case 12: d.TryGetValue(key, out int late); d.Remove(key); d[key] = late + 12; break;
                default: d.Remove(key); d.Remove(key + 5); break;
            }
            kept.Count(from, key);
            string word = "w" + (from % 9);
            words.TryGetValue(word, out int said);
            words[word] = said * 3 + i;
            if (i % 50 == 49) hash = hash * 31 + Told(d) + Told(other) * 3 + Told(kept.Held) * 5;
        }
        foreach (var (word, said) in words) hash = hash * 31 + word[1] + said;
        return hash;
    }

    // A generic made inside another's instance: its fields' own values are written for the types bound there.
    public static int Racks(int n)
    {
        var shelf = new Rack<int>().Make();
        shelf.Held.Push(n);
        return shelf.Held.Pop() + shelf.Spare + shelf.Last;
    }
}

// A dictionary found from `this`.
public sealed class Tally
{
    public readonly Dictionary<int, int> Held = new Dictionary<int, int>();
    public void Count(int key, int more)
    {
        Held.TryGetValue(key, out int had);
        Held[key] = had + more;
    }
}
public interface ITold { int Tell(); }
public class Told : ITold { public int N; public virtual int Tell() => N; }
public sealed class Loud : Told { public override int Tell() => N * 3; }
public sealed class Shelf<T> { public Pile<T> Held = new Pile<T>(); public int Spare = 3; public T Last = default!; }
public sealed class Rack<T> { public Shelf<T> Make() => new Shelf<T>(); }
