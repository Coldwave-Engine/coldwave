// Fusion refuses: line 5: `Name` of `Game` is kept from one step to the next, and a `string`, which lives in the step's arena and is gone when the step ends: it is not in Fusion, the part of C# that runs with no .NET under it
// A string a step made, kept to the next step: it lives in the step's arena.
using Coldwave;
[State]
public struct Game { public int Turns; public string Name; }
[FusionCompile]
public static class Words
{
    public static void Step(float dt, ref Game game, BodyColumns body) { game.Turns++; }
}
