// Fusion refuses: line 9: `Contains` in a query (Fusion has `Where` and `Select`, and at the end `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`; instead: `Any(x => x == wanted)`) is not in Fusion, the part of C# that runs with no .NET under it: `a.Where(x => x > 1).Contains(3)`
// `Any` asks the same.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static bool Has(int[] a) => a.Where(x => x > 1).Contains(3);
}
