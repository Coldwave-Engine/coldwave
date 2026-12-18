// Fusion refuses: line 9: this way of making a `Dictionary` (Fusion's is made with nothing or a capacity: a comparer or another dictionary is not in it) is not in Fusion, the part of C# that runs with no .NET under it: `new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase)`
// A comparer would decide which keys are the same: Fusion's dictionary has only the keys' own equality.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Comparer
{
    public static void Step(float dt, BodyColumns body) { body.X[0] = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase).Count; }
}
