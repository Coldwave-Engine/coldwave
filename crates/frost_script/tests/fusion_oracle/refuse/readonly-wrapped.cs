// Fusion refuses: line 10: the static field `View`, a `System.Collections.Generic.IReadOnlyList<int>` (it is given a `System.Collections.ObjectModel.ReadOnlyCollection<int>` at readonly-wrapped.cs line 10; Fusion has one only where every value given to it, in the whole program, is an array, or every one a `List`, or a `Dictionary`, of its own types), which is a type Fusion has not: it is not in Fusion, the part of C# that runs with no .NET under it
// An `IReadOnlyList<int>` given .NET's own `ReadOnlyCollection<int>` (`AsReadOnly`): what it
// is behind the interface is .NET's.
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Wrapped
{
    static readonly List<int> items = new List<int> { 1, 2 };
    static readonly IReadOnlyList<int> View = items.AsReadOnly();
    public static int Count(int k) => View.Count + k;
}
