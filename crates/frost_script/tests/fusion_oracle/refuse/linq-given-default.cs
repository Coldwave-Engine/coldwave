// Fusion refuses: line 9: `FirstOrDefault` in a query (Fusion has `Where` and `Select`, and at the end `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`; instead: a `foreach`) is not in Fusion, the part of C# that runs with no .NET under it: `a.FirstOrDefault(x => x > 9, 77)`
// What it gives for none is not a zero.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Big(int[] a) => a.FirstOrDefault(x => x > 9, 77);
}
