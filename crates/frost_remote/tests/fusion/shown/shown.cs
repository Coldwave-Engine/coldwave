// Fusion's: `IReadOnlyList<T>` and `IReadOnlyDictionary<K, V>` (docs/fusion-native.md,
// "Read-only lists and dictionaries"), in the shapes a 3D kart racer keeps its tables in:
// `static readonly IReadOnlyList<string> Names = new[] { ... }`, a dictionary of records made
// with `new Dictionary<...> { ... }`, one of arrays, a list handed out as read-only and grown
// behind it, one given both an array made where it is given and a list, and a method that
// takes one. What is read through the interface is what was
// written through the array, the list or the dictionary itself, as under .NET.
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public sealed class Owner
{
    public string Name;
    public int Speed;
}

[FusionCompile]
public static class Shown
{
    static readonly string[] Labels = { "fizz", "mo", "rye", "tock" };
    public static IReadOnlyList<string> Names => Labels;
    static readonly IReadOnlyList<int> Points = new[] { 10, 8, 6, 4, 2, 1 };
    static readonly IReadOnlyList<string> Medals = new[] { null, "BRONZE", "SILVER", "GOLD" };
    static readonly IReadOnlyDictionary<string, Owner> Owners = new Dictionary<string, Owner>
    {
        ["charlie"] = new Owner { Name = "Charlie", Speed = 3 },
        ["moon"] = new Owner { Name = "Moon", Speed = 5 },
    };
    static readonly IReadOnlyDictionary<string, IReadOnlyList<int>> Laps = new Dictionary<string, IReadOnlyList<int>>
    {
        ["sugar"] = new[] { 3, 1, 4 },
        ["river"] = new int[0],
    };
    // A list grown behind its read-only face: the face sees each item added.
    static readonly List<double> times = new List<double>();
    static readonly IReadOnlyList<double> Times = times;
    // Given an array made where it is given and a list: both are lists of their items.
    static readonly IReadOnlyList<long> Base = new[] { 7L, 11L, 13L };
    static IReadOnlyList<long> layouts;
    static IReadOnlyList<long> Layouts
    {
        get
        {
            if (layouts != null) return layouts;
            var l = new List<long>(Base);
            foreach (long b in Base) l.Add(b * 100);
            return layouts = l;
        }
    }
    static readonly Dictionary<string, int> wins = new Dictionary<string, int>();
    static readonly IReadOnlyDictionary<string, int> Wins = wins;

    static int IndexOf(IReadOnlyList<string> list, string s)
    {
        for (int i = 0; i < list.Count; i++) if (list[i] == s) return i;
        return -1;
    }

    public static void Step(float dt, MoteColumns mote)
    {
        int n = (int)mote.Seen[0];
        mote.Seen[0] = n + 1;
        Labels[n % 4] = n % 3 == 0 ? "tock" : Labels[(n + 1) % 4];
        times.Add(n * 0.25);
        if (times.Count > 5) times.RemoveAt(0);
        string who = Names[n % Names.Count];
        wins[who] = Wins.TryGetValue(who, out int had) ? had + Points[n % Points.Count] : Points[0];
        int score = 0;
        foreach (int p in Points) score += p * (n % 3);
        double sum = 0;
        foreach (double t in Times) sum += t;
        string medal = Medals[n % Medals.Count] ?? "none";
        int speed = Owners.TryGetValue(n % 2 == 0 ? "moon" : "charlie", out Owner? o) ? o.Speed : -1;
        if (Owners.ContainsKey("leo")) speed = 0;
        long built = Layouts[n % Layouts.Count] + Base[n % Base.Count] * Base.Count;
        int laps = 0;
        foreach (var pair in Laps) laps += pair.Value.Count * pair.Key.Length;
        IReadOnlyList<int> sugar = Laps["sugar"];
        string said = $"{n}: {who} {IndexOf(Names, "tock")} {medal} {score} {sum:F2} {Times.Count} {speed} {Owners["moon"].Name} {laps} {sugar[n % sugar.Count]} {Wins.Count} {built}";
        foreach (KeyValuePair<string, int> won in Wins) said += $" {won.Key}={won.Value}";
        // Padded as a results table pads its columns: wider, as wide, and narrower than asked.
        said += $" [{who.PadRight(6, '.')}|{medal.PadLeft(n % 9)}|{who.PadRight(n % 5)}]";
        World.Set(World.Find("board"), "Text", "text", said);
        for (int row = 1; row < mote.Rows; row++) mote.Seen[row] = row < Times.Count ? (float)Times[row] : wins.Count;
    }
}
