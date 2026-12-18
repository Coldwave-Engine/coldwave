// .NET's side of `flow.cs`: each call as node's `flow.mjs` writes it; where .NET throws,
// `stop`, the line of `flow.cs` the .NET host would name (the nearest of the script's
// frames) and its words for it (the class's name and the message).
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("flow.cs")) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line} {e.GetType().Name}: {e.Message}");
        }
    }

    public static int Main()
    {
        foreach (int n in new[] { 6, -4, 0, 1, 2, 3, 4, 5 }) Say($"flow_said,{n}", () => Flow.Said(n));
        foreach (int n in new[] { 3, 0, 7 }) Say($"flow_valued,{n}", () => Flow.Valued(n));
        foreach (int n in new[] { 0, 1, 2, 3, 4, 5 }) Say($"flow_caught,{n}", () => Flow.Caught(n));
        foreach (int n in new[] { 0, 1, 2, 3, 5 }) Say($"flow_below,{n}", () => Flow.Below(n));
        foreach (int n in new[] { 0, 6, 10, 1, 4, 5 })
        {
            Say($"flow_last,{n}", () => Flow.Last(n));
            Say("flow_trail", () => Flow.Trail());
        }
        foreach (int n in new[] { 0, 2, 3, 4, 5, 6, 7, 9 }) Say($"flow_looped,{n}", () => Flow.Looped(n));
        foreach (int n in new[] { 0, 1, 2 })
        {
            Say($"flow_nested,{n}", () => Flow.Nested(n));
            Say("flow_trail", () => Flow.Trail());
        }
        foreach (int n in new[] { 0, 1, 2, 3, 5 })
        {
            Say($"flow_again,{n}", () => Flow.Again(n));
            Say("flow_trail", () => Flow.Trail());
        }
        foreach (int n in new[] { 0, 1, 2, 3 })
        {
            Say($"flow_replaced,{n}", () => Flow.Replaced(n));
            Say("flow_trail", () => Flow.Trail());
        }
        foreach (int n in new[] { 0, 1, 3, 5 })
        {
            Say($"flow_through,{n}", () => Flow.Through(n));
            Say("flow_trail", () => Flow.Trail());
        }
        foreach (int n in new[] { 0, 1, 2, 3 }) Say($"flow_deep,{n}", () => Flow.Deep(n));
        foreach (int n in new[] { 1, 3, -1 })
        {
            Say($"flow_checked,{n}", () => Flow.Checked(n));
            Say("flow_trail", () => Flow.Trail());
        }
        foreach (int n in new[] { 8, 7, 0 })
        {
            Say($"flow_halved,{n}", () => Flow.Halved(n));
            Say("flow_trail", () => Flow.Trail());
        }
        foreach (int n in new[] { 0, 1, 5 })
        {
            Say($"flow_paired,{n}", () => Flow.Paired(n));
            Say("flow_trail", () => Flow.Trail());
        }
        foreach (int n in new[] { 0, 1, 2, 5, 9 })
        {
            Say($"flow_used,{n}", () => Flow.Used(n));
            Say("flow_trail", () => Flow.Trail());
        }
        foreach (int n in new[] { 0, 1, 6, 5 })
        {
            Say($"flow_declared,{n}", () => Flow.Declared(n));
            Say("flow_trail", () => Flow.Trail());
        }
        foreach (int n in new[] { 0, 1, 2 })
        {
            Say($"flow_locked,{n}", () => Flow.Locked(n));
            Say("flow_trail", () => Flow.Trail());
        }
        return 0;
    }
}
