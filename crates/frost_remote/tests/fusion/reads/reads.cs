// Fusion's: `World.Get` of names written in the code, which the module reads by the field
// key its site resolved once the host has lent it (docs/fusion-native.md, "A `World.Get`
// read by its key"), and by the names where the host does not read it so: a truth, a text,
// a part the step is lent and wrote first, a thing that is gone. Under .NET the library
// reads by `FieldSite.Get`. And texts the step made, set by names written in the code. Sets of the same fields are handed over when the step ends, so
// a read after a set still sees the world before it, on both routes.
using Coldwave;

[State]
public struct Counted
{
    public int Steps;
    public Thing Made;
}

[FusionCompile]
public static class Reads
{
    public static void Step(float dt, MoteColumns mote, ref Counted kept)
    {
        int n = ++kept.Steps;
        Thing a = World.Find("a");
        // A float, an int, a double, and a truth read as a number.
        double sum = World.Get(a, "Spot", "x") + World.Get(a, "Spot", "count") + World.Get(a, "Spot", "wide")
            + World.Get(a, "Spot", "on");
        bool some = World.GetBool(a, "Spot", "count");
        string text = World.GetString(a, "Spot", "text");
        World.Set(a, "Spot", "seen", sum + (some ? 1 : 0) + text.Length);
        World.Set(a, "Spot", "x", n * 0.5);
        World.Set(a, "Spot", "count", n % 5);
        World.Set(a, "Spot", "on", n % 3 == 0);
        World.Set(a, "Spot", "text", "n" + n);
        // Read after its set in the same step: the world before the set.
        World.Set(a, "Spot", "wide", World.Get(a, "Spot", "x"));
        // A part the step is lent, written before it is read: the read sees the write.
        for (int row = 0; row < mote.Rows; row++) mote.Seen[row] += row + 1;
        Thing m = World.Find("mote_1");
        World.Set(a, "Transform", "y", World.Get(m, "Mote", "seen"));
        // A thing made, read while it is there; then gone, and its slot made another's.
        if (World.Has(kept.Made, "Spot"))
            World.Set(a, "Transform", "x", World.Get(kept.Made, "Spot", "x") + World.Get(kept.Made, "Spot", "count"));
        if (n % 7 == 4) World.Despawn(kept.Made);
        if (n % 7 == 1) kept.Made = World.Spawn("Spot", name: "made_" + n);
        // Texts the step made, set by names written in the code: written down (by the module
        // in its ring's text area, under Fusion) and handed over as the step ends; one step
        // writes more text than that area holds, and those after are asked at once.
        string pad = "";
        for (int i = 0; i < 15; i++) pad += "0123456789";
        int texts = n % 5 == 0 ? 40 : 2;
        for (int k = 0; k < texts; k++) World.Set(a, "Spot", "text", pad + k + ":" + n);
        // One site read many times a step.
        double t = 0;
        for (int k = 0; k < 50; k++) t += World.Get(m, "Transform", "x") + k;
        World.Set(m, "Transform", "y", t / 50);
    }
}
