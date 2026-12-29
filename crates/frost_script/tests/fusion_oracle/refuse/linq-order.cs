// Fusion refuses: line 10: `OrderBy` in a query (Fusion has `Where` and `Select`, and at the end `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`; instead: `var list = xs.ToList(); list.Sort((a, b) => a.Hp.CompareTo(b.Hp));`, which does not keep the order of two that compare equal, as `OrderBy` does: compare a second thing then) is not in Fusion, the part of C# that runs with no .NET under it: `a.OrderBy(f => f.Hp)`
// `OrderBy` keeps two that compare equal in their order, which `Sort` does not.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
public struct Foe { public float Hp; public int Kind; }
[FusionCompile]
public static class Asked
{
    public static int First(Foe[] a) => a.OrderBy(f => f.Hp).First().Kind;
}
