// A second outside reading, against .NET: what a method had written through a
// `ref`, an `out` or its own struct when it threw, seen by the `catch` and the `finally`
// that take what it threw; a place found before the value that goes into it is worked out
// (`a[i] = (i = 1)`, `(i, a[i]) = (1, 42)`, `xs[i] += (i = 1)` as a value); a string's
// `Equals` called on none; `Find` reading its place again; a method handed to `RemoveAll`
// that throws while a `foreach` goes over the list. Every method takes and gives whole
// numbers (`RunSound2.cs` is .NET's side); none is marked. What the same reading found
// that Fusion now refuses is in `refuse/` (`in-shared.cs`, `in-own-field.cs`,
// `throw-static.cs`, `list-find-changes.cs`,
// `list-sort-changes.cs`, `list-order-changes.cs`, `apart-dictionary.cs`).
using System;
using System.Collections.Generic;

public class Oops : Exception { }
public class Worse : Exception { }
public class Crate { public int V; public Tally T; }
public class Spot { public int X, Y; }
public struct Pt { public int X, Y; }
public struct Tally
{
    public int N;
    public void Bump(int by) { N += by; if (by > 5) throw new Oops(); }
    public void Twice(int by) { Bump(1); Bump(by); }
    public Tally(int n, int fail) { N = n; if (fail > 0) throw new Oops(); }
}
public class Calm { public int Hp; public virtual bool Dead() => Hp <= 0; }
public class Calmer : Calm { public override bool Dead() => Hp <= 1; }

public static class Held
{
    // What a method wrote before it threw is the caller's to see: by `ref`, by `out`
    // (written or not yet), through a method between, however deep, in a loop.
    static void Set(ref int n) { n = 7; throw new Oops(); } // stop: set
    static void Put(out int n, int k) { if (k == 0) throw new Oops(); n = 7; if (k == 1) throw new Oops(); n = 8; }
    static int Both(ref int a, out int b, int k) { a += 10; b = a; if (k > 0) throw new Oops(); return a + b; }
    static void Deep(ref int n, int depth) { n++; if (depth == 0) throw new Oops(); Deep(ref n, depth - 1); n += 100; }
    static void Outer(ref int n) { n += 1; Set(ref n); n += 1000; }
    static int Index(ref int n, int[] a, int i) { n = 5; return a[i]; } // stop: index
    static void Fill(out Tally t, int k) { t = new Tally { N = 3 }; if (k > 0) throw new Oops(); t.N = 4; }
    static int Mid(int k) { int n = 1; Put(out n, k); return n; }
    static int Relay(ref int n, int k) { Put(out n, k); return 1; }
    static void Swap(ref Tally t, int k) { t.Bump(2); t.Bump(k); }

    public static int Refs(int k) { int n = 1; try { Set(ref n); } catch (Oops) { } return n; }
    public static int Outs(int k) { int n = 1; try { Put(out n, k); } catch (Oops) { return -n; } return n; }
    public static int Pairs(int k) { int a = 1, b = 2, r = 0; try { r = Both(ref a, out b, k); } catch (Oops) { r = -1; } return r * 10000 + a * 100 + b; }
    public static int Deeps(int k) { int n = 0; try { Deep(ref n, k); } catch (Oops) { return -n; } return n; }
    public static int Chained(int k) { int n = 1; try { Outer(ref n); } catch (Oops) { } return n; }
    public static int Lasts(int k)
    {
        var seen = new int[1];
        int n = 1;
        try
        {
            try { Set(ref n); }
            finally { seen[0] = n; }
        }
        catch (Oops) { }
        return seen[0] * 10 + n;
    }
    public static int Both2(int k)
    {
        var seen = new int[1];
        int n = 1;
        try { Set(ref n); }
        catch (Oops) { seen[0] = n; n = 2; }
        finally { seen[0] = seen[0] * 10 + n; }
        return seen[0];
    }
    // A struct's method that changes the struct, one that calls another, a constructor
    // (whose struct is given only when it returns), a struct in an array, one by `ref`.
    public static int Bumped(int k) { var t = new Tally(); try { t.Bump(k); } catch (Oops) { return -t.N; } return t.N; }
    public static int Twiced(int k) { var t = new Tally(); try { t.Twice(k); } catch (Oops) { return -t.N; } return t.N; }
    public static int Made(int k) { var t = new Tally { N = 9 }; try { t = new Tally(5, k); } catch (Oops) { return -t.N; } return t.N; }
    public static int Rowed(int k) { var ts = new Tally[2]; try { ts[1].Bump(k); } catch (Oops) { return -ts[1].N; } return ts[1].N; }
    public static int Swapped(int k) { var t = new Tally(); try { Swap(ref t, k); } catch (Oops) { return -t.N; } return t.N; }
    public static int Filled(int k) { Tally t = new Tally { N = 1 }; try { Fill(out t, k); } catch (Oops) { return -t.N; } return t.N; }
    // An `out` into an element, into an object's field, into a new name, into nothing.
    public static int Element(int k) { var a = new int[2]; try { Put(out a[1], k); } catch (Oops) { return -(a[0] * 10 + a[1]); } return a[0] * 10 + a[1]; }
    public static int Fielded(int k) { var b = new Crate { V = 3 }; try { Put(out b.V, k); } catch (Oops) { return -b.V; } return b.V; }
    public static int Fresh(int k) { int n = 1; try { Put(out int m, k); n = m; } catch (Oops) { return -n; } return n; }
    public static int Dropped(int k) { int n = 1; try { Put(out _, k); } catch (Oops) { return -n; } return n; }
    public static int Looped(int k)
    {
        int n = 0, sum = 0;
        for (int i = 0; i < 4; i++)
        {
            try { n = i; Put(out n, i % 3); sum += n; }
            catch (Oops) { sum += 100 * n; }
        }
        return sum;
    }
    public static int Below(int k) { try { return Mid(k); } catch (Oops) { return -1; } }
    public static int Shared(int k) { int n = 1; Action more = () => n += 100; try { Put(out n, k); more(); } catch (Oops) { more(); return -n; } return n; }
    public static int Passed(int k) { int n = 1; try { try { Put(out n, k); } catch (Worse) { return 55; } } catch (Oops) { return -n; } return n; }
    public static int Relayed(int k) { int n = 1; try { Relay(ref n, k); } catch (Oops) { return -n; } return n; }
    public static int Keyed(int k) { var d = new Dictionary<int, int> { [1] = 5 }; int v = 9; try { if (!d.TryGetValue(k, out v)) throw new Oops(); } catch (Oops) { return -v - 1; } return v; }
    // Nothing catches it: the step stops where it was thrown, after the `finally`.
    public static int Loose(int k) { int n = 1; try { Set(ref n); } finally { n = 0; } return n; }
    public static int Past(int k) { int n = 1; int got = 0; try { got = Index(ref n, new int[2], k); } finally { n += 1; } return got + n; }

    // A place is found before the value that goes into it is worked out, and a name it is
    // found by (the index, the array, the object) is read then.
    static int Step(ref int i) { i = 1; return 1; }
    static int Mark(int[] log, int v) { log[0] = log[0] * 10 + v; return v; }
    public static int Placed(int which)
    {
        var xs = new List<int> { 10, 20 };
        var a = new int[] { 10, 20 };
        var f = new double[] { 1.5, 2.5 };
        var ss = new string[] { "a", "b" };
        var pts = new Pt[2];
        var log = new int[1];
        var o = new Spot();
        var p = new Spot();
        Span<int> sp = a;
        int i = 0, got = 0;
        int Bump() { i = 1; return 1; }
        switch (which)
        {
            case 0: xs[i] += (i = 1); break;
            case 1: got = a[i] += (i = 1); break;
            case 2: a[i] = (i = 1); break;
            case 3: got = a[i] = (i = 1); break;
            case 4: got = xs[i] += Step(ref i); break;
            case 5: xs[i] += Step(ref i); break;
            case 6: got = (int)(f[i] += (i = 1)); return got * 100 + (int)(f[0] * 10);
            case 7: ss[i] += (i = 1) > 0 ? "x" : "y"; return ss[0].Length * 10 + ss[1].Length;
            case 8: got = xs[i]++ + (i = 1); break;
            case 9: got = a[i] -= (i = 1); break;
            case 10: got = xs[i] *= (i = 1) + 2; break;
            case 11: got = (xs[i] += (i = 1)) > 15 ? 5 : 6; break;
            case 12: pts[Mark(log, 1)].X += 5; return log[0] * 100 + pts[1].X;
            case 13: pts[i].X = (i = 1); return pts[0].X * 10 + pts[1].X;
            case 14: sp[i] = (i = 1); break;
            case 15: sp[i] += (i = 1); break;
            case 16: a[i] = Bump(); break;
            case 17: a[i] += Bump(); break;
            case 18: o.X = (o = p).Y + 3; return o.X * 10 + p.X;
            case 19: a[i] = Step(ref i); break;
            case 20: a[i] = i++ + 5; break;
            case 21: a[i++] = i; break;
            case 22: a[i] = a[i = 1] + 1; break;
            case 23: pts[i].X += (i = 1); return pts[0].X * 10 + pts[1].X;
            case 24: return (pts[i].X = (i = 1)) * 100 + pts[0].X * 10 + pts[1].X;
            default: a[i] = (i = 1) > 0 ? Mark(log, i) : 0; break;
        }
        return got * 1000000 + xs[0] * 10000 + xs[1] * 100 + a[0] * 10 + a[1] / 10;
    }

    // Taking apart: every place found in the order written, then the value, then each written.
    public static int Apart(int which)
    {
        int i = 0, x = 0, j = 1;
        int[] a = { 0, 0 };
        var xs = new List<int> { 0, 0 };
        var log = new int[1];
        var o = new Spot();
        var p = new Spot();
        var pts = new Pt[2];
        switch (which)
        {
            case 0: (i, a[i]) = (1, 42); break;
            case 1: (a[i], i) = (42, 1); break;
            case 2: (a[Mark(log, 1)], x) = (Mark(log, 2), 1); return log[0] * 100 + a[1];
            case 3: a[0] = 3; a[1] = 4; (a[i], a[j]) = (a[j], a[i]); break;
            case 4: (o.X, o) = (5, p); return o.X * 10 + p.X;
            case 5: (i, xs[i]) = (1, 42); return xs[0] * 100 + xs[1];
            case 6: (x, i) = (i + 5, x + 7); return x * 10 + i;
            case 7: (i, pts[i].X) = (1, 42); return pts[0].X * 100 + pts[1].X;
            case 8: (i, o.X, a[i]) = (1, i + 3, i + 4); return o.X * 100 + a[0] * 10 + a[1];
            case 9: (a[i], i, a[i]) = (7, 1, 8); break;
            case 10: (a, a[0]) = (new int[] { 7, 8 }, 5); return a[0] * 10 + a[1];
            default: (a[i + 5], x) = (Mark(log, 3), 1); break; // stop: apart
        }
        return a[0] * 100 + a[1];
    }

    // A string's `Equals` is a call on the string: on none it stops, after what it is given.
    static string Noted(int[] log) { log[0]++; return "a"; }
    public static int Equal(int which)
    {
        string s = which > 9 ? "a" : null!;
        string t = "a";
        var log = new int[1];
        switch (which)
        {
            case 0: return s.Equals(null, StringComparison.Ordinal) ? 1 : 0; // stop: equal 0
            case 1: return s.Equals(t) ? 1 : 0; // stop: equal 1
            case 2: return s.Equals(Noted(log), StringComparison.Ordinal) ? 1 : 0; // stop: equal 2
            case 10: return s.Equals(null, StringComparison.Ordinal) ? 1 : 0;
            case 11: return s.Equals(t, StringComparison.Ordinal) ? 1 : 0;
            case 12: return (s.Equals(Noted(log)) ? 1 : 0) + log[0] * 10;
            default: return s.Equals((string?)null) ? 1 : 0;
        }
    }

    // What a list asks of its items: `Find` gives what is at the place once the method said
    // yes; a method may give elements other values; one that throws part way through
    // `RemoveAll` leaves a `foreach` over the list going, and the list as .NET leaves it.
    static int Digits(List<int> xs) { int n = 0; foreach (int x in xs) n = n * 10 + x; return n; }
    public static int Asked(int which)
    {
        var xs = new List<int> { 1, 2, 3 };
        var five = new List<int> { 1, 2, 3, 4, 5 };
        var seven = new List<int> { 5, 3, 9, 1, 7, 2, 8 };
        var seen = new List<long>();
        var all = new List<Calm> { new Calm { Hp = 1 }, new Calmer { Hp = 1 }, new Calm { Hp = 0 } };
        int got;
        switch (which)
        {
            case 0: got = xs.Find(v => { xs[0] = 9; return true; }); return got * 1000 + Digits(xs);
            case 1: got = xs.Find(v => { xs[1] = 7; return v == 7; }); return got * 1000 + Digits(xs);
            case 2: got = xs.FindIndex(v => { xs[2] = 1; xs[0] = 5; return v == 1; }); return got * 1000 + Digits(xs);
            case 3: got = xs.Exists(v => { xs[2] = 8; return v == 8; }) ? 1 : 0; return got * 1000 + Digits(xs);
            case 4: got = five.RemoveAll(v => { if (v == 2) five[3] = 2; return v == 2; }); return got * 100000 + Digits(five);
            case 5: seven.Sort((a, b) => { if (a == 9) seven[0] = 4; return a - b; }); return Digits(seven);
            case 6: xs.Sort((a, b) => { seen.Add(a); return b - a; }); return Digits(xs) * 10 + seen.Count;
            case 7: return all.RemoveAll(b => b.Dead()) * 10 + all.Count;
            default: xs.AddRange(new int[] { 9, 8, 7 }); xs.Add(0); xs.Sort((a, b) => a - b); return Digits(xs);
        }
    }
    public static int Gone(int which)
    {
        var xs = new List<int> { 1, 2, 3, 4 };
        int seen = 0, step = 0;
        foreach (int v in xs) // stop: gone
        {
            seen = seen * 10 + v;
            if (step++ > 0) continue;
            switch (which)
            {
                case 0:
                    try { xs.RemoveAll(e => e == 4 ? throw new Oops() : e == 1 || e == 2); }
                    catch (Oops) { }
                    break;
                case 1: xs.RemoveAll(e => e == 9); xs.FindIndex(e => e == 2); break;
                default: xs.RemoveAll(e => e == 3); break;
            }
        }
        return seen * 10000 + Digits(xs);
    }
}
