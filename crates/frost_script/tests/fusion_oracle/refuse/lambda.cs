// Fusion refuses: line 12: the static field `first`, which holds a delegate (what a delegate stands for is made in a step, in its arena, and a static field is there after the step) is not in Fusion, the part of C# that runs with no .NET under it: `first`
// A delegate stands for a function and what it captured, which the step made in its arena; a static field is there after the step, when that is gone.
using System;
using Coldwave;
[FusionCompile]
public static class Captures
{
    static Func<int> first;
    public static void Step(float dt, BodyColumns body)
    {
        int[] xs = new int[2];
        first = () => xs[0];
    }
}
