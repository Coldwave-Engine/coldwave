// Fusion's: a list made of a dictionary's keys or values (docs/fusion-native.md, "A list of
// a dictionary's keys"), in the shape a 3D kart racer prunes a dictionary as it boots:
// `foreach (string k in new List<string>(d.Keys)) if (...) d.Remove(k);`. Keys are added,
// removed (their slots taken again) and cleared, so the order a `foreach` goes over them is
// not the order they were added in; the lists are of strings, whole numbers and doubles.
// A dictionary is made of `params` tuples whose last item is an array.
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Keys
{
    static Dictionary<string, int> owners = new Dictionary<string, int>();
    static Dictionary<int, double> times = new Dictionary<int, double>();
    // Made of tuples whose last item is an array, handed as `params`.
    static Dictionary<string, string[]> lines = Set(("go", new[] { "GO!", "now" }), ("lap", new[] { "LAP" }));

    static Dictionary<string, string[]> Set(params (string on, string[] said)[] e)
    {
        var d = new Dictionary<string, string[]>();
        foreach (var (on, said) in e) d[on] = said;
        return d;
    }

    public static void Step(float dt, MoteColumns mote)
    {
        int n = (int)mote.Seen[0];
        mote.Seen[0] = n + 1;
        owners[$"o{n % 7}"] = n;
        times[n % 5] = n * 0.5;
        if (n % 3 == 0) owners.TryAdd($"x{n % 4}", -n);
        // Pruned through a copy of its keys: removing while going over the copy is allowed.
        foreach (string k in new List<string>(owners.Keys))
            if (owners[k] % 4 == n % 4) owners.Remove(k);
        if (n % 11 == 10) owners.Clear();
        var keys = new List<string>(owners.Keys);
        var held = new List<int>(owners.Values);
        var spans = new List<double>(times.Values);
        var slots = new List<int>(times.Keys);
        keys.Add("end");
        if (slots.Count > 0) times.Remove(slots[0]);
        double sum = 0;
        foreach (double s in spans) sum += s;
        string said = lines[n % 2 == 0 ? "go" : "lap"][0];
        foreach (int h in held) said += $"{h},";
        foreach (int s in slots) said += $"/{s}";
        World.Set(World.Find("board"), "Text", "text", $"{n}: {string.Join(",", keys)} | {said} | {sum:F2} {keys.Count}/{owners.Count}");
        for (int row = 1; row < mote.Rows; row++) mote.Seen[row] = row < held.Count ? held[row] : (float)sum;
    }
}
