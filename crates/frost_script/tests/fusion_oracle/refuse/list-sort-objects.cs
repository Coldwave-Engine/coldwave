// Fusion refuses: line 18: `List.Sort` of a `Crate` (its items have no order of their own that Fusion has as .NET does: a number, or a struct of the script's with `IComparable<T>` of itself; `Sort(Method)` sorts anything by a method of the script's) is not in Fusion, the part of C# that runs with no .NET under it: `crates.Sort()`
// A list of objects sorted by their own `CompareTo`: .NET's sort of objects looks for none among them, which Fusion's has not yet.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public class Crate : IComparable<Crate>
{
    public int Key;
    public int CompareTo(Crate? other) => other == null ? 1 : Key.CompareTo(other.Key);
}
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var crates = new List<Crate> { new Crate { Key = 2 } };
        crates.Sort();
        body.X[0] = crates[0].Key;
    }
}
