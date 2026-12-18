// Fusion refuses: line 10: `Dot` of a vector of floats (.NET adds the lanes in another order on each processor) is not in Fusion, the part of C# that runs with no .NET under it: `Vector128.Dot(v, v)`
// .NET's own routes would differ from one another, so no route may compile it.
using System.Runtime.Intrinsics;
using Coldwave;
[FusionCompile]
public static class Dots
{
    public static void Step(float dt, BodyColumns body)
    {
        var v = Vector128.Create(dt); body.X[0] = Vector128.Dot(v, v);
    }
}
