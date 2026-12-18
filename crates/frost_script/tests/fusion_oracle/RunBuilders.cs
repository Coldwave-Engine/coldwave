// .NET's side of `builders.cs`: each call as node's `statics.mjs` writes it, and where .NET
// throws, `stop` and the line of `builders.cs` it threw on.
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("builders.cs")) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line}");
        }
    }

    static void One(string name, Func<int, int> method, params int[] given)
    {
        foreach (int a in given) Say($"builders_{name},{a}", () => method(a));
    }

    public static int Main()
    {
        int[] counts = { 0, 1, 2, 5, 9 };
        One("kinds", Builders.Kinds, 0, 1, 2, 3, 7, -5, 1000000);
        One("wholes", Builders.Wholes, 0, 1, 9, 10, 99, 100, -1, -100, 255, 256, 2147483647, -2147483648);
        One("made", Builders.Made, counts);
        One("handed", Builders.Handed, counts);
        One("paged", Builders.Paged, counts);
        One("kept", Builders.Kept, 4, 7, 1, -1, 2);
        foreach (int n in new[] { 0, 3 }) foreach (int at in new[] { 0, 5, 6, 8, 9, -1 }) Say($"builders_places,{n},{at}", () => Builders.Places(n, at));
        One("none", Builders.None, 0, 1, 2, 3, 4, 5, 6);
        One("long", Builders.Long, 0, 1, 400, 20000);
        One("joined", Builders.Joined, 0, 1, 2, 3, 4, 7, 9, 49, 20000);
        return 0;
    }
}
