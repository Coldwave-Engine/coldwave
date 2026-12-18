// .NET's side of `small.cs`: each call as node's `flow.mjs` writes it; where .NET throws,
// `stop` and the line of `small.cs` the .NET host would name.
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("small.cs", StringComparison.Ordinal)) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line} {e.GetType().Name}");
        }
    }

    public static int Main()
    {
        foreach (int n in new[] { 0, 1, 2, 3, 4, 17, -1 }) Say($"small_last,{n}", () => Small.Last(n));
        foreach (int n in new[] { 0, 1, 2, 3, 9 }) Say($"small_cut,{n}", () => Small.Cut(n));
        foreach (int n in new[] { 0, 1, 5, 12, -1 })
            foreach (int below in new[] { 0, 1, 4, 10 }) Say($"small_found,{n},{below}", () => Small.Found(n, below));
        foreach (int n in new[] { 0, 1, 2, 9, 40, -1 }) Say($"small_copied,{n}", () => Small.Copied(n));
        foreach (int n in new[] { 0, 1, 3, 6, -1 }) Say($"small_arrayed,{n}", () => Small.Arrayed(n));
        foreach (int n in new[] { 0, 3, 4, 5 }) Say($"small_joined,{n}", () => Small.Joined(n));
        return 0;
    }
}
