// Fusion refuses: line 10: calling `Net.State` (of the engine's calls Fusion has not yet `Net.Host`, `Net.Join`, `Net.State`, `World.GetText` and the names calls had before they were renamed) is not in Fusion, the part of C# that runs with no .NET under it: `Net.State()`
// Ten answers in one text, one of them a number by its place: not walked yet.
using Coldwave;
[State] public struct Game { public int Turns; public Thing Hero; }
[FusionCompile]
public static class Sim
{
    public static void Step(float dt, ref Game game, BodyColumns body)
    {
        if (Net.State().Joined > 0) game.Turns++;
    }
}
