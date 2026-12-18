// Fusion refuses: line 5: `Cells` of `Game` is kept from one step to the next, and a `int[]`, which lives in the step's arena and is gone when the step ends: it is not in Fusion, the part of C# that runs with no .NET under it
// What a script keeps lives from one step to the next; an array a step made does not.
using Coldwave;
[State]
public struct Game { public int Turns; public int[] Cells; }
[FusionCompile]
public static class Keeps
{
    public static void Step(float dt, ref Game game, BodyColumns body) { game.Turns++; }
}
