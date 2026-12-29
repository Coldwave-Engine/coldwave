// Fusion refuses: line 11: rounding to more than nineteen places is not in Fusion, the part of C# that runs with no .NET under it: `Math.Round((double)body.X[0], 20)`
// Fusion rounds to as many places as whole numbers of 128 bits hold; .NET goes on in numbers of any length.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = (float)Math.Round((double)body.X[0], 20);
    }
}
