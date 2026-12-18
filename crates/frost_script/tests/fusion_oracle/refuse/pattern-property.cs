// Fusion refuses: line 17: this pattern is not in Fusion, the part of C# that runs with no .NET under it: `crate is { Weight: 3 }`
// A pattern of a property is compiled for how long an array, a string or a list is; of any other property it is not Fusion's yet.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public class Crate
{
    public int Weight = 3;
}
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var crate = new Crate();
        body.X[0] = crate is { Weight: 3 } ? 1 : 0;
    }
}
