// .NET's side of `taken.cs`: each call as node's `flow.mjs` writes it; where .NET throws,
// `stop` and the line of `taken.cs` the .NET host would name.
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("taken.cs", StringComparison.Ordinal)) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line} {e.GetType().Name}");
        }
    }

    public static int Main()
    {
        foreach (int n in new[] { 0, 1, 2, 3, 4, 7, 16, 17, 35 })
        {
            for (int which = 0; which < 6; which++) Say($"taken_uses,{which},{n}", () => Taken.Uses(which, n));
            foreach (int by in new[] { 0, 5 }) Say($"taken_before,{n},{by}", () => Taken.Before(n, by));
            Say($"taken_written,{n}", () => Taken.Written(n));
            for (int which = 0; which < 5; which++)
                foreach (int at in new[] { -1, 0, 2, 40 }) Say($"taken_unused,{which},{n},{at}", () => Taken.Unused(which, n, at));
            Say($"taken_alike,{n}", () => Taken.Alike(n));
            for (int which = 0; which < 7; which++) Say($"taken_named,{which},{n}", () => Taken.Named(which, n));
        }
        return 0;
    }
}
