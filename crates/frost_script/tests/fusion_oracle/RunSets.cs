// .NET's side of `sets.cs`: each call as node's `flow.mjs` writes it; where .NET throws,
// `stop` and the line of `sets.cs` the .NET host would name.
using System;
using System.Diagnostics;
public static class RunAll
{
    static void Say(string call, Func<int> work)
    {
        try { Console.WriteLine($"{call} = {work()}"); }
        catch (Exception e)
        {
            int line = 0;
            foreach (StackFrame frame in new StackTrace(e, true).GetFrames())
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("sets.cs", StringComparison.Ordinal)) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line} {e.GetType().Name}");
        }
    }

    public static int Main()
    {
        foreach (int n in new[] { 0, 1, 2, 3, 9, 40, 200 }) Say($"sets_kept,{n}", () => Sets.Kept(n));
        foreach (int n in new[] { 0, 1, 2 }) Say($"sets_none,{n}", () => Sets.None(n));
        foreach (int n in new[] { 0, 1, 2, 3, 4, 5, 6, 7 }) Say($"sets_ordered,{n}", () => Sets.Ordered(n));
        for (int seed = 1; seed <= 40; seed++) Say($"sets_drawn,{seed},{seed * 23}", () => Sets.Drawn(seed, seed * 23));
        foreach (int which in new[] { 0, 1, 2, 3, 4 }) Say($"sets_stops,{which}", () => Sets.Stops(which));
        return 0;
    }
}
