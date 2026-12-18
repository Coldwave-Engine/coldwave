// Fusion refuses: line 9: a `Random` with no seed (it would be another game each time it is played) is not in Fusion, the part of C# that runs with no .NET under it: `new System.Random()`
// A `Random` with no seed draws from the clock: another game on every run.
using Coldwave;
[FusionCompile]
public static class Dice
{
    public static void Step(float dt, BodyColumns body)
    {
        var dice = new System.Random();
        body.X[0] = dice.Next(3);
    }
}
