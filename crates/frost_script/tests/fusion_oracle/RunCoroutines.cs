// .NET's side of `coroutines.cs`: each call as node's `statics.mjs` writes it, and where .NET
// throws, `stop` and the line of `coroutines.cs` it threw on.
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("coroutines.cs")) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line}");
        }
    }

    public static int Main()
    {
        for (int scenario = 0; scenario < 10; scenario++)
            foreach (int steps in new[] { 0, 1, 2, 3, 5, 8, 13, 21, 34, 60 })
                Say($"routines_run,{scenario},{steps}", () => Routines.Run(scenario, steps));
        // Across the count of passes beginning again (2^22 passes).
        Say("routines_wrapped,4194400", () => Routines.Wrapped(4194400));
        return 0;
    }
}
