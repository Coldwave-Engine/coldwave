// Fusion's: what its step asks the engine to change is written down and handed over later,
// at a read that must see it (`World.Placed`) and when the step ends, as .NET's library
// does (docs/fusion-native.md, "The write buffer"). A change the engine refuses then is
// thrown at that read, where a `catch (EngineError)` takes it, and the changes asked after
// it are dropped; what the library asks at once is refused at once.
using System.Collections.Generic;
using Coldwave;

[State]
public struct Tallied
{
    public int Steps;
    public int Caught;
    public int AtOnce;
    public int Missed;
    public Thing Spark;
}

[FusionCompile]
public static class Written
{
    static readonly Dictionary<string, Thing> found = new();
    static readonly Dictionary<Thing, int> times = new();

    // A row of a column handed by `ref` to a method that finds a thing by a dictionary and
    // by the engine, neither of which reads the column: under .NET the `ref` is the row itself.
    static void Bumped(ref float trail, string name)
    {
        if (!found.TryGetValue(name, out Thing thing)) found[name] = thing = World.Find(name);
        times[thing] = times.TryGetValue(thing, out int before) ? before + 1 : 1;
        trail += thing.Is(Thing.None) ? 100 : times[thing];
    }

    public static void Step(float dt, ref Tallied kept, TallyColumns tally)
    {
        kept.Steps++;
        int k = kept.Steps;
        Thing board = World.Find("board"), bare = World.Find("bare");
        World.Set(board, "Tally", "after", k * 0.5);
        if (tally.Rows > 0) Bumped(ref tally.Trail[0], k % 2 == 0 ? "board" : "nowhere_" + k % 3);
        if (k % 4 == 1) kept.Spark = World.Spawn("Transform", "Mote", name: "spark_" + k);
        if (k % 3 == 0)
        {
            try
            {
                World.Set(board, "Transform", "y", k);
                // Refused when it is handed over: `bare` has no `Mote`. The step goes on.
                World.Set(bare, "Mote", "seen", k);
                kept.Missed++;
                // Asked after it, so dropped with it: a write, a thing made, a thing let go
                // (answered at once, and written down to be done after it), an event.
                World.Set(board, "Transform", "x", k);
                World.Spawn("Transform", name: "lost_" + k);
                World.Despawn(kept.Spark);
                World.Send("lost", board, k * 0.5);
                // Hands them over: the refusal is thrown here.
                kept.Missed += (int)World.Placed(board).X;
            }
            catch (EngineError) { kept.Caught++; }
        }
        // Refused at once, under .NET as here: names made as the step runs, a value the field
        // does not take, a part the game has not, a timer of no time, a place in a game in 2D.
        string part = "Mo" + "te";
        try { World.Set(bare, part, "seen", k); } catch (EngineError) { kept.AtOnce++; }
        try { World.Set(board, "Tally", "whole", k + 0.5); } catch (EngineError) { kept.AtOnce++; }
        try { World.Spawn("Transform", "Nope"); } catch (EngineError) { kept.AtOnce++; }
        try { World.Timer(0, "never"); } catch (EngineError) { kept.AtOnce++; }
        try { World.Place(board, 1, 2, 3, 0, 0, 0, 1); } catch (EngineError) { kept.AtOnce++; }
        if (k % 5 == 0) World.Timer(0.25, "tick_" + k, board);
        World.Set(board, "Tally", "caught", kept.Caught);
        World.Set(board, "Text", "text", $"STEP {k} CAUGHT {kept.Caught} AT ONCE {kept.AtOnce}");
        // Not caught: at a read (the step stops on the line of the write it refused), or
        // when the step ends (the same).
        double fail = Tuning.Get("fail");
        if (k == 10 && fail > 0)
        {
            World.Set(bare, "Mote", "seen", 1);
            if (fail == 1) World.Placed(board);
        }
    }
}
