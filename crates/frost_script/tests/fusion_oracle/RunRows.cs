// .NET's side of `rows.cs`: each call as node's `statics.mjs` writes it, and where .NET
// throws, `stop` and the line of `rows.cs` it threw on.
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("rows.cs")) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line}");
        }
    }

    static void One(string name, Func<int, int> method, params int[] given)
    {
        foreach (int a in given) Say($"rows_{name},{a}", () => method(a));
    }

    static void Two(string name, Func<int, int, int> method, int[] first, int[] second)
    {
        foreach (int a in first) foreach (int b in second) Say($"rows_{name},{a},{b}", () => method(a, b));
    }

    public static int Main()
    {
        int[] sizes = { 0, 1, 3, 4, 5, 8, 9, 17 };
        Two("fill", Rows.Fill, new[] { -1, 0, 1, 4, 7, 16 }, new[] { 0, 1, 4, 7, 16, 17 });
        Two("long", Rows.Long, new[] { 0, 4, 9 }, new[] { 0, 4, 9, 10 });
        Two("added", Rows.Added, sizes, new[] { 0, 3, 8, 17, 20 });
        One("same", Rows.Same, sizes);
        One("before", Rows.Before, sizes);
        Two("listed", Rows.Listed, sizes, new[] { -2, 0, 3 });
        Two("changed", Rows.Changed, sizes, new[] { -1, 0, 2, 16 });
        Two("mixed", Rows.Mixed, sizes, new[] { -5, 0, 20 });
        One("marked", Rows.Marked, 0, 1, 5, -3);
        Two("short", Rows.Short, sizes, new[] { 0, 1, 2, 5 });
        Two("bound", Rows.Bound, sizes, new[] { 0, 1, 4, 8, 9 });
        return 0;
    }
}
