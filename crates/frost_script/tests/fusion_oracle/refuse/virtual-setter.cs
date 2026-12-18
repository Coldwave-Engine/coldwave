// Fusion refuses: line 9: writing a virtual property (which property runs is chosen while the step runs) is not in Fusion, the part of C# that runs with no .NET under it: `lamp.Glow`
// Which setter of a virtual property runs is chosen while the step runs: writing one is not in Fusion yet.
using Coldwave;
[FusionCompile]
public class Lamp { public virtual float Glow { get; set; } }
[FusionCompile]
public static class Lamps
{
    public static void Step(float dt, BodyColumns body) { var lamp = new Lamp(); lamp.Glow = 2f; body.X[0] = lamp.Glow; }
}
