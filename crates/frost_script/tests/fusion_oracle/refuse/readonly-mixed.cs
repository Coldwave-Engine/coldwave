// Fusion refuses: line 11: the static field `Fixed`, a `System.Collections.Generic.IReadOnlyList<int>` (it is given an `int[]` at readonly-mixed.cs line 11 and a `System.Collections.Generic.List<int>` at readonly-mixed.cs line 12; Fusion has one only where every value given to it, in the whole program, is of one kind, or is an array made where it is given), which is a type Fusion has not: it is not in Fusion, the part of C# that runs with no .NET under it
// An `IReadOnlyList<int>` given an array that is held elsewhere too and a `List`: which it
// is is found only as the program runs, and Fusion has one only where every value is one kind
// (or is an array made where it is given, which nothing else can tell from a list).
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Mixed
{
    static readonly int[] items = { 1, 2, 3 };
    static readonly IReadOnlyList<int> Fixed = items;
    static readonly IReadOnlyList<int> Grown = new List<int> { 4 };
    public static int Sum(int k) => Fixed[k % 3] + Grown.Count;
}
