// Fusion's: a `break` that leaves a `switch` from inside one of its statements, a
// constructor that hands on to another of its class (`: this(...)`), and `lock`
// (docs/fusion-native.md, "A `break` inside a section", "A constructor that calls another",
// "`lock`"), in the shapes a 3D kart racer has them: `if (!near) break;` in a section, a
// state made from a track by handing on to the constructor that takes its numbers, and a
// cache of objects made once, filled under `lock`.
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public class Part
{
    public static int Made;
    public int Id = ++Made;
    public int Base;
    public Part(int b) { Base = b * 3; }
}

// Hands on twice: the fields' own values are given once, by the last one, which calls the
// class above's; each body runs after the one it handed on to.
[FusionCompile]
public sealed class Ring : Part
{
    public int Turns = 7;
    public int Size, Spokes, Order;
    public double[] Marks = new double[3];
    public Ring(int size, int spokes, double mark = 0.5) : base(size + spokes)
    {
        Size = size; Spokes = spokes; Marks[0] = mark; Order = Order * 10 + 1;
    }
    public Ring(int size) : this(size, size * 2) { Order = Order * 10 + 2; Turns++; }
    public Ring() : this(Part.Made % 5 + 1) { Order = Order * 10 + 3; Marks[1] = Turns; }
    public Ring(string named) : this(named.Length, Twice(named.Length), mark: named.Length / 4.0) { Order = Order * 10 + 4; }
    static int Twice(int n) { Made += 100; return n * 2; }
    public double Sum => Size * 1000 + Spokes * 100 + Turns * 10 + Order + Base + Id + Marks[0] + Marks[1];
}

[FusionCompile]
public static class Passes
{
    static readonly Dictionary<string, Ring> cache = new Dictionary<string, Ring>();
    static readonly List<int> order = new List<int>();

    // A cache filled under `lock`, left with `return` from inside it.
    static Ring Cached(string key)
    {
        lock (cache)
        {
            if (cache.TryGetValue(key, out var hit)) return hit;
            var made = key.Length % 2 == 0 ? new Ring(key) : new Ring(key.Length);
            lock (order) order.Add(made.Id);
            cache[key] = made;
            if (cache.Count > 6) cache.Clear();
            return made;
        }
    }

    static int Chosen(int n, bool near)
    {
        int r = 0;
        for (int i = 0; i < n; i++)
        {
            switch (i % 5)
            {
                case 0: r += 1; break;
                case 1:
                    if (!near) break;
                    r += 10;
                    break;
                default:
                    r -= 1;
                    if (r < -3) break;
                    r -= 2;
                    break;
                case 2:
                    // Its own loop's `break` leaves that loop; the next leaves the `switch`.
                    for (int j = 0; j < 4; j++) { if (j == i % 3) break; r += 100; }
                    if (r > 900) break;
                    r += 1000;
                    break;
                case 3:
                    while (true) { r += 7; if (r % 3 == 0) break; }
                    if (near) { if (i > 4) break; r *= 2; }
                    if (i == n - 1) return -r;
                    break;
            }
            r += 3;
        }
        return r;
    }

    static string Named(string s, int n)
    {
        string said = "";
        switch (s)
        {
            case "go":
                if (n % 2 == 0) break;
                said = "odd";
                break;
            case null:
                said = "none";
                break;
            default:
                foreach (char c in s) { if (c == 'x') break; said += c; }
                if (said.Length > 2) break;
                said += "!";
                break;
        }
        return said + n;
    }

    public static void Step(float dt, MoteColumns mote)
    {
        int n = (int)mote.Seen[0];
        mote.Seen[0] = n + 1;
        int chosen = Chosen(n % 13, n % 3 != 0);
        string[] keys = { "go", "lap", "boxx", "tent", "a", "ringer" };
        var ring = Cached(keys[n % keys.Length] + (n % 4 == 0 ? "" : keys[(n / 3) % keys.Length]));
        var fresh = n % 2 == 0 ? new Ring() : new Ring(n % 7);
        string named = Named(n % 7 == 0 ? null! : keys[n % 6], n);
        mote.Seen[1] = chosen;
        mote.Seen[2] = (float)(ring.Sum + fresh.Sum);
        World.Set(World.Find("board"), "Text", "text", $"{n}: {chosen} {named} {ring.Sum} {fresh.Sum} {fresh.Order} {Part.Made} {order.Count} {(order.Count > 0 ? order[order.Count - 1] : -1)}");
    }
}
