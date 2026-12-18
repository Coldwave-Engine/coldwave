// Fusion refuses: line 8: arithmetic inside `checked` (it would have to throw) is not in Fusion, the part of C# that runs with no .NET under it: `a + b`
// Generic maths inside `checked` throws where it overflows, as any arithmetic does: the number's own operator would wrap.
using System.Numerics;
using Coldwave;
[FusionCompile]
public static class Sums
{
    static T Add<T>(T a, T b) where T : INumber<T> => checked(a + b);
    public static void Step(float dt, BodyColumns body) { body.X[0] = Add(2147483647, body.Rows); }
}
