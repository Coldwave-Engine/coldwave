// Fusion refuses: line 10: `MinBy` in a query (Fusion has `Where` and `Select`, and at the end `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`; instead: a `foreach` that keeps the best item so far) is not in Fusion, the part of C# that runs with no .NET under it: `a.MinBy(f => f.Hp)`
// `Min` gives the number; the item that has it is kept by hand.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
public struct Foe { public float Hp; public int Kind; }
[FusionCompile]
public static class Asked
{
    public static int Weakest(Foe[] a) => a.MinBy(f => f.Hp).Kind;
}
