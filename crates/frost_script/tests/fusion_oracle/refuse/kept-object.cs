// Fusion refuses: line 6: `Board` of `Game` is kept from one step to the next, and a `Board`, which lives in the step's arena and is gone when the step ends: it is not in Fusion, the part of C# that runs with no .NET under it
// An object a step made, kept to the next step: refused, as an array is.
using Coldwave;
[FusionCompile] public sealed class Board { public int Size; }
[State]
public struct Game { public Board Board; }
[FusionCompile]
public static class Keeps
{
    public static void Step(float dt, ref Game game, BodyColumns body) { game.Board = new Board(); }
}
