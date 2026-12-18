// .NET's side of `sure.cs`: each call as node's `heap.mjs` writes it, and where .NET throws,
// `stop` and the line of `sure.cs` it threw on.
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("sure.cs")) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line}");
        }
    }

    static void One(string name, Func<int, int> method, params int[] given)
    {
        foreach (int a in given) Say($"sure_{name},{a}", () => method(a));
    }

    static void Two(string name, Func<int, int, int> method, int[] first, int[] second)
    {
        foreach (int a in first) foreach (int b in second) Say($"sure_{name},{a},{b}", () => method(a, b));
    }

    public static int Main()
    {
        int[] sizes = { 0, 1, 2, 5 };
        One("own", Sure.Own, 0, 1, 2, 9);
        Two("past", Sure.Past, sizes, new[] { -1, 0, 1 });
        Two("grown", Sure.Grown, sizes, new[] { -1, 0, 1, 3 });
        Two("later", Sure.Later, sizes, new[] { 0, 1, 2 });
        Two("twins", Sure.Twins, sizes, new[] { -1, 0, 1 });
        Two("swapped", Sure.Swapped, sizes, new[] { -1, 0, 1, 4 });
        Two("shrunk", Sure.Shrunk, new[] { 1, 2, 5 }, new[] { 0, 1, 2 });
        One("written", Sure.Written, 0, 1, 2);
        One("adds", Sure.Adds, 0, 1, 4);
        Two("shorter", Sure.Shorter, sizes, new[] { -1, 0, 1, 4 });
        One("trimmed", Sure.Trimmed, 0, 1, 2, 3, 6, 7);
        Two("emptied", Sure.Emptied, sizes, new[] { -1, 0, 1, 4 });
        One("doubled", Sure.Doubled, 0, 1, 5);
        Two("chain", Sure.Chain, new[] { 0, 1, 3 }, new[] { 0, 1, 3, 4 });
        One("arm", Sure.Arm, 0, 1, 2);
        One("right", Sure.Right, 0, 1, 2);
        One("turns", Sure.Turns, -1, 0, 2);
        One("tried", Sure.Tried, 0, 1, 2);
        One("rewritten", Sure.Rewritten, 0, 1);
        Two("shelved", Sure.Shelved, sizes, new[] { -1, 0, 1, 2, 5, 6 });
        Two("below", Sure.Below, sizes, new[] { -2, -1, 0, 1, 9 });
        Two("down", Sure.Down, sizes, new[] { -1, 0, 1 });
        Two("steps", Sure.Steps, sizes, new[] { -1, 0, 1, 2 });
        One("equal", Sure.Equal, 0, 1, 3);
        Two("spanned", Sure.Spanned, new[] { 1, 2, 5 }, new[] { 0, 1, 2, 5, 6 });
        One("letters", Sure.Letters, -1, 0, 1);
        Two("crossed", Sure.Crossed, new[] { 0, 1, 3 }, new[] { 0, 1, 3, 4 });
        Two("again", Sure.Again, new[] { 0, 2, 3 }, new[] { 0, 2, 3, 4 });
        One("nothing", Sure.Nothing, 0, 1, 2, 4);
        One("fresh", Sure.Fresh, 0, 1, 5);
        One("same", Sure.Same, 0, 3);
        One("copied", Sure.Copied, 0, 3);
        One("kept", Sure.Kept, 0, 1, 6);
        One("left", Sure.Left, 0, 3);
        One("held", Sure.Held, 0, 3);
        One("picked", Sure.Picked, 0, 1);
        One("caught", Sure.Caught, 0, 1, 60);
        One("noned", Sure.Noned, 0, 1);
        One("twice", Sure.Twice, 0, 1, 2, 4);
        Two("boxed", Sure.Boxed, sizes, new[] { 0, 1, 2, 5, 6 });
        Two("marked", Sure.Marked, sizes, new[] { -1, 0, 1, 4 });
        Two("swapped2", Sure.Swapped2, sizes, new[] { -1, 0, 1, 2 });
        Two("far", Sure.Far, sizes, new[] { -1, 0, 1, 2 });
        One("never", Sure.Never, 0, 1, 3);
        Two("rows", Sure.Rows, sizes, new[] { -1, 0, 1, 4 });
        Two("marks", Sure.Marks, sizes, new[] { 0, 1, 3 });
        One("declared", Sure.Declared, 0, 1, 2);
        return 0;
    }
}
