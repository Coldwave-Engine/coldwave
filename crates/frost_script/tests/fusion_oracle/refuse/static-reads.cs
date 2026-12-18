// Fusion refuses: line 7: `Reads` reads `Table.Rows`, what another class's static field holds, as it begins (which of the two classes begins first would show; a number or a struct of numbers may be read): it is not in Fusion, the part of C# that runs with no .NET under it
// A class that reads, as it begins, the list another class's static field holds: which begins first would show.
using System.Collections.Generic;
using Coldwave;
[FusionCompile] public static class Table { public static readonly List<int> Rows = new List<int>(); }
[FusionCompile]
public static class Reads
{
    static int first = Table.Rows.Count;
    public static void Step(float dt, BodyColumns body) { body.X[0] = first; }
}
