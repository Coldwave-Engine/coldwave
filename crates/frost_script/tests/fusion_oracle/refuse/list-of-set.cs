// Fusion refuses: line 8: this way of making a `List` is not in Fusion, the part of C# that runs with no .NET under it: `new List<int>(set)`
// A list made of a set: Fusion makes a list of another list, an array, or a dictionary's keys or values.
using Coldwave;
using System.Collections.Generic;
[FusionCompile]
public static class Lists
{
    public static int Made(int k) { var set = new HashSet<int> { k, 2 }; var all = new List<int>(set); return all.Count; }
}
