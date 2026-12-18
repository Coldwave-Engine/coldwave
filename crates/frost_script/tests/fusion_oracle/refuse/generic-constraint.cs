// Fusion refuses: line 8: calling `string.CompareTo` through a constraint of `T` is not in Fusion, the part of C# that runs with no .NET under it: `a.CompareTo(b)`
// A call through a constraint is the bound type's own method: a string's `CompareTo` is Fusion's written on a string, and not yet through a constraint.
using System;
using Coldwave;
[FusionCompile]
public static class Constraint
{
    static T Max<T>(T a, T b) where T : IComparable<T> => a.CompareTo(b) >= 0 ? a : b;
    public static void Step(float dt, BodyColumns body) { body.X[0] = Max("a", "b").Length; }
}
