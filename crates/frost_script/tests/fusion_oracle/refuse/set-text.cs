// Fusion refuses: line 11: a local of type `System.Collections.Generic.HashSet<double>` is not in Fusion, the part of C# that runs with no .NET under it: `var names = new HashSet<double>();`
// A set of anything but whole numbers and strings: the engine has a set for those.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var names = new HashSet<double>();
        body.X[0] = names.Count;
    }
}
