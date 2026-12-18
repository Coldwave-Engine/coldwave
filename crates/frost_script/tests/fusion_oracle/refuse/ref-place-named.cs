// Fusion refuses: line 10: passing the column `X` by `ref` to `Bump`, where `Bump` names the column `X` itself (the method is given the value and gives back what it left in it, which is .NET's result only when nothing else can reach the place while it runs) is not in Fusion, the part of C# that runs with no .NET under it: `ref body.X[0]`
// A row of a column handed by `ref` to a method that reads the same column itself: under .NET it would see what it wrote through the `ref`, and Fusion hands it the value.
using Coldwave;
[FusionCompile]
public static class Refs
{
    static void Bump(ref float x, BodyColumns body) { x += 1f; x += body.X[0]; }
    public static void Step(float dt, BodyColumns body)
    {
        Bump(ref body.X[0], body);
    }
}
