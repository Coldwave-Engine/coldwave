// Fusion refuses: line 9: the format `N2` (Fusion writes `F<n>`, `0.00`, `0.##`, `G` and `R` of a float, `D<n>` and `x<n>` of a whole number) is not in Fusion, the part of C# that runs with no .NET under it: `body.X[0]`
// A format Fusion does not write yet: it must not write something else.
using Coldwave;
[FusionCompile]
public static class Words
{
    public static void Step(float dt, BodyColumns body)
    {
        string said = body.X[0].ToString("N2");
        body.X[0] = said.Length;
    }
}
