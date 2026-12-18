// Fusion refuses: line 16: writing a number of a bundle the method was handed (a bundle's numbers are handed on as values, so it would write its own copy, where C# writes the caller's) is not in Fusion, the part of C# that runs with no .NET under it: `f.Dt`
// A bundle's numbers go on as values: a write to one here would never reach the caller's.
using Coldwave;
public ref struct Tick { public float Dt; public BodyColumns Body; }
[FusionCompile]
public static class Halved
{
    public static void Step(float dt, BodyColumns body)
    {
        var f = new Tick { Dt = dt, Body = body };
        Half(ref f);
        body.X[0] = f.Dt;
    }
    static void Half(ref Tick f)
    {
        f.Dt *= 0.5f;
    }
}
