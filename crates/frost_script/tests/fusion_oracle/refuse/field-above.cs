// Fusion refuses: line 7: `Size` of `Sprout` has the name of a field of a class above it: it is not in Fusion, the part of C# that runs with no .NET under it
// A field is found by its name: two of one name in a line of classes would be one place in Fusion and two in .NET.
using Coldwave;
[FusionCompile]
public class Seed { public int Size; }
[FusionCompile]
public sealed class Sprout : Seed { public new int Size; }
[FusionCompile]
public static class Garden
{
    public static void Step(float dt, BodyColumns body) { body.X[0] = new Sprout().Size; }
}
