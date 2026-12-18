// Fusion refuses: line 11: `string.Join` of these (Fusion has `string.Join` of strings, `Concat`, `Equals`, `Compare` of two strings, `CompareOrdinal` and `IsNullOrEmpty`) is not in Fusion, the part of C# that runs with no .NET under it: `string.Join(", ", new List<int> { body.Rows, 2 })`
// `string.Join` of what is not strings: each would be written as text first.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = string.Join(", ", new List<int> { body.Rows, 2 }).Length;
    }
}
