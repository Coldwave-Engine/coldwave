// Queries (`System.Linq`) as the one loop they mean (`Fusion.Linq.cs`), against .NET: what
// each operator gives, and how often and in which order what it is given is asked, over an
// array, a list and a string, with nothing in them, one, and many; a NaN anywhere and both
// zeros in `Min` and `Max`; a sum past the largest `int`; a lambda that stops half way; and
// the loops the refusals say to write for what is no query here.
// Each method gives a whole number or stops where .NET throws. `RunLinq.cs` is .NET's side.
using System;
using System.Collections.Generic;
using System.Linq;
using Coldwave;

public struct Foe { public int Id; public float Hp; public bool Up; }
public class Crate { public int Weight; public string Name = ""; }

public class Odd : Exception { public Odd(string said) : base(said) { } }

[FusionCompile]
public static class Linq
{
    static int[] Ints(int n) { var a = n < 0 ? null! : new int[n]; for (int i = 0; i < n; i++) a[i] = i * 37 % 23 - 9; return a; }
    static List<int> Many(int n) { if (n < 0) return null!; var a = new List<int>(); for (int i = 0; i < n; i++) a.Add(i * 37 % 23 - 9); return a; }
    static Foe[] Foes(int n) { var a = new Foe[n]; for (int i = 0; i < n; i++) a[i] = new Foe { Id = i, Hp = i * 7 % 11 - 2.5f, Up = i % 3 != 0 }; return a; }
    static List<Crate> Crates(int n) { var a = new List<Crate>(); for (int i = 0; i < n; i++) a.Add(new Crate { Weight = i * 5 % 7, Name = "c" + i }); return a; }
    static int Bits(float f) => BitConverter.SingleToInt32Bits(f);
    static int Bits(double d) { long l = BitConverter.DoubleToInt64Bits(d); return (int)(l ^ (l >> 32)); }
    static int Picky(int x) { asks++; if (x == 5) throw new Odd("five"); return x; }
    static int asks;
    static int trace;
    static int Seen(int x) { asks++; trace = trace * 31 + x; return x; }
    static int Told(int answer) { int said = answer * 7919 + asks * 101 + trace; asks = 0; trace = 0; return said; }

    public static int Counts(int n)
    {
        int[] a = Ints(n); // the item's sign, and the row
        return a.Count() * 1000000 + a.Count(x => x > 0) * 10000 + a.Where(x => x > 0).Where(x => x % 2 == 0).Count() * 100 + a.Select(x => x * 2).Count(x => x < 0); // stop: counts
    }
    public static int Listed(int n)
    {
        List<int> a = Many(n);
        return a.Count(x => x > 0) * 10000 + a.Where(x => x > 0).Select(x => x * x).Sum() + a.Select((x, i) => x * i).Sum(); // stop: listed
    }
    public static int Asked(int n, int below)
    {
        int[] a = Ints(n);
        int said = 0;
        if (a.Any()) said |= 1;
        if (a.Any(x => x < below)) said |= 2;
        if (a.All(x => x >= below)) said |= 4;
        if (a.Where(x => x > 0).Any(x => x < below)) said |= 8;
        if (a.Where(x => x > 0).All(x => x < below)) said |= 16;
        if (Many(n).Where(x => x < below).Any()) said |= 32;
        if (Many(n).Any()) said |= 64;
        return said;
    }
    // How often and in which order each is asked.
    public static int Order(int which, int n)
    {
        int[] a = Ints(n);
        List<int> l = Many(n);
        asks = 0;
        trace = 0;
        switch (which)
        {
            case 0: return Told(a.Where(x => Seen(x) > 0).Select(x => Seen(x + 100)).Count());
            case 1: return Told(a.Select(x => Seen(x)).Count());
            case 2: return Told(a.Select(x => Seen(x)).Any() ? 1 : 0);
            case 3: return Told(l.Select(x => Seen(x)).Any() ? 1 : 0);
            case 4: return Told(a.Where(x => Seen(x) > 3).Select(x => Seen(x + 100)).Any() ? 1 : 0);
            case 5: return Told(a.Where(x => Seen(x) > 3).Select(x => Seen(x + 100)).FirstOrDefault());
            case 6: return Told(l.Where(x => Seen(x) > 0).Where(x => Seen(x + 50) % 2 == 0).Sum(x => Seen(x + 100)));
            case 7: return Told(a.Select(x => Seen(x)).Where(x => Seen(x + 50) % 2 == 0).ToList().Count);
            case 8: return Told(a.Any(x => Seen(x) > 5) ? 1 : 0);
            case 9: return Told(l.All(x => Seen(x) < 5) ? 1 : 0);
            case 10: return Told(a.FirstOrDefault(x => Seen(x) > 5));
            case 11: return Told(l.Select(x => Seen(x)).ToArray().Length);
            case 12: return Told(l.Select((x, i) => Seen(x + i)).Any() ? 1 : 0);
            case 13: return Told("abcabc".Select(c => Seen(c)).Any() ? 1 : 0);
            case 14: return Told(a.Where(x => x > 0).Select((x, i) => Seen(x * 10 + i)).Where((x, i) => Seen(i) % 2 == 0).Count());
            case 15: return Told(Bits((float)a.Select(x => (float)Seen(x)).Min()));
            case 16: return Told(a.Select(x => Seen(x)).Select(x => Seen(x + 1000)).First());
            case 17: return Told(Bits(a.Average(x => Seen(x))));
            default: return Told(a.Select(x => Seen(x)).Select(x => Seen(x + 1000)).Any() ? 1 : 0);
        }
    }
    public static int Firsts(int n, int above)
    {
        int[] a = Ints(n);
        return a.FirstOrDefault() * 1000 + a.First(x => x > above) * 100 + Many(n).Where(x => x > above).Select(x => x + 1).First(); // stop: firsts
    }
    public static int Head(int n) => Many(n).First(); // stop: head
    public static int Sums(int n) => Ints(n).Sum() * 31 + Many(n).Sum() + Many(n).Sum(x => x * x) + (int)Ints(n).Select(x => (long)x * 1000000007).Sum();
    // Past the largest and the smallest, on the way or at the end.
    public static int Over(int which)
    {
        int[] a = which switch
        {
            0 => new[] { int.MaxValue, 1 },
            1 => new[] { int.MaxValue, 1, -1 },
            2 => new[] { int.MinValue, -1 },
            3 => new[] { int.MinValue, int.MaxValue, 1 },
            4 => new[] { int.MaxValue, 0, int.MinValue, int.MinValue },
            _ => new[] { int.MaxValue, -1, 1 },
        };
        return a.Sum(); // stop: over
    }
    public static int OverLong(int which) => (int)new[] { long.MaxValue, which, -which }.Sum(); // stop: over long
    public static int OverBy(int n, int by) => Ints(n).Sum(x => x * by); // stop: over by
    public static int Floats(int n)
    {
        Foe[] a = Foes(n);
        float sum = a.Sum(x => x.Hp * 0.1f);
        double wide = a.Select(x => x.Hp * 0.1).Sum();
        return Bits(sum) ^ Bits(wide) * 31 ^ Bits(a.Where(x => x.Up).Sum(x => x.Hp / 3f));
    }
    public static int Means(int which, int n)
    {
        if (which == 0) return Bits(Ints(n).Average()); // stop: mean
        if (which == 1) return Bits(Foes(n).Average(x => x.Hp * 0.1f)); // stop: mean of floats
        if (which == 2) return Bits(Many(n).Where(x => x > 100).Average()); // stop: mean of none
        if (which == 3) return Bits(Many(n).Where(x => x > 0).Average(x => x * 0.1)); // stop: mean of doubles
        return Bits(Ints(n).Average(x => (long)x * 1000003)); // stop: mean of longs
    }
    public static int Least(int n) => Ints(n).Min() * 100 + Many(n).Min(x => x * x % 13); // stop: least
    public static int Most(int n) => Ints(n).Max() * 100 + Many(n).Where(x => x < 5).Max(); // stop: most
    // A NaN of each kind, both zeros and both infinities, in every order.
    static float Of(int k) => k switch { 0 => 0f, 1 => -0f, 2 => 1f, 3 => -1f, 4 => float.NaN, 5 => BitConverter.Int32BitsToSingle(0x7fc01234), 6 => float.PositiveInfinity, _ => float.NegativeInfinity };
    public static int Ends(int which, int code)
    {
        var a = new float[4];
        for (int i = 0; i < 4; i++) { a[i] = Of(code & 7); code >>= 3; }
        return which switch
        {
            0 => Bits(a.Min()),
            1 => Bits(a.Max()),
            2 => Bits(a.Select(x => (double)x).Min()),
            3 => Bits(a.Max(x => (double)x)),
            4 => Bits(a.Where(x => x != 1f).Min()), // stop: ends least
            _ => Bits(a.Where(x => x != 1f).Max()), // stop: ends most
        };
    }
    public static int Made(int n)
    {
        int[] a = Ints(n);
        int[] twice = a.Select(x => x * 2).ToArray();
        List<int> some = a.Where(x => x > 0).ToList();
        int[] few = Many(n).Where((x, i) => (x + i) % 3 == 0).Select(x => x + 1).ToArray();
        int[] same = a.ToArray();
        List<int> also = Many(n).ToList();
        some.Add(5);
        if (n > 0) same[0] = 77;
        int sum = twice.Length + some.Count * 3 + few.Length * 5 + also.Count;
        foreach (int x in twice) sum = sum * 31 + x;
        foreach (int x in some) sum = sum * 31 + x;
        foreach (int x in few) sum = sum * 31 + x;
        foreach (int x in same) sum = sum * 31 + x;
        foreach (int x in a) sum = sum * 31 + x;
        return sum;
    }
    public static int Objects(int n)
    {
        List<Crate> all = Crates(n);
        Crate? heavy = all.FirstOrDefault(c => c.Weight > 5);
        string names = "";
        foreach (string name in all.Where(c => c.Weight % 2 == 1).Select(c => c.Name)) names += name;
        return all.Where(c => c.Weight > 2).Sum(c => c.Name.Length) * 1000 + (heavy == null ? -1 : heavy.Weight) + names.Length * 7 + all.Select(c => c.Weight).Where(w => w > 1).ToList().Count;
    }
    // A `foreach` over a query sees what its body does to a name the lambda reads, goes on and stops.
    public static int Gone(int n, int limit)
    {
        int[] a = Ints(n);
        int sum = 0;
        foreach (int x in a.Where(x => x < limit).Select(x => x + limit))
        {
            if (x == 3) continue;
            if (sum > 60) break;
            sum = sum * 3 + x;
            limit--;
        }
        foreach (var x in from one in Many(n) where one > limit select one * one) sum += x;
        return sum;
    }
    // One query inside another, two lambdas of one name, and a name of the method's.
    public static int Inside(int n, int k)
    {
        int[] a = Ints(n);
        List<int> b = Many(n / 2);
        int x = k;
        int both = a.Count(one => b.Any(other => other == one + x));
        int most = a.Where(one => one > k).Select(one => b.Where(two => two < one).Sum(two => two + one)).Sum();
        int last = a.Select(one => { return one + x; }).Sum();
        int moved = a.Select(one => one + b.Exists(two => two == one).GetHashCode()).Sum();
        return both * 10000 + most + last * 7 + moved;
    }
    // Stops half way, and what was seen before it did.
    public static int Half(int n)
    {
        int[] a = Ints(n);
        asks = 0;
        try
        {
            return a.Select(x => Picky(x)).Sum() + a.Count(x => Picky(x + 1) > 0);
        }
        catch (Odd)
        {
            return -asks;
        }
    }
    public static int Halfway(int n) =>
        Ints(n)
            .Where(x => x != 0)
            .Select(x => 100 / (x - 5)) // stop: halfway
            .Sum();
    // C# finds a span's own `Min` for an array and a span.
    public static int Spans(int n) { ReadOnlySpan<int> a = Ints(n).AsSpan(); return a.Min() * 100 + a.Max(); } // stop: spans
    public static int Letters(int n) => "the quick brown fox".Count(c => c > 'a' + n) * 100 + "the quick brown fox".Where(c => c != ' ').Select(c => c - 'a').Max();
    // What the refusals say to write for what is no loop (`NoQuery`), each for its operator.
    public static int Instead(int which, int n)
    {
        Foe[] a = Foes(n);
        int[] xs = Ints(n);
        List<int> many = Many(n);
        int sum = 0;
        switch (which)
        {
            case 0: // OrderBy
                var list = a.ToList();
                list.Sort((x, y) => x.Hp != y.Hp ? x.Hp.CompareTo(y.Hp) : x.Id.CompareTo(y.Id));
                foreach (Foe one in list) sum = sum * 31 + one.Id;
                return sum;
            case 1: // GroupBy
                var groups = new Dictionary<int, List<Foe>>();
                foreach (Foe one in a)
                {
                    int key = one.Id % 3;
                    if (!groups.TryGetValue(key, out List<Foe>? group)) groups[key] = group = new List<Foe>();
                    group.Add(one);
                }
                foreach (var pair in groups) sum = sum * 31 + pair.Key + pair.Value.Count * 7;
                return sum;
            case 2: // Join
                var by = new Dictionary<int, Foe>();
                foreach (Foe one in a) by[one.Id] = one;
                foreach (int x in xs) if (by.TryGetValue(x, out Foe met)) sum = sum * 31 + Bits(met.Hp);
                return sum;
            case 3: // Distinct
                var seen = new HashSet<int>();
                return many.Where(x => seen.Add(x % 5)).Sum() * 100 + seen.Count;
            case 4: // MinBy
                Foe best = a[0]; // stop: the weakest of none
                foreach (Foe one in a) if (one.Hp < best.Hp) best = one;
                return best.Id;
            case 5: return xs.Where((x, i) => i < 3).Sum() * 1000 + many.Where((x, i) => i >= 3).Sum(); // Take, Skip
            case 6: return xs.Any(x => x == 5) ? 1 : 0; // Contains
            case 7: return xs[^1] * 100 + many[many.Count - 1]; // Last // stop: the last of none
            default: // Range
                for (int i = 0; i < n; i++) sum += i * i;
                return sum;
        }
    }
    // A lambda that gives its own parameter another value.
    public static int Own(int n) => Ints(n).Select(x => x += 3).Sum() + Ints(n).Sum();
}
