// Fusion refuses: line 10: a local of columns that is not only another name for a part of a bundle the method was handed (one given `f.Part` where it is declared, and then only read through: its columns, its rows, its own methods, or handed on as columns) is not in Fusion, the part of C# that runs with no .NET under it: `var b = body;`
// A local of columns is a part's other name only when it is given a part of a bundle the method was handed: the walk knows which columns a method takes by its parameters.
using Coldwave;
public ref struct Tick { public float Dt; public BodyColumns Body; }
[FusionCompile]
public static class Named
{
    public static void Step(float dt, BodyColumns body)
    {
        var b = body;
        for (int i = 0; i < b.Rows; i++) b.X[i] += dt;
    }
}
