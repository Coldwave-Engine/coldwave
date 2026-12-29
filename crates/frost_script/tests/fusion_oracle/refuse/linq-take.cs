// Fusion refuses: line 9: `Take` in a query (Fusion has `Where` and `Select`, and at the end `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`; instead: `Where((x, i) => i < 3)`, or `>=`) is not in Fusion, the part of C# that runs with no .NET under it: `a.Take(3)`
// The item's place is the lambda's second parameter.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Sum(int[] a) => a.Take(3).Sum();
}
