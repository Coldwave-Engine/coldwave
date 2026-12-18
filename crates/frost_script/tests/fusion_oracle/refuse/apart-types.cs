// Fusion refuses: line 13: taking this apart into names of other types than its items' is not in Fusion, the part of C# that runs with no .NET under it: `(a, b) = Pair(body.Rows)`
// Each item of a tuple taken apart goes where it is put as C# converts it; a `long` into a `float` is refused as a cast of one is.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    static (long, long) Pair(int n) => (n, n + 1L);
    public static void Step(float dt, BodyColumns body)
    {
        float a, b;
        (a, b) = Pair(body.Rows);
        body.X[0] = a + b;
    }
}
