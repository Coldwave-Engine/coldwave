// Fusion's: the game's saves in a step (docs/fusion-native.md, "Saves"), in the shapes a 3D
// kart racer keeps its progress in: `Save.Get` of a slot that holds nothing and of one that
// holds a table, `Save.Set` of `new Table().Set(...)` chains of numbers, truths and texts
// (a text that is none among them), `Remove`, `Save.Delete` and `Save.Slots`. What a step
// reads back is what an earlier step kept, so the saves are held as the world is.
using Coldwave;

[FusionCompile]
public static class Saves
{
    // A table a static field holds, changed in every step: the world keeps its paths and
    // values, not how many times it was changed (no more than .NET's enumerator version),
    // so a `foreach` over its paths after it is put back counts from the table made again.
    static Table held = new Table();

    public static void Step(float dt, MoteColumns mote)
    {
        int n = (int)mote.Seen[0];
        mote.Seen[0] = n + 1;
        Table? best = Save.Get("best");
        double time = best == null ? -1 : best.GetNumber("time", -2);
        bool on = best != null && best.GetBool("music");
        string grade = best?.GetString("grade", "none") ?? "nothing";
        string none = best?.GetString("none", "unset") ?? "-";
        if (n % 3 == 0) Save.Set("best", new Table().Set("time", n * 1.5 + 0.1).Set("music", n % 2 == 0).Set("grade", n % 4 == 0 ? "S" : "A+").Set("none", (string?)null).Set("count", n));
        if (n % 5 == 4) Save.Set("cfg", new Table().Set("a", 1).Set("b", "two").Remove("a").Set("c", 1e300 * n));
        if (n % 7 == 6) Save.Delete("cfg");
        held.Set($"n{n % 4}", n).Remove($"n{(n + 2) % 4}");
        double sum = 0;
        foreach (string path in held.Paths) sum += held.GetNumber(path, 0) * (path.Length + 1);
        string[] slots = Save.Slots();
        Table? cfg = Save.Get("cfg");
        int count = cfg == null ? -1 : cfg.Count("") + (cfg.Has("a") ? 10 : 0) + (cfg.Has("b") ? 100 : 0);
        World.Set(World.Find("board"), "Text", "text", $"{n}: {time} {on} {grade} {none} {slots.Length} {string.Join(",", slots)} {count} {(cfg == null ? 0 : cfg.GetNumber("c", 0))} {sum}");
        for (int row = 1; row < mote.Rows; row++) mote.Seen[row] = (float)time + row;
    }
}
