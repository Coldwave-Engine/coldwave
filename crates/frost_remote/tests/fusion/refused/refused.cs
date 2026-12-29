using System.Collections.Generic;
using Coldwave;

[State]
public struct Told
{
    public int Steps;
}

// Steps that run to their end and then have a change of theirs refused: a part set on a thing
// the step made without it, which the engine learns only once the thing is in the world. The
// static fields are then as they were before the step on every route, whether what they held
// was read before or not: `count` changes in every step, `made` and `said` take from the heap
// in some, and the refused steps are of each kind, two of them in a row (14 and 15).
[FusionCompile]
public static class Refused
{
    static int count;
    static string said = "";
    static List<int> made = new List<int>();

    public static void Step(float dt, ref Told told, MoteColumns mote)
    {
        // Counted in a column, which a refused step leaves written on both routes, so the step
        // after it is the next one.
        int steps = (int)mote.Seen[0] + 1;
        mote.Seen[0] = steps;
        told.Steps++;
        count++;
        made.Add(steps);
        if (steps % 4 == 0) said += steps + " ";
        if (steps % 30 == 0) made = new List<int>();
        mote.Sum[0] = count * 1000 + made.Count * 10 + said.Length;
        if (steps % 5 == 0 || steps % 7 == 0)
        {
            Thing thing = World.Spawn("Transform");
            World.Set(thing, "Mote", "seen", 1);
        }
    }
}
