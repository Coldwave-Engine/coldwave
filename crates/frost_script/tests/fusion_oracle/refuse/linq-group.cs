// Fusion refuses: line 10: `GroupBy` in a query (Fusion has `Where` and `Select`, and at the end `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`; instead: a `Dictionary` from the key to a `List`, or to a number, filled in a `foreach`) is not in Fusion, the part of C# that runs with no .NET under it: `a.GroupBy(f => f.Kind)`
// A group is a list for each key, made by the loop that fills it.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
public struct Foe { public float Hp; public int Kind; }
[FusionCompile]
public static class Asked
{
    public static int Kinds(Foe[] a) => a.GroupBy(f => f.Kind).Count();
}
