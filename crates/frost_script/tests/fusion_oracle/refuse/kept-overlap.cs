// Fusion refuses: line 14: passing `X` twice to one call, by `ref` is not in Fusion, the part of C# that runs with no .NET under it: `ref spot.X`
// One place of what the script keeps handed twice to one call by `ref`, once through a `ref` local bound to the struct that holds it: the method is given each value and gives back what it left in each, which is .NET's result only for two places.
using Coldwave;
public struct P { public double X; }
[State]
public struct Held { public P Spot; }
[FusionCompile]
public static class Twice
{
    static void Both(ref double a, ref double b) { a += 1; b *= 2; }
    public static void Step(float dt, BodyColumns body, ref Held kept)
    {
        ref P spot = ref kept.Spot;
        Both(ref spot.X, ref kept.Spot.X);
        body.X[0] = (float)kept.Spot.X;
    }
}
