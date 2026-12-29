// Fusion refuses: line 10: `Join` in a query (Fusion has `Where` and `Select`, and at the end `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`; instead: a `Dictionary` of one side by its key, filled in a `foreach`, and `TryGetValue` for each of the other) is not in Fusion, the part of C# that runs with no .NET under it: `a.Join(b, x => x.Kind, y => y.Kind, (x, y) => x.Hp + y.Hp)`
// .NET makes a table of the second list by its key.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
public struct Foe { public float Hp; public int Kind; }
[FusionCompile]
public static class Asked
{
    public static int Pairs(Foe[] a, Foe[] b) => a.Join(b, x => x.Kind, y => y.Kind, (x, y) => x.Hp + y.Hp).Count();
}
