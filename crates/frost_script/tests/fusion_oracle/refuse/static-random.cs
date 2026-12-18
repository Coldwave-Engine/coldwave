// Fusion refuses: line 7: the static field `dice`, a `System.Random`: a random source is not kept in a static field (what .NET's own has drawn cannot be read back out of it to put a game back to an earlier moment; `World.Random` is the game's own): it is not in Fusion, the part of C# that runs with no .NET under it
// A random source kept in a static field: what .NET's own has drawn cannot be read back out of it.
using Coldwave;
[FusionCompile]
public static class Dice
{
    static System.Random dice = new System.Random(7);
    public static void Step(float dt, BodyColumns body) { body.X[0] = dice.Next(6); }
}
