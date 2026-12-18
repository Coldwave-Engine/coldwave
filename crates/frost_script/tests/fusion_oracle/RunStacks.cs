// .NET's side of `stacks.cs`: each call as node's `statics.mjs` writes it, and where .NET throws,
// `stop` and the line of `stacks.cs` it threw on.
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("stacks.cs")) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line}");
        }
    }

    static void One(string name, Func<int, int> method, params int[] given)
    {
        foreach (int a in given) Say($"stacks_{name},{a}", () => method(a));
    }

    static void Two(string name, Func<int, int, int> method, int[] first, int[] second)
    {
        foreach (int a in first) foreach (int b in second) Say($"stacks_{name},{a},{b}", () => method(a, b));
    }

    public static int Main()
    {
        int[] counts = { 0, 1, 2, 5, 9 };
        One("pushed", Stacks.Pushed, counts);
        One("from", Stacks.From, counts);
        Two("popped", Stacks.Popped, counts, new[] { 0, 1, 2, 6 });
        One("peeked", Stacks.Peeked, counts);
        Two("tried", Stacks.Tried, counts, new[] { 0, 1, 3, 10 });
        One("gone", Stacks.Gone, counts);
        Two("changed", Stacks.Changed, counts, new[] { 0, 3, 8, 100 });
        One("cleared", Stacks.Cleared, counts);
        Two("pooled", Stacks.Pooled, new[] { 0, 1, 4 }, new[] { 0, 1, 3, 9 });
        One("empty", Stacks.Empty, 0, 1, 3);
        One("kept", Stacks.Kept, 4, 7, 1, -1, 2);
        return 0;
    }
}
