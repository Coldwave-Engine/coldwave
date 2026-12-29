// Fusion refuses: line 11: the format `0,` (Fusion writes `F<n>`, `N<n>` and what `0`, `#`, `.` and `,` lay out of any number, `G` and `R` of a float, `D<n>` and `x<n>` of a whole number) is not in Fusion, the part of C# that runs with no .NET under it: `(double)body.Rows`
// `0`, `#`, a point and commas between the digits are laid out; a comma after the last of them divides by a thousand, which is not written yet.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = ((double)body.Rows).ToString("0,").Length;
    }
}
