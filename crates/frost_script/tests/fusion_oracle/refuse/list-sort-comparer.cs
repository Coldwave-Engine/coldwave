// Fusion refuses: line 12: `List.Sort` of these (a list in Fusion has `Add`, `AddRange` of a list or an array, `Insert`, `Clear`, `RemoveAt`, `RemoveRange`, `RemoveAll`, `IndexOf`, `LastIndexOf`, `Contains`, `Find`, `FindAll`, `FindIndex`, `FindLastIndex`, `Exists`, `BinarySearch`, `Sort`, `Reverse`, `ToArray`, `Count`, its elements and `foreach`) is not in Fusion, the part of C# that runs with no .NET under it: `xs.Sort(Comparer<int>.Default)`
// A comparer object handed to `Sort`: Fusion sorts by the items own order or by a method named where the call is.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var xs = new List<int> { 2, 1 };
        xs.Sort(Comparer<int>.Default);
        body.X[0] = xs[0];
    }
}
