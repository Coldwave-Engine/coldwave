// Fusion's: the texts it hands the engine are made while its step runs. It writes a text
// field with a line of numbers, finds things by names it joins, makes a thing under a name
// it joins and finds it by that name steps later, and sends an event, starts a tween and
// prints with texts made the same way. Under .NET each is a `string`; under Fusion a string
// of the step's arena, copied into the call's buffer as the call is made.
using Coldwave;

[State]
public struct Said
{
    public int Steps;
    public int Found;
    public Thing Last;
}

[FusionCompile]
public static class Texts
{
    static string Mote(int n) => "mote_" + n;

    public static void Step(float dt, ref Said kept)
    {
        kept.Steps++;
        Thing board = World.Find("board");
        // A text field written with a text made here: the world holds it, and its checksum.
        World.Set(board, "Text", "text", $"STEP {kept.Steps} X {kept.Steps * 0.25:F2} {(kept.Steps % 2 == 0 ? "even" : "odd")}");
        // Things found by names made here; `mote_2` is not there.
        for (int n = 0; n < 4; n++)
        {
            Thing found = World.Find(Mote(n));
            if (found.Place == 0) continue;
            kept.Found++;
            World.Set(found, "Mote", "se" + "en", World.Get(found, "Mo" + "te", "seen") + n);
        }
        // A thing made under a name made here, found by it on a later step, and removed.
        if (kept.Steps % 7 == 0) kept.Last = World.Spawn("Transform", "Mote", name: "spark_" + kept.Steps / 7);
        Thing old = World.Find("spark_" + (kept.Steps / 7 - 2));
        if (old.Place != 0 && kept.Steps % 7 == 3) World.Despawn(old);
        if (kept.Steps % 11 == 0) World.Send("said_" + kept.Steps % 3, board, "at " + kept.Steps);
        if (kept.Steps % 13 == 0) World.Tween(board, "Transform", kept.Steps % 2 == 0 ? "x" : "y", 20, 0.5, done: "done_" + kept.Steps);
        if (kept.Steps == 30) World.Print($"texts.cs found {kept.Found} by step {kept.Steps}");
    }
}
