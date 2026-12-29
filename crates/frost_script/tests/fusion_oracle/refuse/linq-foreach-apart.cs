// Fusion refuses: line 12: a `foreach` over a query that takes each answer apart is not in Fusion, the part of C# that runs with no .NET under it: `foreach (var (x, y) in a.Select(x => (x, x + 1))) sum += x * y;`
// The answers of a query are taken whole.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Sum(int[] a)
    {
        int sum = 0;
        foreach (var (x, y) in a.Select(x => (x, x + 1))) sum += x * y;
        return sum;
    }
}
