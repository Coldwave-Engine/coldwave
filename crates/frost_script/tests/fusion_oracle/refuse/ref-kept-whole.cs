// Fusion refuses: line 13: passing `Score` by `ref` to a call that is handed what the script keeps too (the method is given the value and gives back what it left in it, which is .NET's result only when nothing else can reach the place while it runs) is not in Fusion, the part of C# that runs with no .NET under it: `ref game.Score`
// The method could write the field through what it is handed whole, and .NET would see that write.
using Coldwave;
[State] public struct Game { public int Score; }
[FusionCompile]
public static class Twice
{
    static void Both(ref Game whole, ref int score) { whole.Score = 5; score += 1; }

    public static void Step(float dt, ref Game game, BodyColumns body)
    {
        body.X[0] = game.Score;
        Both(ref game, ref game.Score);
    }
}
