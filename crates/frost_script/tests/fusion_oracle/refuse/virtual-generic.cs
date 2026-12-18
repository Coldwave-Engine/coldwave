// Fusion refuses: line 11: a virtual method with type parameters (it would need one copy for each type and each class) is not in Fusion, the part of C# that runs with no .NET under it: `box.Pick(1f, 2f)`
// A virtual method with type parameters would need a copy for each type and each class below.
using Coldwave;
[FusionCompile]
public abstract class Box { public abstract T Pick<T>(T a, T b); }
[FusionCompile]
public sealed class Left : Box { public override T Pick<T>(T a, T b) => a; }
[FusionCompile]
public static class Boxes
{
    public static void Step(float dt, BodyColumns body) { Box box = new Left(); body.X[0] = box.Pick(1f, 2f); }
}
