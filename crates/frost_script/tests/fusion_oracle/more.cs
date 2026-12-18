// More of C# against .NET (docs/fusion-native.md, "More of the language"): text a method
// makes while it runs handed to the engine, a parameter taken by `in`, `?.` as a value,
// patterns of a `T?`, an assignment as a value, `IndexOf`, a string gone over, a `throw`
// given values, turns and the ground asked of the engine. Every method takes and gives whole numbers
// (`RunMore.cs` is .NET's side, with a stand-in for the engine that writes down what each
// call handed it, as `more.mjs` is for Fusion's module); none is marked.
using System.Collections.Generic;
using Coldwave;

public struct Pt
{
    public int X, Y;
    public void Bump() { X++; }
}
public struct Span2 { public Pt From, To; }
public struct Reading { public int At; public double Height; }
public class Kit
{
    public int Damage;
    public string Name = "kit";
    public Kit? Next;
    public int[]? Marks = { 4, 5 };
    public int Hit() { Damage++; return Damage; }
}
public interface ILooks { int Look(in Pt at, int more); }
public class Near : ILooks { public int Look(in Pt at, int more) => at.X + more; }
public class Far : ILooks { public int Look(in Pt at, int more) => at.X * 1000 + at.Y * 100 + more; }

public static class More
{
    static readonly string[] kinds = { "ember", "frost", "" };

    static string Named(int k) => "torch_" + k;

    // A text that says in which turn it was worked out.
    static string Note(List<int> turns, string what)
    {
        turns.Add(turns.Count);
        return what + turns.Count;
    }

    static double Count(List<int> turns)
    {
        turns.Add(turns.Count);
        return turns.Count;
    }

    static Thing Hero(List<int> turns) => World.Find(Note(turns, "hero"));

    // One text joined, one from a method, one with a number written as .NET writes it.
    public static int Found(int k)
    {
        Thing a = World.Find("torch_" + k), b = World.Find(Named(k + 1)), c = World.Find($"lamp {k * 0.5:F2}/{k}");
        return a.Place * 10000 + b.Place * 100 + c.Place + a.Uses;
    }

    // A text of an array a static field holds, and an empty one.
    public static int Kinds(int k) => World.Find("fx_" + kinds[k]).Place * 10 + World.Find(kinds[k]).Place;

    public static int Printed(int k)
    {
        World.Print($"FX {k} {k * 0.25:0.00} state={k > 2}");
        World.Print("é" + (char)(0x3b1 + k) + "😀");
        return k;
    }

    // A text field given a text made here; a component and a field made here.
    public static int Written(int k)
    {
        Thing hero = World.Find("hero");
        World.Set(hero, "Text", "text", "SCORE " + k);
        World.Set(hero, k > 0 ? "Body" : "Flag", "v" + (k > 0 ? "x" : "y"), k * 1.5);
        return (int)World.Get(hero, "Bo" + "dy".Substring(0, k), Named(k)) + (World.Has(hero, Named(k)) ? 100 : 0);
    }

    // A name made here, or none: the library hands the engine an empty text for none.
    public static int Spawned(int k)
    {
        World.Spawn("Body", "Flag", name: k > 0 ? "shot_" + k : null);
        World.Spawn(k > 0 ? "Body" : "Flag", name: "made");
        World.Spawn(Named(k));
        return k;
    }

    public static int Sent(int k)
    {
        World.Send("hit_" + k, default, "by " + k);
        World.Send(Named(k));
        World.Timer(1.5, "ring_" + k);
        World.Play(World.Find("hero"), k > 0 ? "run" + k : "walk", 0.25);
        World.Tween(World.Find("hero"), "Body", "x", 4, 0.5, done: "landed_" + k);
        Scene.Load("level" + k + ".toml");
        return k;
    }

    public static int Heard(int k)
    {
        Sound.Play("sfx/" + kinds[k] + ".wav", volume: 0.5);
        Music.Play("music/" + k + ".ogg");
        float held = Input.Get("move_" + k) + Input.Get("aim_" + k, 1);
        return (Input.Held("slot" + k) ? 1 : 0) + (Input.JustPressed("fire" + k) ? 10 : 0) + (int)held * 100 + (int)Tuning.Get("speed_" + k) * 1000;
    }

    // What a call is given is worked out in the order written, texts and numbers alike:
    // each text says its turn. The second names what it is given out of their order.
    public static int Ordered(int k)
    {
        var turns = new List<int>();
        World.Set(Hero(turns), Note(turns, "c"), Note(turns, "f"), Count(turns));
        World.Send(thing: Hero(turns), value: Note(turns, "v"), name: Note(turns, "n"));
        World.Tween(Hero(turns), Note(turns, "c"), Note(turns, "f"), Count(turns), Count(turns), Note(turns, "e"), done: Note(turns, "d"), loop: Note(turns, "l"));
        return turns.Count + k;
    }

    // No text where the library reads one: .NET throws in the call, after all it is given
    // was worked out. A name of none is the empty text.
    public static int Nulled(int which)
    {
        var turns = new List<int>();
        string? none = which >= 0 ? null : "";
        switch (which)
        {
            case 0: return World.Find(none!).Place; // stop: found
            case 1: World.Set(Hero(turns), "Text", "text", none!); return turns.Count; // stop: set
            case 2: World.Print(none!); return 2; // stop: printed
            case 3: World.Spawn(none!, name: Note(turns, "n")); return 3; // stop: spawned
            case 4: World.Spawn("Body", name: none); return 4;
            case 5: World.Send(Note(turns, "n"), default, none!); return 5; // stop: sent
            default: Sound.Play(none!); return 6; // stop: heard
        }
    }

    // A value taken by `in`: the method looks at the caller's own.
    static int Seen(in Pt p, int more) => p.X * 100 + p.Y * 10 + more;
    static int Twice(in int n, int more) => n * 2 + more;
    static int Count(in List<int> all, in string word) => all.Count * 10 + word.Length;
    static int On(in Pt p) => Seen(in p, 4) + Seen(p, 5);
    static Pt Same(Pt p) => p;
    static int Bumped(ref Pt p) { p.Bump(); return p.X; }
    static int Next(ref int n) { n += 9; return n; }
    // A method that changes a struct, called on one taken by `in`, changes a copy.
    static int Poked(in Pt p) { p.Bump(); return p.X; }

    public static int Looked(int which)
    {
        var p = new Pt { X = 1, Y = 2 };
        var line = new Span2 { From = p, To = new Pt { X = 5, Y = 6 } };
        int k = which;
        ILooks looks = which % 2 == 0 ? new Near() : new Far();
        switch (which)
        {
            case 0: return Seen(in p, 3);
            case 1: return Seen(p, 3);
            // What comes after it in the call changes it: the method sees it changed.
            case 2: return Seen(in p, Bumped(ref p)) + p.X * 1000;
            case 3: return Seen(in p, Next(ref k)) + Twice(in k, Bumped(ref p));
            case 4: return Seen(in line.To, Bumped(ref p)) + Seen(line.From, k++);
            // A value worked out for the call is kept as it was then.
            case 5: return Seen(Same(p), Bumped(ref p));
            case 6: return Seen(new Pt { X = 3, Y = 4 }, Bumped(ref p));
            case 7: return Poked(in p) * 10 + p.X;
            case 8: return On(in line.From) + On(line.To);
            case 9: return Twice(in k, Next(ref k)) + Twice(k + 1, k++) * 100;
            case 10: return Seen(more: Bumped(ref p), p: in p);
            case 11: return Count(new List<int> { 1, 2, 3 }, "word" + which);
            default: return looks.Look(in p, Bumped(ref p)) + looks.Look(Same(p), Bumped(ref p));
        }
    }

    static Kit? Worn(int k) => k > 0 ? new Kit { Damage = k } : null;
    static Reading? Read(int k) => k > 0 ? new Reading { At = k, Height = k * 0.5 } : null;
    static int Tick(List<int> turns) { turns.Add(turns.Count); return 1; }

    // `a?.b` and `a?[i]` as a value: none when `a` is none, and then what follows the `?`
    // is not worked out at all.
    public static int Reached(int which, int k)
    {
        var turns = new List<int>();
        int[]? marks = k > 0 ? new[] { 7, 8 } : null;
        string? word = k > 0 ? "word" : null;
        switch (which)
        {
            case 0: return Worn(k)?.Damage ?? -1;
            case 1: return (int)((Read(k)?.Height ?? -2.5) * 2);
            case 2: int? damage = Worn(k)?.Damage; return damage.HasValue ? damage.Value : -3;
            case 3: return (Worn(k)?.Name ?? "none").Length;
            case 4: return Worn(k)?.Marks?[1] ?? -4;
            case 5: return Worn(k)?.Next?.Damage ?? -5;
            case 6: return (Worn(k)?.Hit() ?? 0) + (Read(k)?.At ?? 0) * 10;
            case 7: return (Worn(k)?.Marks![Tick(turns)] ?? -7) * 10 + turns.Count;
            case 8: return Read(k)?.At is int at ? at : -8;
            case 9: return (marks?[k % 2] ?? -9) * 10 + (marks?.Length ?? 0);
            case 10: return word?.Length ?? -10;
            case 11: return Worn(k)!.Next?.Damage ?? -11; // stop: reached
            default: return (int)(Ground.At(k, 3)?.Height ?? -12) + (Ground.At(k, k)?.Layers.Length ?? 0) * 100;
        }
    }

    // `x is T name` of a `T?`: whether it has a value, and the value.
    public static int Matched(int which, int k)
    {
        int? maybe = k > 0 ? k : null;
        switch (which)
        {
            case 0: return Read(k) is Reading r ? r.At : -1;
            case 1:
                if (Read(k) is not Reading found) return -2;
                return found.At * 2;
            case 2: return Read(k) is Reading ? 1 : 0;
            case 3: return maybe is int at ? at + 1 : -3;
            case 4: return maybe is not int ? -4 : 4;
            default:
                if (Ground.At(k, 2) is GroundAt g) return (int)(g.Height + g.Normal.Y * 10 + g.Layers[1] * 2) + g.Thing.Place * 1000;
                return -5;
        }
    }

    static int first, second;

    // `a = b` used as a value, one after another, and `a -= b` as one.
    public static int Assigned(int which)
    {
        int a, b, c, n;
        var p = new Pt();
        var xs = new int[3];
        int hold = 10;
        double d = 1.5;
        switch (which)
        {
            case 0: a = b = c = which + 1; return a + b * 10 + c * 100;
            case 1: p.X = p.Y = 4; return p.X * 10 + p.Y;
            case 2: xs[0] = xs[2] = 9; return xs[0] + xs[1] + xs[2];
            case 3: if ((n = which * 2) > 4) return n; return -n;
            case 4: int twice = (hold -= which) * 2; return twice + hold;
            case 5: n = 0; while ((d *= 2) < 20) n++; return n * 100 + (int)d;
            case 6: first = second = which; return first + second;
            default: xs[1] = xs[which] = 5; return 0; // stop: assigned
        }
    }

    // Where a value first is in a list or an array, as .NET finds it.
    public static int Sought(int which, int k)
    {
        var names = new List<string?> { "a", "bb", "ccc", null, "bb" };
        var numbers = new List<int> { 5, 6, 7, 6 };
        int[] marks = { 3, 1, 3 };
        string[] words = { "x", "", "y" };
        var letters = new List<char> { 'a', 'b' };
        List<int>? none = null;
        int[]? nothing = null;
        var turns = new List<int>();
        switch (which)
        {
            case 0: return numbers.IndexOf(k);
            case 1: return names.IndexOf(k == 0 ? "a" : k == 1 ? "b" + "b" : k == 2 ? null : "zz");
            case 2: return System.Array.IndexOf(marks, k);
            case 3: return (numbers.Contains(k) ? 1 : 0) + (names.Contains("cc" + "c") ? 10 : 0);
            case 4: return System.Array.IndexOf(words, "y".Substring(0, k % 2));
            case 5: return letters.IndexOf((char)('a' + k));
            case 6: return none!.IndexOf(Tick(turns)); // stop: sought list
            default: return System.Array.IndexOf(nothing!, k); // stop: sought array
        }
    }

    // An exception made of values is worked out, and the method stops.
    public static int Thrown(int k)
    {
        if (k > 2) throw new System.InvalidOperationException($"no {k} is in {Named(k)}"); // stop: thrown
        return k;
    }

    public static int Nans(int k)
    {
        double zero = k - k, d = k == 0 ? zero / zero : k;
        float f = k == 1 ? (float)(zero / zero) : k;
        return (double.IsNaN(d) ? 1 : 0) + (float.IsNaN(f) ? 10 : 0) + (double.IsNaN(d / zero) ? 100 : 0);
    }

    // The remainder of two doubles is exact, with the sign of the first: .NET's, to the
    // bit. Each of a grid's remainders is folded into a sum by exact steps: its sign (of a
    // zero too), whether it is a number, and its own digits a few at a time.
    public static int Remains(int seed)
    {
        double[] some = { 0.0, 1.0, 3.0, 360.0, 0.37, 1e-320, 1e300, 5e-324, 1.7976931348623157e308, 123456.789, 2.5, 1e16 };
        long sum = seed;
        for (int a = 0; a < some.Length * 2; a++)
            for (int b = 0; b < some.Length * 2; b++)
            {
                double x = (a % 2 == 0 ? some[a / 2] : -some[a / 2]) * (1 + seed * 0.125), y = b % 2 == 0 ? some[b / 2] : -some[b / 2];
                double r = x % y;
                if (double.IsNaN(r)) { sum = sum * 31 + 7; continue; }
                sum = sum * 31 + (1 / r > 0 ? 1 : 2) + (r == x ? 4 : 0);
                // Scaled into reach of a `long` by powers of two, which lose nothing.
                double m = r < 0 ? -r : r;
                int turns = 0;
                while (m >= 1073741824.0 && turns < 1100) { m *= 0.5; turns++; }
                while (m != 0 && m < 536870912.0 && turns > -1100) { m *= 2; turns--; }
                for (int part = 0; part < 3; part++)
                {
                    long whole = (long)m;
                    sum = (sum * 31 + whole + turns) % 1000000007;
                    m = (m - whole) * 1048576.0;
                }
            }
        float single = 5.5f + seed;
        return (int)(sum % 1000000007) + (int)(single % 2f * 10) + (int)(-7.5 % 2 * 10);
    }

    // A string gone over as its characters.
    public static int Spelled(int k)
    {
        int n = 0;
        foreach (char c in "torch_" + k) n = (n * 131 + c) % 1000003;
        return n;
    }

    static int Opt(int a, int b = 2, int c = 3, bool quiet = false) => a + b * 10 + c * 100 + (quiet ? 1000 : 0);
    static int OptRef(ref int n, int b = 2, bool quiet = false) { n += b; return quiet ? n : -n; }

    // What a call is given by name in the method's own order, with others left out.
    public static int Left(int k)
    {
        var turns = new List<int>();
        int n = k;
        return Opt(Tick(turns) + turns.Count, quiet: true) + Opt(k, c: Tick(turns) + turns.Count) + OptRef(ref n, quiet: true) * 10000 + n;
    }

    // Turns worked out by the engine: what it is handed, and what it answers.
    public static int Turned(int k)
    {
        var turn = Quat.Turn(k, 2, 3);
        var look = Quat.Look(k, 0, 1);
        var both = Quat.Mul(turn, look);
        var part = Quat.Slerp(turn, both, 0.5);
        var (x, y, z) = Quat.Rotate(part, 1, k, 3);
        return (int)(x + y * 2 + z * 3 + both.W + look.X);
    }

    // As long as one call's texts may be together in Fusion: 384 characters, eight of them the component and the field.
    public static int Long(int units)
    {
        string text = "";
        for (int at = 0; at < units - 8; at++) text = text + (char)('a' + at % 26);
        World.Set(World.Find("hero"), "Text", "text", text); // long
        return text.Length;
    }

    static int Asked(string? name) => World.Find(name!).Place; // stop: tried below

    // No text handed to the engine inside a `try` that catches `EngineError`: what .NET's
    // library throws reading it is .NET's own, not the engine refusing, so the clause does
    // not take it and the step stops on the line that asked, here and in a method below.
    public static int Tried(int which)
    {
        string? name = which == 0 ? "hero" : null;
        try
        {
            if (which == 2) return Asked(name);
            return World.Find(name!).Place; // stop: tried here
        }
        catch (EngineError) { return -1; }
    }

    // As `Long`, inside such a `try`: the buffer's stop is not the engine refusing either.
    public static int LongTried(int units)
    {
        string text = "";
        for (int at = 0; at < units; at++) text = text + (char)('a' + at % 26);
        try { return World.Find(text).Place + text.Length; } // tried long
        catch (EngineError) { return -1; }
    }

    // `d[key] = value` as a value: the key is added or its value written over, and what
    // was put is the value; a dictionary that is none stops on the line.
    public static int Put(int k)
    {
        var seen = new Dictionary<string, int>();
        Dictionary<int, long>? none = k > 8 ? null : new Dictionary<int, long>();
        int a = seen["a"] = k;
        int b = seen["a"] = k + 1;
        int c = (seen["b" + k] = a + b) + seen.Count;
        long d = none![k] = c; // stop: put
        return a * 10000 + b * 100 + c + seen["a"] + (int)d + none.Count;
    }

    // Components made while the step runs: the library hands the engine those up to the
    // first that is empty (none is an empty one), so how many a call names is known only as
    // the step runs, and a component written in the code after an empty one is not handed.
    public static int Parts(int k)
    {
        string a = k > 0 ? "Body" : "Flag", b = k > 1 ? "Flag" + k : "", c = k > 2 ? "Glow" : "";
        string? d = k > 1 ? "Shape" : null;
        World.Spawn("Transform", a, b, c, name: "parts_" + k);
        World.Spawn("Transform", b, "Sprite", c);
        World.Spawn(a, d, "Screen", name: c);
        return k;
    }
}
