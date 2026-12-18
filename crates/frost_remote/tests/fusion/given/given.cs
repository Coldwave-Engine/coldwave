// Fusion's: a method that gives back a `ref` into an object's memory (docs/fusion-native.md,
// "A `ref` given back into an object's memory"), in the shape a 3D kart racer writes its
// events: it counts, writes and gives back where it wrote. On an object a static field
// holds and on one made in the step; its fallback a static field; a chain that writes a
// text made in the step through what it gives; two `ref`s to one element; the array
// replaced while a `ref` into it is held; and one such method giving what another gives.
using Coldwave;

public struct Mark
{
    public int Kind;
    public int Who;
    public double Value;
    public string Text;
}

[FusionCompile]
public sealed class Log
{
    public Mark[] Marks = new Mark[5];
    public int Count;
    public int Dropped;
    public static Mark Scratch;

    public ref Mark Emit(int kind, int who)
    {
        if (Count >= Marks.Length) { Dropped++; Scratch = default; return ref Scratch; }
        ref var e = ref Marks[Count++];
        e = default; e.Kind = kind; e.Who = who;
        return ref e;
    }

    public ref Mark Again(int who) => ref Emit(9, who);
}

[FusionCompile]
public static class Given
{
    static Log kept = new Log();

    static string Said(Log log)
    {
        string said = "";
        for (int at = 0; at < log.Count; at++)
        {
            ref var m = ref log.Marks[at];
            said += $"{m.Kind}.{m.Who}.{m.Value:F2}.{m.Text ?? "-"} ";
        }
        return said;
    }

    public static void Step(float dt, MoteColumns mote)
    {
        int n = (int)mote.Seen[0];
        mote.Seen[0] = n + 1;

        ref var a = ref kept.Emit(n % 4, n);
        a.Value = n * 0.5;
        a.Text = $"s{n}";
        kept.Emit(7, -n).Text = $"t{n * 3}";

        // Two names for one place: a write through one is seen through the other at once.
        if (kept.Count > 0)
        {
            ref var b = ref kept.Marks[kept.Count - 1];
            b.Value += 1;
            a.Value += b.Value;
        }
        // The array replaced while a `ref` into the old one is held: the write goes there.
        if (n % 5 == 0)
        {
            ref var c = ref kept.Emit(3, n);
            kept.Marks = new Mark[5];
            kept.Count = 0;
            c.Value = 99;
            c.Text = "gone";
        }
        ref var d = ref kept.Again(n);
        d.Value = d.Who * 0.25;
        if (n % 4 == 0) kept.Count = 0;

        // One made in the step, given back in the arena.
        var here = new Log();
        here.Emit(1, n).Value = n;
        ref var l = ref here.Again(-1);
        l.Text = "x";
        for (int i = 0; i < n % 7; i++) here.Emit(2, i).Value = i;

        World.Set(World.Find("board"), "Text", "text",
            $"{n}: {kept.Count}/{kept.Dropped} {Said(kept)}| {here.Count}/{here.Dropped} {Said(here)}| {Log.Scratch.Kind}.{Log.Scratch.Who}.{Log.Scratch.Value:F2}.{Log.Scratch.Text ?? "-"}");
        for (int row = 1; row < mote.Rows; row++) mote.Seen[row] = (float)(kept.Marks[row % 5].Value + here.Marks[row % 5].Value);
    }
}
