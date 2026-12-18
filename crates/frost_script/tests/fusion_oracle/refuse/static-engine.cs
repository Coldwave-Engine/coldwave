// Fusion refuses: line 5: `Asks` asks the engine as it begins (`Tuning.Get("speed")`), and what a class gives its static fields is worked out before the first step, when there is no world to ask (ask in the first step): it is not in Fusion, the part of C# that runs with no .NET under it
// A class's static fields are given their values before the first step, when there is no world to ask.
using Coldwave;
[FusionCompile]
public static class Asks
{
    static double speed = Tuning.Get("speed");
    public static void Step(float dt, BodyColumns body) { body.X[0] = (float)speed; }
}
