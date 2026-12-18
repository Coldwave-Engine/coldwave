// Fusion refuses: line 6: `Names` of `Game` is kept from one step to the next, and a `System.Collections.Generic.List<string>`, which lives in the step's arena and is gone when the step ends: it is not in Fusion, the part of C# that runs with no .NET under it
// A kept list of numbers is made again every step from what the world keeps; one of texts is not.
using System.Collections.Generic;
using Coldwave;
[State]
public struct Game { public int Turns; public List<string> Names; }
[FusionCompile]
public static class Named
{
    public static void Step(float dt, ref Game game, BodyColumns body) { game.Turns++; }
}
