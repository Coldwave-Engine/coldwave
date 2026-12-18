// Fusion refuses: line 10: the static field `Count` of `Outside`, a class that is not marked `[FusionCompile]` (Fusion keeps the static fields of the classes it compiles, and no other's) is not in Fusion, the part of C# that runs with no .NET under it: `Outside.Count`
// A static field of a class with no mark: Fusion keeps the static fields of the classes it compiles.
using Coldwave;
public static class Outside { public static int Count; }
[FusionCompile]
public static class Reads
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = Outside.Count;
    }
}
