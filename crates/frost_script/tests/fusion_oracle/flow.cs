// Exceptions against .NET: `throw` with what it says, `try`, `catch`, `finally` and `using`.
// Each method is called in turn and gives a whole number, or stops: where .NET throws,
// Fusion stops on the same line saying the same words. What the class keeps goes on from
// call to call, so that a `finally` that ran before a stop shows in the calls after it.
// `RunFlow.cs` is .NET's side, `flow.mjs` node's.
using System;
using Coldwave;

public class Oops : Exception { public Oops(string message) : base(message) { } }
public class Worse : Oops { public Worse(string message) : base(message) { } }
public sealed class Mute : Exception { }
namespace Far { public sealed class Lost : InvalidOperationException { public Lost(string what, int code = 3) : base(what) { } } }

[FusionCompile]
public sealed class Held : IDisposable
{
    public int Mark;
    public Held(int mark) { Mark = mark; Flow.Note(mark); }
    public void Dispose() { Flow.Note(Mark + 1); }
}

[FusionCompile]
public struct Lent : IDisposable
{
    public int Mark;
    public void Dispose() { Flow.Note(Mark); }
}

[FusionCompile]
public static class Flow
{
    // What ran, a digit each, in the order it ran.
    static int trail;

    public static void Note(int digit) { trail = trail * 10 + digit; }
    public static int Trail() { int was = trail; trail = 0; return was; }

    public static int Said(int n)
    {
        if (n < 0) throw new Oops($"below zero: {n}");
        if (n == 0) throw new InvalidOperationException("nothing" + " at all");
        if (n == 1) throw new Mute();
        if (n == 2) throw new Far.Lost("far " + n);
        if (n == 3) throw new Oops(null!);
        if (n == 4) throw new Worse(n > 3 ? null! : "never");
        if (n == 5) throw new ArgumentNullException("n");
        return n * 2;
    }

    // A `throw` where a value is wanted.
    public static int Valued(int n)
    {
        int twice = n > 0 ? n * 2 : throw new Oops("not above zero");
        return twice < 10 ? twice : throw new Worse($"too much: {twice}");
    }

    static int Risky(int n)
    {
        if (n == 1) throw new Oops("one");
        if (n == 2) throw new Worse("two");
        if (n == 3) throw new Mute();
        if (n == 4) throw new InvalidOperationException("four");
        return 100 / (n - 5);
    }

    // Each class to its own clause, the first that fits; what none fits goes on up.
    public static int Caught(int n)
    {
        try { return Risky(n); }
        catch (Worse) { return -2; }
        catch (Oops) { return -1; }
        catch (Mute) { return -3; }
    }

    // A clause of a class takes the classes below it.
    public static int Below(int n)
    {
        int got = 0;
        try { got = Risky(n); }
        catch (Oops) { got = -9; }
        return got + 1;
    }

    // The `finally` runs whichever way the body ends: by its end, a `return`, a stop.
    public static int Last(int n)
    {
        try
        {
            Note(1);
            if (n == 0) return 7;
            Note(Risky(n) > 0 ? 2 : 3);
        }
        finally { Note(4); }
        Note(5);
        return 8;
    }

    // `break`, `continue` and `return` out of a `try` in a loop, each after its `finally`.
    public static int Looped(int n)
    {
        int sum = 0;
        for (int i = 0; i < 6; i++)
        {
            try
            {
                if (i == 1) continue;
                if (i == n) break;
                if (i + n == 9) return sum + 1000;
                sum += i;
            }
            finally { sum += 100; }
        }
        return sum;
    }

    // One inside another: the inner `finally`, then the outer, then the `return`.
    public static int Nested(int n)
    {
        try
        {
            try
            {
                Note(1);
                if (n == 1) return 11;
                if (n == 2) throw new Oops("inner");
                Note(2);
            }
            finally { Note(3); }
            Note(4);
        }
        catch (Oops) { Note(5); if (n == 2) return 22; }
        finally { Note(6); }
        return 33;
    }

    // `throw;` throws what was caught again, as it was.
    public static int Again(int n)
    {
        try
        {
            try { return Risky(n); }
            catch (Oops) { Note(1); throw; }
            finally { Note(2); }
        }
        catch (Worse) { Note(3); return -2; }
    }

    // What a `catch` throws, and what a `finally` throws, take the place of what was thrown.
    public static int Replaced(int n)
    {
        try
        {
            try { return Risky(n); }
            catch (Oops) { throw new Worse("from the catch"); }
            finally { if (n == 2) throw new Oops("from the finally"); Note(7); }
        }
        catch (Worse) { return -5; }
    }

    static int Middle(int n)
    {
        try { return Risky(n) + 1; }
        finally { Note(8); }
    }

    // Through a method with a `finally` of its own, to a `catch` two calls up.
    public static int Through(int n)
    {
        try { return Middle(n); }
        catch (Mute) { return -3; }
    }

    static int Down(int n, int deep) => deep == 0 ? Risky(n) : Down(n, deep - 1) + 1;

    // From the bottom of a method that calls itself.
    public static int Deep(int n)
    {
        int sum = 0;
        for (int deep = 0; deep < 4; deep++)
        {
            try { sum += Down(n, deep); }
            catch (Oops) { sum -= 1; }
        }
        return sum;
    }

    // What .NET throws itself is no clause's of these: it stops the step, after the `finally`.
    public static int Checked(int n)
    {
        int[] few = new int[3];
        try
        {
            try { few[n] = 1; Note(1); }
            catch (Oops) { Note(2); }
            finally { Note(3); }
        }
        finally { Note(4); }
        return few[0] + few[1] * 2 + few[2] * 4;
    }

    static bool Half(int n, out int half)
    {
        try
        {
            half = n / 2;
            if (n % 2 == 1) return false;
            if (n == 0) throw new Oops("nothing to halve");
            return true;
        }
        finally { Note(9); }
    }

    // A method that gives back through `out`, and a tuple through a `finally`.
    public static int Halved(int n) => Half(n, out int half) ? half : -half;

    static (int A, int B) Pair(int n)
    {
        try { return (n, Risky(n)); }
        finally { Note(1); }
    }

    public static int Paired(int n)
    {
        var (a, b) = Pair(n);
        return a * 1000 + b;
    }

    // `using`: let go of in the other order, whichever way the body ends.
    public static int Used(int n)
    {
        using (var first = new Held(1))
        using (Held second = n == 9 ? null! : new Held(3))
        {
            Note(5);
            if (n == 1) return first.Mark;
            Note(Risky(n) > 0 ? 6 : 7);
        }
        return 0;
    }

    public static int Declared(int n)
    {
        using var held = new Held(1);
        using var lent = new Lent { Mark = 3 };
        for (int i = 0; i < 3; i++)
        {
            using var each = new Lent { Mark = 4 + i };
            if (i == n) break;
        }
        return Risky(n);
    }

    static int Found(int n) => (n > 0 ? World.Find("hero") : World.Find("")).Place;

    // The engine refusing what it is asked: the one exception of .NET's library a clause
    // may take. Not called under .NET here, where there is no engine: node's stand-in
    // refuses a name of no letters.
    public static int Asked(int n)
    {
        try { return Found(n) + World.Find("hero").Uses; }
        catch (EngineError) { Note(1); return -1; }
        finally { Note(2); }
    }

    public static int Unasked(int n) => Found(n);

    // `lock`: what is locked worked out once, a stop where it is none (.NET's own
    // `ArgumentNullException`, which says nothing here); its body, left by `return`, and
    // one inside another on the same object.
    public static int Locked(int n)
    {
        Held? gate = n == 0 ? null : new Held(n);
        lock (gate!)
        {
            Note(4);
            if (n == 2) return 20;
            lock (gate) Note(5);
        }
        return n;
    }
}
