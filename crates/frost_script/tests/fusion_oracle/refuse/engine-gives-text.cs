// Fusion refuses: line 10: calling `World.Tagged` (of the engine's calls a `[FusionCompile]` class has those that take numbers, truths, things and texts and give numbers, truths and things, and `World.GetString`, `Input.Keys`, `Events.At`, `Scene.Name`, `Data.Get`, `Save.Get` and `Save.Slots`, which give text; this one gives a list back, or is not Fusion's yet) is not in Fusion, the part of C# that runs with no .NET under it: `World.Tagged("foe")`
// A call that gives a list back makes an array for every call; the texts of an answer cross (`World.GetString`, `Input.Keys`), the lists do not yet.
using Coldwave;
[State] public struct Game { public int Turns; public Thing Hero; }
[FusionCompile]
public static class Sim
{
    public static void Step(float dt, ref Game game, BodyColumns body)
    {
        if (World.Tagged("foe").Length > 0) game.Turns++;
    }
}
