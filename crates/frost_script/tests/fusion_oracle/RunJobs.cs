// .NET's side of `jobs.cs`: each call as node's `statics.mjs` writes it, and where .NET
// throws, `stop` and the line of `jobs.cs` it threw on.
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("jobs.cs")) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line}");
        }
    }

    public static int Main()
    {
        for (int scenario = 0; scenario < 10; scenario++)
            foreach (int steps in new[] { 0, 1, 2, 3, 5, 8, 13, 21, 34, 60 })
                Say($"jobs_run,{scenario},{steps}", () => Jobs.Run(scenario, steps));
        return 0;
    }
}
