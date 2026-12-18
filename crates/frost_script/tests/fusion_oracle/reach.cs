// What the open world asked for next, against .NET (docs/fusion-native.md, "Reach"): the
// engine's calls that give text back, and what C# writes that had no tree. Each method
// gives one whole number, under .NET (`RunReach.cs`, with the engine's own library for C#
// over a stand-in for the engine) and as Fusion's module in node (`reach.mjs`, the same
// stand-in), and both write down every call the engine was handed.
using System.Collections.Generic;
using System.Globalization;
using Coldwave;

public struct Pose
{
    public double X, Z;
    public long Big;
}

public sealed class Stall
{
    public string Name = "stall";
    public int Stock = 3;
    public int[] Counts = { 1, 2 };
    public Stall Again() => (Stall)MemberwiseClone();
}

public static class Reach
{
    static int Hash(string s)
    {
        int sum = 17;
        foreach (char c in s) sum = sum * 31 + c;
        return sum;
    }

    // A text field of a thing: the engine's answer as a string of the step's.
    public static int Read(int k)
    {
        string image = World.GetString(World.Find("hero"), "Sprite", "image" + k);
        return Hash(image) + image.Length;
    }

    // An answer longer than the room it is first given is asked for again, whole.
    public static int Long(int units)
    {
        string all = World.GetString(World.Find("hero"), "Long", units.ToString());
        return Hash(all) * 3 + all.Length;
    }

    // No component named: .NET's library throws reading it, on this line.
    public static int Nulled(int k)
    {
        string none = k > 0 ? "Sprite" : null;
        return World.GetString(World.Find("hero"), none, "image").Length; // stop: nulled
    }

    // The keys of an action: none is no key, not one with no name.
    public static int Keys(int k)
    {
        string[] keys = Input.Keys("act" + k, k);
        int sum = keys.Length;
        foreach (string key in keys) sum = sum * 7 + Hash(key);
        return sum;
    }

    public static int OnPad(int k) =>
        Input.Keys("first", k) is { Length: > 0 } keys && keys[0].StartsWith("Pad", System.StringComparison.Ordinal) ? keys[0].Length : -1;

    static string Chip(int k)
    {
        var keys = Input.Keys("chip", k);
        return keys.Length == 0 ? "?" : keys[0];
    }

    public static int Chips(int k) => Hash(Chip(k) switch { "Left" => "D-L", "PadA" => "A", var other => other });

    // The events of a name: how many, and each with what it carries.
    public static int Heard(int k)
    {
        int count = Events.Count("hit" + k);
        int sum = count;
        for (int at = 0; at < count; at++)
        {
            Event e = Events.At("hit" + k, at);
            sum = sum * 31 + e.Thing.Place * 7 + e.Other.Uses + (int)e.Kind * 5 + (int)(e.Number * 2) + Hash(e.Text);
        }
        return sum;
    }

    public static int Held(int k)
    {
        Ui.Focus(World.Find("button" + k));
        Physics.Pause(k > 0);
        return k + 1;
    }

    // A number written with the invariant culture named, and with digits that may be left out.
    public static int Written(int seed, int which)
    {
        double[] set = { 2.675, 0.125, 16777217.0 * 3, 0, -0.0, 0.04, -0.04, 0.05, 0.25, 0.35, 2.5, 0.95, 0.949999, 9.96, 1e15, 1e16, 123456789.125, 1.0 / 3, -2.0 / 3, 5e-324, 1.7976931348623157e308, 0.0 / Zero(seed), 1.0 / Zero(seed), -1.0 / Zero(seed) };
        int sum = seed;
        uint state = (uint)seed * 2654435761u + 1;
        for (int at = 0; at < set.Length + 200; at++)
        {
            state = state * 1664525u + 1013904223u;
            double v = at < set.Length ? set[at] : ((int)(state >> 8) - 8388608) / (double)(1 << (int)(state & 15)) / 3.0;
            float f = (float)v;
            string said = which switch
            {
                0 => v.ToString("0.#", CultureInfo.InvariantCulture),
                1 => v.ToString("0.0", CultureInfo.InvariantCulture),
                2 => v.ToString("0.###"),
                3 => f.ToString("0.##", CultureInfo.InvariantCulture),
                4 => v.ToString(CultureInfo.InvariantCulture),
                // A `float` is cut at seven digits first, and then at the last place.
                5 => f.ToString("0.00"),
                6 => $"{f:0.0}|{f:0.000}|{f:F2}",
                _ => ((int)(state >> 20)).ToString(CultureInfo.InvariantCulture),
            };
            sum = sum * 31 + Hash(said);
        }
        return sum;
    }

    static double Zero(int seed) => seed - seed;

    // One `char`'s case: every code unit there is, 512 a call.
    public static int Cased(int from)
    {
        int sum = from;
        for (int c = from; c < from + 512; c++) sum = sum * 31 + char.ToUpperInvariant((char)c) + 3 * char.ToLowerInvariant((char)c);
        return sum;
    }

    public static int Ends(int k)
    {
        double[] ds = { 0, -1, 1.7976931348623157e308, 1.0 / Zero(k), -1.0 / Zero(k), 0.0 / Zero(k), k };
        int sum = 0;
        foreach (double d in ds)
        {
            float f = (float)d;
            sum = sum * 3 + (double.IsInfinity(d) ? 1 : 0) + (double.IsPositiveInfinity(d) ? 2 : 0) + (double.IsNegativeInfinity(d) ? 4 : 0) + (double.IsFinite(d) ? 8 : 0);
            sum = sum * 3 + (float.IsInfinity(f) ? 1 : 0) + (float.IsPositiveInfinity(f) ? 2 : 0) + (float.IsNegativeInfinity(f) ? 4 : 0) + (float.IsFinite(f) ? 8 : 0);
        }
        return sum;
    }

    // A tuple of whole numbers where one of `double`s is wanted, through a `?:`.
    static (double X, double Y, double Z, double W) Lie(int k) => k < 1 ? (0, 0, 0, 1) : (k / 2.0, 0, -k, k * 0.5);

    static (double X, long Y, float Size) Place(int k) => k == 0 ? (-318, 106, 60) : k == 1 ? (k, 'a', k) : (-326 + k * 48, -6, 44);

    public static int Laid(int k)
    {
        var t = Lie(k);
        var p = Place(k);
        return (int)(t.X * 8 + t.Y * 4 + t.Z * 2 + t.W) + (int)p.X * 3 + (int)p.Y * 5 + (int)p.Size;
    }

    // A tuple taken apart into names of wider types: each item widened as it is put.
    public static int Sized(int k)
    {
        (float W, float H) pair = (k + 0.5f, k * 2);
        double wide, high;
        (wide, high) = pair;
        Pose p = default;
        (p.X, p.Z) = pair;
        (p.Big, double d) = (k * 3, k);
        (long big, float small) = (k, (char)(k + 65));
        return (int)(wide * 2 + high + p.X * 4 + p.Z * 8 + d * 16) + (int)p.Big + (int)big + (int)small;
    }

    static int Find(int k) => k % 3 == 0 ? -1 : k;

    public static int Matched(int which, int k)
    {
        (double X, double Z)? errand = k > 0 ? (k, k * 2.0) : null;
        string word = k > 0 ? "abcdef".Substring(0, k) : null;
        int[] counts = k > 0 ? new int[k] : null;
        var list = k > 0 ? new List<int> { k, k } : null;
        switch (which)
        {
            case 0: return Find(k) is int at && at >= 0 ? at : -5;
            case 1: return errand is (double ex, double ez) ? (int)(ex + ez) : -1;
            case 2: return (k, k + 1) is ( > 0, int b) ? b : -2;
            case 3: return word is { Length: > 2 } w ? w.Length * 10 + w[0] : -3;
            case 4: return list is { Count: >= 2 } ? 4 : -4;
            case 5: return k switch { 0 => 10, var other => other * 2 };
            case 6: return counts is { Length: 3 or 5 } some ? some.Length : -6;
            case 7: return errand is (_, > 3.5) ? 7 : -7;
            case 8: return Find(k) is var found ? found + 1 : -8;
            default: return (errand, k) is (var pair, >= 0) && pair is (double x, _) ? (int)x : -9;
        }
    }

    // `text += more`, of a name and of an element found once.
    public static int Joined(int k)
    {
        string s = "a";
        s += k;
        s += k > 1 ? "big" : "small";
        string[] parts = { "x", "y" };
        int at = 0;
        parts[at++ % 2] += s;
        parts[at++ % 2] += null;
        string none = null;
        none += 'c';
        none += 2.5;
        return Hash(parts[0] + "|" + parts[1] + "|" + none) + at;
    }

    static int Sum(int scale, params int[] xs)
    {
        int sum = xs.Length;
        foreach (int x in xs) sum += x * scale;
        return sum;
    }

    static int Next(ref int turn) => turn++;

    public static int Summed(int k)
    {
        int turn = k;
        return Sum(2) + Sum(k, 1, 2, k) * 10 + Sum(3, new[] { k, k }) * 100 + Sum(Next(ref turn), Next(ref turn), Next(ref turn)) * 1000;
    }

    sealed class Tally
    {
        public int Turns;
        public int Turn(int at)
        {
            Turns = Turns * 10 + at;
            return at;
        }
        public float[] Bag(int k)
        {
            Turns = Turns * 10 + 9;
            return k > 7 ? null : new float[] { 1, 2, 3 };
        }
    }

    // A place read and written inside an expression (`++`, `+=` as a value) is found at its
    // turn: not before what comes first, and not at all where a `&&` or a `?:` does not go.
    public static int Stepped(int k)
    {
        var t = new Tally();
        int[] counts = { 5, 6, 7 };
        bool far = t.Turn(1) > k && counts[t.Turn(2)]++ > 5;
        bool fell = t.Turn(3) < k && (t.Bag(k)[t.Turn(k % 4)] += t.Turn(4)) >= 4; // stop: stepped
        int left = k > 2 ? (counts[t.Turn(1)] -= 2) : ++counts[t.Turn(2)];
        return t.Turns + (far ? 7 : 0) + (fell ? 11 : 0) + left * 13 + counts[0] + counts[2] * 3;
    }

    // An element counted from the end: `^1` the last, `^0` one past it.
    public static int FromEnd(int k)
    {
        int[] xs = k > 4 ? null : new[] { 3, 5, 7 };
        return xs[^1] * 100 + xs[^(k % 4 + 1)]; // stop: ended
    }

    // An object's copy of itself: another object, holding what the first holds.
    public static int Cloned(int k)
    {
        var a = new Stall { Stock = k };
        Stall b = a.Again();
        b.Stock++;
        b.Counts[0] += k;
        b.Name += "!";
        Stall none = k > 5 ? null : b;
        Stall c = none.Again(); // stop: cloned
        return a.Stock * 100 + b.Stock * 10 + a.Counts[0] + Hash(a.Name) - Hash(b.Name) + c.Stock;
    }
}
