// Fusion refuses: line 12: `List.GetRange` of these (a list in Fusion has `Add`, `AddRange` of a list or an array, `Insert`, `Clear`, `RemoveAt`, `RemoveRange`, `RemoveAll`, `IndexOf`, `LastIndexOf`, `Contains`, `Find`, `FindAll`, `FindIndex`, `FindLastIndex`, `Exists`, `BinarySearch`, `Sort`, `Reverse`, `ToArray`, `Count`, its elements and `foreach`) is not in Fusion, the part of C# that runs with no .NET under it: `xs.GetRange(0, 1)`
// What a list does that Fusion has not: `GetRange` makes another list.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var xs = new List<int> { 2, 1 };
        body.X[0] = xs.GetRange(0, 1).Count;
    }
}
