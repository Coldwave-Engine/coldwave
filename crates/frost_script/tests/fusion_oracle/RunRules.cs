// `rules.cs` under the .NET runtime: one line of what `Plan.Check` gives over the seeds
// `rules.mjs` gives the module. The two lines are held to each other and to the kept one.
using System;

public static class RunAll
{
    public static int Main()
    {
        uint all = 2166136261;
        for (int seed = -3; seed < 200; seed++) all = unchecked((all ^ (uint)Rules.Plan.Check(seed)) * 16777619u);
        Console.WriteLine($"rules: {all:x8}, first {Rules.Plan.Check(0):x8} {Rules.Plan.Check(1):x8}");
        return 0;
    }
}

// A struct's method that changes the struct is given a copy in Fusion, so it is not
// compiled, and neither is what calls it; one that only reads is.
public struct Tally
{
    public int N;
    public void Bump() { N++; }
    public int Twice() => N * 2;
    public static int Both(int n) { Tally tally = new Tally { N = n }; tally.Bump(); return tally.Twice(); }
}
