// Fusion refuses: line 10: a bundle that was not made in this method with `new`, by braces or a constructor that name each part it is used for, out of the parts the method was lent (Fusion takes a bundle for the parts it was made of, by name) is not in Fusion, the part of C# that runs with no .NET under it: `Tick f = default;`
// A bundle is the parts it was made of, by name: one filled in afterwards names none.
using Coldwave;
public ref struct Tick { public float Dt; public BodyColumns Body; }
[FusionCompile]
public static class Late
{
    public static void Step(float dt, BodyColumns body)
    {
        Tick f = default;
        f.Body = body;
        f.Dt = dt;
        Move(ref f);
    }
    static void Move(ref Tick f)
    {
        for (int i = 0; i < f.Body.Rows; i++) f.Body.X[i] += f.Dt;
    }
}
