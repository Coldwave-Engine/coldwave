// Fusion refuses: line 15: `OnScene` in a class not marked `[FusionCompile]` (the engine calls it as a scene starts, and Fusion compiles a marked class alone) is not in Fusion, the part of C# that runs with no .NET under it: `Begin.OnScene`
// What the engine calls as a scene starts would never run in a class Fusion does not compile.
using Coldwave;
[State] public struct Game { public int Scenes; }
[FusionCompile]
public static class Sim
{
    public static void Step(float dt, ref Game game, BodyColumns body)
    {
        for (int i = 0; i < body.Rows; i++) body.X[i] += dt;
    }
}
public static class Begin
{
    public static void OnScene(string scene, ref Game game) { game.Scenes++; }
}
