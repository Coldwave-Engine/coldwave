// Fusion refuses: line 12: this `ToString` (Fusion writes a number with no format, or with a constant one) is not in Fusion, the part of C# that runs with no .NET under it: `((double)body.Rows).ToString("0.0", CultureInfo.CurrentCulture)`
// A number is written as the invariant culture writes it, the only culture the engine's .NET has; any other culture named is refused.
using System.Globalization;
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = ((double)body.Rows).ToString("0.0", CultureInfo.CurrentCulture).Length;
    }
}
