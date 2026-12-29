// Fusion refuses: line 9: the least of `string` (Fusion has it of numbers) is not in Fusion, the part of C# that runs with no .NET under it: `a.Min()`
// .NET compares strings by the culture for the least of them.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static string Least(string[] a) => a.Min()!;
}
