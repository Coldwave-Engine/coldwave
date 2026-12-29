// Fusion refuses: line 11: rounding by a rule that is not written in the code (`MidpointRounding.AwayFromZero`) is not in Fusion, the part of C# that runs with no .NET under it: `MathF.Round(body.X[0], (MidpointRounding)(body.Rows % 5))`
// Which way a number is rounded picks the code that rounds it.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = MathF.Round(body.X[0], (MidpointRounding)(body.Rows % 5));
    }
}
