// Fusion refuses: line 12: turning a `(long, long)` into a `(float A, float B)` is not in Fusion, the part of C# that runs with no .NET under it: `Pair(body.Rows)`
// A tuple taken as a tuple of other numbers is widened item by item; a `long` into a `float` is rounded on the way, once or twice by the machine, as a `long` cast to a `float` is refused.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    static (long, long) Pair(int n) => (n, n + 1L);
    public static void Step(float dt, BodyColumns body)
    {
        (float A, float B) wide = Pair(body.Rows);
        body.X[0] = wide.A + wide.B;
    }
}
