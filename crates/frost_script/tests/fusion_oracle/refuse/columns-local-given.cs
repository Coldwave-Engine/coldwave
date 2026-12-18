// Fusion refuses: line 16: a local of columns that is not only another name for a part of a bundle the method was handed (one given `f.Part` where it is declared, and then only read through: its columns, its rows, its own methods, or handed on as columns) is not in Fusion, the part of C# that runs with no .NET under it: `var b = f.Body;`
// A local given another part after it is declared would be two parts under one name.
using Coldwave;
public ref struct Tick { public float Dt; public BodyColumns Body; }
[FusionCompile]
public static class Named
{
    public static void Step(float dt, BodyColumns body, BodyColumns other)
    {
        var f = new Tick { Dt = dt, Body = body };
        var g = new Tick { Dt = dt, Body = other };
        Move(ref f, ref g);
    }
    static void Move(ref Tick f, ref Tick g)
    {
        var b = f.Body;
        if (f.Dt > 1) b = g.Body;
        for (int i = 0; i < b.Rows; i++) b.X[i] += f.Dt;
    }
}
