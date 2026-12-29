// Fusion refuses: line 9: a query's lambda with statements in it (one that is a value is written in the loop) is not in Fusion, the part of C# that runs with no .NET under it: `x => { int y = x * 2; return y + 1; }`
// Only a lambda that is one value has a place inside the loop.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Sum(int[] a) => a.Sum(x => { int y = x * 2; return y + 1; });
}
