// Fusion refuses: line 12: what `List.Sort` asks of its items adding to or taking from a list of the same items while it does (.NET goes on in the array the list had, and what it finds there depends on how much room the list had, which Fusion's lists do not keep as .NET's do: change the list after `Sort` has given its answer) is not in Fusion, the part of C# that runs with no .NET under it: `xs.Add(99)`
// A comparison that adds to the list being sorted: whether .NET's sort then goes on in the list's own array or in the one it left depends on how much room the list had (nine after `AddRange` of nine, where Fusion's has sixteen).
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Sorts
{
    public static int Sorted(int n)
    {
        var xs = new List<int>(4);
        xs.AddRange(new int[] { 9, 8, 7, 6, 5, 4, 3, 2, 1 });
        xs.Sort((a, b) => { if (xs.Count == 9) xs.Add(99); return a - b; });
        return xs[0];
    }
}
