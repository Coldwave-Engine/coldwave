// Fusion refuses: line 8: the static field `Items`, a `System.Collections.Generic.IReadOnlyList<int>` (it is given a collection expression (.NET makes a type of its own for it) at readonly-made.cs line 8; Fusion has one only where every value given to it, in the whole program, is an array, or every one a `List`, or a `Dictionary`, of its own types), which is a type Fusion has not: it is not in Fusion, the part of C# that runs with no .NET under it
// A collection expression made for an `IReadOnlyList<int>`: .NET makes a type of its own for it.
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Made
{
    static readonly IReadOnlyList<int> Items = [1, 2, 3];
    public static int Read(int k) => Items[k % 3];
}
