// Functions inside methods and delegates against .NET: a local function, a lambda, and a
// method, a local function or a lambda given where a delegate is wanted. Each method is
// called in turn and gives a whole number, or stops where .NET throws.
// `RunLift.cs` is .NET's side, `flow.mjs` node's.
using System;
using System.Collections.Generic;
using Coldwave;

public delegate int Op(int a, int b);
public class Oops : Exception { public Oops(string message) : base(message) { } }

[FusionCompile]
public class Scaler
{
    public int By;
    public Func<int, int> Kept = null!;
    public Scaler(int by) { By = by; }
    public int Scale(int x) => x * By;
    // A lambda that uses `this`.
    public Func<int, int> Shifted(int shift) => x => x * By + shift;
}

[FusionCompile]
public static class Lift
{
    static int trail;
    static int Note(int digit) { trail = trail * 10 + digit; return digit; }
    public static int Trail() { int was = trail; trail = 0; return was; }

    // What a function inside only reads is handed to it at each call.
    public static int Mixed(int a, int b)
    {
        int k = a + 1;
        int C(int shift) => ((a >> shift) & 15) * k + ((b >> shift) & 15);
        k = k * 2;
        return (C(8) << 8) | (C(4) << 4) | C(0);
    }

    // What a call gives is worked out before the function reads the method's names.
    static bool Halved(int n, out int half) { half = n / 2; return n % 2 == 0; }
    public static int Ordered(int n)
    {
        int k = n, half = 0;
        int Plus(int a) => a * 100 + k;
        int With(bool even) => (even ? 1000 : 2000) + half;
        return Plus(k++) * 10000 + With(Halved(k, out half));
    }

    // What it writes is the method's own name, changed where it is.
    public static int Counted(int n)
    {
        int count = 0, most = n;
        void More(int by) { count += by; if (count > 5) most--; }
        int done = 0;
        for (int i = 0; i < most; i++) { More(i); done++; }
        return count * 100 + done * 10 + most;
    }

    // A parameter written inside, a function that calls itself, and one inside another.
    public static int Deep(int n)
    {
        int Fact(int k) => k <= 1 ? 1 : k * Fact(k - 1);
        int Outer(int by)
        {
            int Inner(int more) { n += more; return n * by; }
            return Inner(1) + Inner(2);
        }
        return Outer(2) * 1000 + Fact(n);
    }

    static (double X, double Y) Turned(double at, double reach)
    {
        (double X, double Y) Tip(double by) => (at + reach * by, at - reach * by);
        var here = Tip(0.5);
        var there = Tip(2);
        return (here.X + there.X, here.Y - there.Y);
    }

    public static int Tipped(int n)
    {
        var (x, y) = Turned(n, 4);
        return (int)(x * 10 + y);
    }

    static int Apply(Func<int, int> with, int to) => with(to);
    static int Both(Op with, int a, int b) => with(a, b) + with(b, a);
    static int Twice(int x) => x * 2;
    static int Less(int a, int b) => a - b;

    // A lambda, a method and a function inside, each given where a delegate is wanted.
    public static int Given(int n)
    {
        int Thrice(int x) => x * 3 + n;
        return Apply(x => x + 1, n) * 10000 + Apply(Twice, n) * 100 + Apply(Thrice, n);
    }

    public static int Named(int n) => Both(Less, n, 3) * 100 + Both((a, b) => a * 10 + b, n, 3);

    // A delegate reads a name when it is called, not when it was made; and writes it.
    public static int Later(int n)
    {
        int k = 1, sum = 0;
        Func<int, int> add = x => x + k;
        Action<int> keep = x => sum += x * k;
        k = 10;
        keep(n);
        k = 100;
        keep(1);
        return add(n) * 1000 + sum;
    }

    // Each turn of a loop has a name of its own.
    public static int Turns(int n)
    {
        var all = new List<Func<int>>();
        for (int i = 0; i < n; i++)
        {
            int own = i * 10;
            all.Add(() => own++);
        }
        int sum = 0;
        foreach (Func<int> one in all) sum += one() + one();
        return sum;
    }

    static Func<int, int> Adder(int by) => x => x + by;
    static Func<int, int> Chosen(int which) => which == 0 ? null! : which == 1 ? Twice : Adder(which);

    // A delegate a method gives back, called after the method has ended; and none.
    public static int Made(int which) => Chosen(which)(Note(4) * 10);

    public static int Asked(int which)
    {
        Func<int, int> made = Chosen(which);
        if (made == null) return -1;
        return made != null ? made(5) : -2;
    }

    // In an object's field, in an array, and a method of an object.
    public static int Held(int n)
    {
        var scaler = new Scaler(n);
        scaler.Kept = scaler.Shifted(7);
        var all = new Func<int, int>[] { scaler.Scale, scaler.Kept, Twice, x => -x };
        int sum = 0;
        for (int i = 0; i < all.Length; i++) sum = sum * 10 + all[i](i + 1);
        scaler.By = 0;
        return sum * 100 + all[0](9) + all[1](9);
    }

    // What a delegate throws is its caller's to catch; a `finally` inside a lambda runs.
    public static int Thrown(int n)
    {
        Func<int, int> risky = x =>
        {
            try { if (x < 0) throw new Oops($"below: {x}"); return 100 / x; }
            finally { Note(1); }
        };
        try { return Apply(risky, n); }
        catch (Oops) { return -1; }
    }

    // A loop's end that a function inside moves is read each time round.
    public static int Moved(int n)
    {
        int end = n, turns = 0;
        Action shorten = () => end--;
        for (int i = 0; i < end; i++) { shorten(); turns++; }
        return turns * 10 + end;
    }

    // A `for`'s own name is one for the whole loop: a delegate made in it reads it as it is
    // when called, and may write it.
    public static int Shared(int n)
    {
        var all = new List<Func<int>>();
        int sum = 0;
        for (int i = 0; i < n; i++)
        {
            all.Add(() => i * 10);
            Action skip = () => i++;
            if (i == 1) skip();
            sum += all[0]();
        }
        foreach (Func<int> one in all) sum += one();
        foreach (int each in new[] { 1, 2, 3 }) all.Add(() => each + n);
        return sum * 100 + all[all.Count - 1]() + all[all.Count - 3]();
    }

    // A lambda inside a lambda: the inner one's name is the outer one's own, made each call.
    public static int Within(int n)
    {
        Func<int, Func<int>> counter = from => { int at = from; return () => at++ + n; };
        Func<int> one = counter(n), two = counter(10);
        return one() * 10000 + one() * 100 + two() + two();
    }

    static double Along(Func<double, double, (double X, double Y)> at, double by)
    {
        var (x, y) = at(by, 2);
        return x * 100 + y;
    }

    public static int Framed(int n)
    {
        double lift = n;
        return (int)Along((x, y) => (x + lift, y * lift), 3);
    }

    // ---- Handed to .NET's library: `Sort`, `RemoveAll`, `FindIndex`, `Find` and `Exists`
    // take a lambda and a delegate kept in a name as they take a method named in the call.
    static int Digits(List<int> xs)
    {
        int sum = xs.Count;
        foreach (int x in xs) sum = sum * 10 + x;
        return sum;
    }
    static int Threes(int a, int b) { if (a == 3 || b == 3) throw new Oops("three"); return a.CompareTo(b); }
    static int Shares(int a, int b) => (100 / a).CompareTo(100 / b);

    // A lambda that counts its calls and reads the method's own name: .NET's sort asks in its order.
    public static int Sorted(int n)
    {
        var xs = new List<int> { 5, 1, n, 2, 4 };
        int calls = 0;
        xs.Sort((a, b) => { calls++; return (b + n).CompareTo(a + n); });
        return Digits(xs) * 100 + calls;
    }

    // A delegate kept in a name, one that is none, and lambdas where they are handed.
    public static int Sought(int n)
    {
        var xs = new List<int> { 5, 1, n, 2, 4, 3 };
        Predicate<int> low = n > 5 ? null! : x => x < n;
        int found = xs.FindIndex(x => x == n) * 10 + (xs.Exists(low) ? 1 : 0);
        int gone = xs.RemoveAll(low);
        Comparison<int> back = (a, b) => b - a;
        xs.Sort(back);
        var all = xs.ToArray();
        Array.Sort(all, (a, b) => a - b);
        return (Digits(xs) * 10 + gone) * 100 + found + all[0] * 1000000 + xs.Find(x => x > n);
    }

    // What comparing throws, .NET's sort catches and throws its own for, from the line of
    // the sort: no `catch` of the script's takes it, whatever compared. What a predicate
    // throws is the script's to catch, with the list as `RemoveAll` had left it.
    public static int Compared(int n, int how)
    {
        var xs = new List<int> { 5, 1, n, 2, 4 };
        try
        {
            if (how == 0) xs.Sort(Threes);
            if (how == 1) xs.Sort((a, b) => a == 3 ? throw new Oops("lambda") : a.CompareTo(b));
            if (how == 2) Array.Sort(xs.ToArray(), Shares);
            if (how == 3) return xs.RemoveAll(x => x == 3 ? throw new Oops("asked") : x < 3);
        }
        catch (Oops) { return -Digits(xs); }
        return Digits(xs);
    }

    // The same of a struct's own `CompareTo`, sorted and searched.
    public static int Ranked(int n, int how)
    {
        var ranks = new List<Rank> { new Rank { Key = 5 }, new Rank { Key = n }, new Rank { Key = 1 } };
        try
        {
            if (how == 0) ranks.Sort();
            else return Array.BinarySearch(new[] { new Rank { Key = 1 }, new Rank { Key = n }, new Rank { Key = 5 } }, new Rank { Key = 5 });
        }
        catch (Oops) { return -1; }
        return ranks[0].Key * 100 + ranks[1].Key * 10 + ranks[2].Key;
    }
}

[FusionCompile]
public struct Rank : IComparable<Rank>
{
    public int Key;
    public int CompareTo(Rank other) { if (Key == 3) throw new Oops("rank"); return Key.CompareTo(other.Key); }
}
