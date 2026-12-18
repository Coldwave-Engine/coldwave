// .NET's side of `lift.cs`: each call as node's `flow.mjs` writes it; where .NET throws,
// `stop`, the line of `lift.cs` the .NET host would name and its words for it.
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("lift.cs")) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line} {e.GetType().Name}: {e.Message}");
        }
    }

    public static int Main()
    {
        foreach (int n in new[] { 0x123, 0xfed }) Say($"lift_mixed,{n},{n ^ 0x555}", () => Lift.Mixed(n, n ^ 0x555));
        foreach (int n in new[] { 3, 8 }) Say($"lift_ordered,{n}", () => Lift.Ordered(n));
        foreach (int n in new[] { 0, 3, 6, 9 }) Say($"lift_counted,{n}", () => Lift.Counted(n));
        foreach (int n in new[] { 1, 3, 5 }) Say($"lift_deep,{n}", () => Lift.Deep(n));
        foreach (int n in new[] { 0, 3 }) Say($"lift_tipped,{n}", () => Lift.Tipped(n));
        foreach (int n in new[] { 0, 7 }) Say($"lift_given,{n}", () => Lift.Given(n));
        foreach (int n in new[] { 1, 8 }) Say($"lift_named,{n}", () => Lift.Named(n));
        foreach (int n in new[] { 2, 5 }) Say($"lift_later,{n}", () => Lift.Later(n));
        foreach (int n in new[] { 0, 1, 4 }) Say($"lift_turns,{n}", () => Lift.Turns(n));
        foreach (int which in new[] { 1, 2, 0, 9 })
        {
            Say($"lift_made,{which}", () => Lift.Made(which));
            Say("lift_trail", () => Lift.Trail());
            Say($"lift_asked,{which}", () => Lift.Asked(which));
        }
        foreach (int n in new[] { 1, 3 }) Say($"lift_held,{n}", () => Lift.Held(n));
        foreach (int n in new[] { 5, -5, 0 })
        {
            Say($"lift_thrown,{n}", () => Lift.Thrown(n));
            Say("lift_trail", () => Lift.Trail());
        }
        foreach (int n in new[] { 0, 5, 8 }) Say($"lift_moved,{n}", () => Lift.Moved(n));
        foreach (int n in new[] { 0, 1, 2, 5 }) Say($"lift_shared,{n}", () => Lift.Shared(n));
        foreach (int n in new[] { 0, 3 }) Say($"lift_within,{n}", () => Lift.Within(n));
        foreach (int n in new[] { 1, 4 }) Say($"lift_framed,{n}", () => Lift.Framed(n));
        foreach (int n in new[] { 0, 7 }) Say($"lift_sorted,{n}", () => Lift.Sorted(n));
        foreach (int n in new[] { 0, 3, 6 }) Say($"lift_sought,{n}", () => Lift.Sought(n));
        foreach (int n in new[] { 0, 3 })
            for (int how = 0; how < 4; how++) Say($"lift_compared,{n},{how}", () => Lift.Compared(n, how));
        foreach (int n in new[] { 2, 3 })
            for (int how = 0; how < 2; how++) Say($"lift_ranked,{n},{how}", () => Lift.Ranked(n, how));
        return 0;
    }
}
