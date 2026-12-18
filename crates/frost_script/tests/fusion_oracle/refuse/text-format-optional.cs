// Fusion refuses: line 11: the format `0.0#` (Fusion writes `F<n>`, `0.00`, `0.##`, `G` and `R` of a float, `D<n>` and `x<n>` of a whole number) is not in Fusion, the part of C# that runs with no .NET under it: `(double)body.Rows`
// `0.#` leaves out the zeros a number ends in (the format is then `0.00` with fewer digits); digits that must be written before digits that may be left out (`0.0#`) are not written yet.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = ((double)body.Rows).ToString("0.0#").Length;
    }
}
