// Fusion refuses: line 15: writing this way to a `ref` local whose place a method chose (Fusion writes it with `=` alone, as a statement: write `w = w + x;`) is not in Fusion, the part of C# that runs with no .NET under it: `side`
// `+=` of a `ref` local whose place a method chose: Fusion writes such a local with `=` alone.
using Coldwave;
[FusionCompile]
public static class Refs
{
    static ref float Side(BodyColumns body, int row, int which)
    {
        if (which == 0) return ref body.X[row];
        return ref body.Vx[row];
    }
    public static void Step(float dt, BodyColumns body)
    {
        ref float side = ref Side(body, 0, 1);
        side += dt;
    }
}
