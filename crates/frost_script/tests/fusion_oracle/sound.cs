// Where C# says more than Fusion's trees once did, against .NET: two types of one name, a
// call through a constraint on an object of a class below, `is` of a generic class, a `byte`
// that wraps, what a call is given worked out before the call finds its object null and
// before a `ref` or an `out` is read or placed, a `case` beside `default`, a constant that
// is not a number, a constructor above with values of its own, and a loop whose end moves.
// Every method takes and gives whole numbers (`RunSound.cs` is .NET's side); none is marked.
using System;
using System.Collections.Generic;
using System.Numerics;

public interface ISaid { int Say(); }
public class Quiet : ISaid { public int Say() => 1; }
public class Louder : Quiet, ISaid { public new int Say() => 2; }
public class Root { public virtual int Kind() => 1; }
public class Leaf : Root { public override int Kind() => 2; }

// Two classes whose names differ by a capital, each with a class below it.
public class Top { public virtual int M() => 0; }
public class Mid : Top { }
public class mid : Top { }
public class Up : Mid { public override int M() => 1; }
public class Low : mid { public override int M() => 2; }

public class Box<T> { public T Held = default!; }

public interface ITagged { int N(); }
namespace North
{
    public struct Tag : ITagged { public int N() => 1; }
    public class Node { public int V = 1; }
    public enum Way : byte { Left = 3 }
}
namespace South
{
    public struct Tag : ITagged { public int N() => 2; }
    public class Node : North.Node { }
    public enum Way { Left = 5 }
}
public class Outer { public class In { public int V() => 1; } }
public class Other { public class In { public int V() => 2; } }

public enum Small : byte { None, One }

public class Holder
{
    public int N;
    public Holder(int n) { N = n; }
    public int Pick(int a, int b) => N;
    public virtual int Take(int a) => a + N;
}
public struct Count
{
    public int V;
    public int Read(int more) => V * 10 + more;
    public int Twice(int more) => Read(Bump()) + more;
    int Bump() { V++; return 1; }
}

public class Based { public int X; public Based(int x = 7) { X = x; } }
public class Below : Based { }
public class Lowest : Below { public int Y = 2; }

public class Pair { public int X = 7, Y = 8; public int Z = 9, W; }
public struct Spot { public int X, Y; }

public static class Same
{
    // A constraint on a class: an object of a class below runs its own.
    static int Said<T>(T one) where T : ISaid => one.Say();
    static int Kinded<T>(T one) where T : Root => one.Kind();
    public static int Bound(int n) => Said<Quiet>(new Louder()) * 1000 + Said(new Quiet()) * 100 + Kinded<Root>(new Leaf()) * 10 + Said<ISaid>(new Louder());

    static int First(Mid x) => x.M();
    static int Second(mid x) => x.M();
    public static int Cased(int n) => 100 * First(new Mid()) + 10 * First(new Up()) + Second(new Low());

    public static int Boxed(int n)
    {
        Box<int>? box = n > 0 ? new Box<int>() : null;
        Box<long> other = new Box<long>();
        return (box is Box<int> ? 1 : 0) + (other is Box<long> held && held != null ? 10 : 0) + (box as Box<int> == null ? 100 : 0);
    }

    static int Tagged<T>(T x) where T : ITagged => x.N();
    static T Keep<T>(T x) where T : struct => x;
    public static int Spaced(int n) => 1000 * Tagged(new North.Tag()) + 100 * Tagged(new South.Tag()) + 10 * new North.Tag().N() + new South.Tag().N()
        + 10000 * (new Outer.In().V() * 10 + new Other.In().V()) + 1000000 * ((int)Keep(North.Way.Left) * 10 + (int)Keep(South.Way.Left));

    public static int Noded(int n)
    {
        North.Node x = n > 0 ? new South.Node() : new North.Node();
        return ((x as South.Node) is null ? 1 : 0) + (x is South.Node ? 10 : 0) + x.V * 100;
    }

    // A `byte`, and an `enum` kept in one, hold eight bits whatever the arithmetic.
    static T Add<T>(T a, T b) where T : INumber<T> => a + b;
    static T Mul<T>(T a, T b) where T : INumber<T> => a * b;
    static T Less<T>(T a, T b) where T : INumber<T> { T c = a; c -= b; c++; return -c; }
    public static int Bytes(int which, int x)
    {
        byte b = (byte)x;
        Small e = (Small)x;
        Small one = Small.One;
        switch (which)
        {
            case 0: return Add<byte>(b, 1);
            case 1: return Mul<byte>(b, 16);
            case 2: return (int)(Small)(x + 1);
            case 3: b++; return b;
            case 4: return ++b;
            case 5: e = e + 1; return (int)e;
            case 6: e++; return (int)e;
            case 7: e = ~e; return (int)e;
            case 8: return (byte)(one - e);
            case 9: return Less<byte>(b, 3);
            case 10: return b--;
            default: e -= 1; return (int)e;
        }
    }

    // What a call is given is worked out in the order written, after what it is called on.
    static Holder Get(int[] a) => new Holder(a[0]);
    static int Inc(int[] a) { a[0]++; return 0; }
    public static int Named(int n)
    {
        var a = new int[1];
        int first = Get(a).Pick(b: Inc(a), a: 0);
        return first * 10 + Get(a).Pick(b: 1, a: Inc(a));
    }

    // An object is found to be null only after all the call is given was worked out.
    static int Fail(int[] a) { a[0] = 1; throw new InvalidOperationException(); }
    public static int Nulled(int which)
    {
        var a = new int[1];
        Holder? none = which > 9 ? new Holder(1) : null;
        Dictionary<string, int>? names = which > 9 ? null : new Dictionary<string, int>();
        string? key = which > 9 ? "k" : null;
        int[]? row = which > 9 ? null : new int[1];
        List<int>? list = which > 9 ? null : new List<int> { 1 };
        switch (which)
        {
            case 0: return none!.Take(Fail(a));
            case 1: return none!.Pick(1, Fail(a));
            case 2: names!.Add(key!, Fail(a)); return 0;
            case 3: names![key!] = Fail(a); return 0;
            case 4: return names!.TryAdd(key!, Fail(a)) ? 1 : 0;
            case 5: return new Dictionary<string, int> { [key!] = Fail(a) }.Count;
            case 6: return new Dictionary<string, int> { { key!, Fail(a) } }.Count;
            case 12: return names!.ContainsKey(key + Fail(a)) ? 1 : 0;
            case 13: return names![key + Fail(a)];
            case 14: names![key + Fail(a)] += 1; return 0;
            case 15: row![0] = Fail(a); return 0;
            case 16: list![0] = Fail(a); return 0;
            case 17: none = null; none!.N = Fail(a); return 0;
            case 8: row![3] = Fail(a); return 0;
            case 9: list![3] = Fail(a); return 0;
            default: return none!.Take(which) + new Dictionary<string, int> { ["k"] = which }["k"];
        }
    }

    // A struct in a name is read when the call is made, after what the call is given.
    static int Raise(ref Count c) { c.V += 2; return 1; }
    public static int Structs(int n)
    {
        var c = new Count { V = n };
        int read = c.Read(Raise(ref c));
        return read * 1000 + c.Twice(3);
    }

    public static int Switched(int x)
    {
        switch (x)
        {
            case 1:
            default:
                return 1;
            case >= 0:
                return 2;
        }
    }

    // The `default` beside a `case` in the middle, and a guard that runs once.
    public static int Middle(int x)
    {
        var seen = new int[1];
        int got;
        switch (x)
        {
            case 3: got = 30; break;
            case 4 when Inc(seen) == 0:
            default: got = 40; break;
            case > 3: got = 50; break;
            case 0: got = 60; break;
        }
        return got + seen[0];
    }

    static int Stated(double x) { switch (x) { case double.NaN: return 1; case 2.0: return 2; default: return 0; } }
    static int Chosen(double x) => x switch { double.NaN => 1, 2.0 => 2, _ => 0 };
    static int Matched(double x) => x is double.NaN ? 1 : x is 2.0 ? 2 : 0;
    static int Single(float x) => x switch { float.NaN => 1, 2f => 2, _ => 0 };
    public static int Nans(int k)
    {
        double x = k == 0 ? double.NaN : k;
        return Stated(x) * 1000 + Chosen(x) * 100 + Matched(x) * 10 + Single(k == 0 ? float.NaN : k);
    }

    public static int Above(int n) => new Below().X * 100 + new Lowest().X * 10 + new Lowest().Y;

    static int Clear(Dictionary<int, int> d) { d.Clear(); return 0; }
    public static int Tried(int n)
    {
        var d = new Dictionary<int, int> { [1] = 7 };
        var a = new int[2];
        a[1] = 5;
        bool cleared = d.TryGetValue(1, out a[Clear(d)]);
        d[1] = 9;
        int i = 0;
        bool found = d.TryGetValue(i + 1, out a[i++]);
        return (cleared ? 1000 : 0) + (found ? 100 : 0) + a[0] * 10 + a[1];
    }

    public static int Fields(int n)
    {
        var pair = new Pair();
        return pair.X * 1000 + pair.Y * 100 + pair.Z * 10 + pair.W;
    }

    static int Read(ref int a, int b) => a * 10 + b;
    static int Change(ref int x) { x = 2; return 3; }
    public static int Refs(int n)
    {
        int x = 1;
        int read = Read(ref x, Change(ref x));
        return read * 100 + Read(ref x, x++) * 10 + x;
    }

    static void Set(out int x, int y) { x = y; }
    static int Put(int before, out int x, int y) { x = y; return before; }
    public static int Outs(int n)
    {
        var a = new int[3];
        int i = 0;
        Set(out a[i++], i);
        int put = Put(i++, out a[i], i + 5);
        return a[0] * 1000 + a[1] * 100 + a[2] * 10 + put + i;
    }

    public static int Filled(int n)
    {
        int i = 0;
        var s = new Spot { Y = i++, X = i++ };
        var t = new Spot { Y = n, X = n + 1 };
        return 1000 * s.X + 100 * s.Y + 10 * t.X + t.Y;
    }

    // A loop whose end the body moves is counted as C# counts it, the end read each time.
    static int Limit(int[] a) => a[0];
    static int Shrink(ref int n) { n--; return 0; }
    public static int Counted(int which)
    {
        var a = new int[] { 4 };
        var list = new List<int> { 1 };
        int n = 0, end = 6;
        switch (which)
        {
            case 0:
                for (int i = 0; i < Limit(a); i++) { n++; a[0]--; }
                break;
            case 1:
                for (int i = 0; i < a[0]; i++) { n++; a[0]--; }
                break;
            case 2:
                for (int i = 0; i < end; i++) { n++; Shrink(ref end); }
                break;
            case 3:
                for (int i = 0; i < list.Count; i++) { n++; if (list.Count < 5) list.Add(i); }
                break;
            default:
                for (int i = 0; i < list.Count + end; i++) n += a[0];
                break;
        }
        return n;
    }
}
