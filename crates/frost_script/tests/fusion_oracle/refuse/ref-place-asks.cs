// Fusion refuses: line 10: passing the column `X` by `ref` to `Bump`, where `Bump` calls `World.Get`, which reads the world's columns where they are (the method is given the value and gives back what it left in it, which is .NET's result only when nothing else can reach the place while it runs) is not in Fusion, the part of C# that runs with no .NET under it: `ref body.X[0]`
// A row of a column handed by `ref` to a method that asks the engine for a field: the engine reads the world's columns where they are, and the method holds the value. (One that asks what reads no column, `World.Find` or `World.Random`, is compiled.)
using Coldwave;
[FusionCompile]
public static class Refs
{
    static void Bump(ref float x) { x += 1f; x += (float)World.Get(World.Find("hero"), "Body", "x"); }
    public static void Step(float dt, BodyColumns body)
    {
        Bump(ref body.X[0]);
    }
}
