// Fusion refuses: line 9: `Range` in a query (Fusion has `Where` and `Select`, and at the end `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`; instead: a `for`) is not in Fusion, the part of C# that runs with no .NET under it: `Enumerable.Range(0, n)`
// Numbers in a row are a `for`.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Sum(int n) => Enumerable.Range(0, n).Sum();
}
