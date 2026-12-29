// Fusion refuses: line 11: the format `P1` (Fusion writes `F<n>`, `N<n>` and what `0`, `#`, `.` and `,` lay out of any number, `G` and `R` of a float, `D<n>` and `x<n>` of a whole number) is not in Fusion, the part of C# that runs with no .NET under it: `body.X[0]`
// A format Fusion does not write: it must not write something else.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = body.X[0].ToString("P1").Length;
    }
}
