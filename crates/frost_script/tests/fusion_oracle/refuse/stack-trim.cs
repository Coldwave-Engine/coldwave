// Fusion refuses: line 12: `Stack.TrimExcess` (a stack in Fusion has `Push`, `Pop`, `Peek`, `TryPop`, `TryPeek`, `Clear`, `Contains`, `ToArray`, `Count` and `foreach` over it) is not in Fusion, the part of C# that runs with no .NET under it: `spare.TrimExcess()`
// What a stack does that Fusion has not: anything about how much room it keeps.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var spare = new Stack<int>();
        spare.TrimExcess();
        body.X[0] = spare.Count;
    }
}
