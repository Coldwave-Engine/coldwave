// Fusion refuses: line 9: the static field `seen`, a `System.Collections.Generic.HashSet<double>`: a set of anything but `int`, `long` or `string` is not kept in a static field (the world keeps a set slot by slot, so that it is gone over in .NET's order after it is put back, and has that for a set of whole numbers and one of strings): it is not in Fusion, the part of C# that runs with no .NET under it
// A set of fractions in a static field: the world keeps the slots of a set of whole numbers or of strings from both routes, and no other set's.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    static readonly HashSet<double> seen = new HashSet<double>();
    public static void Step(float dt, BodyColumns body)
    {
        seen.Add(body.Rows * 0.5);
        body.X[0] = seen.Count;
    }
}
