// Fusion refuses: line 11: comparing two objects for being the same one (where an object is in the step's arena is not a number Fusion gives out) is not in Fusion, the part of C# that runs with no .NET under it: `a == b`
// An object of no fields takes no room in the step's arena, so two of them can be at one address.
using Coldwave;
[FusionCompile] public sealed class Cell { }
[FusionCompile]
public static class Same
{
    public static void Step(float dt, BodyColumns body)
    {
        Cell a = new Cell(), b = new Cell();
        if (a == b) body.X[0] = 1f;
    }
}
