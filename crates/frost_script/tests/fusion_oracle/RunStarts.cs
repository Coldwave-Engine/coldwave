// .NET's side of `starts.cs`: each call as node's `flow.mjs` writes it; where .NET throws,
// `stop` and the line of `starts.cs` the .NET host would name.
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("starts.cs", StringComparison.Ordinal)) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line}");
        }
    }

    // The last of `starts.cs`'s words.
    const int Words = 50;

    public static int Main()
    {
        // The oracle's .NET runs with invariant globalization, as the engine's does on every
        // route (`walk.sh`): a .NET that passes over a soft hyphen is not that one.
        if ("\u00ADPad".StartsWith("Pad")) throw new InvalidOperationException("this .NET compares by a culture's rules");
        for (int s = 0; s <= Words; s++)
            for (int what = 0; what <= Words; what++)
            {
                Say($"starts_began,{s},{what}", () => Starts.Began(s, what));
                Say($"starts_ended,{s},{what}", () => Starts.Ended(s, what));
                Say($"starts_found,{s},{what}", () => Starts.Found(s, what));
                Say($"starts_last,{s},{what}", () => Starts.Last(s, what));
                Say($"starts_lastnamed,{s},{what}", () => Starts.LastNamed(s, what));
                Say($"starts_compared,{s},{what}", () => Starts.Compared(s, what));
                Say($"starts_before,{s},{what}", () => Starts.Before(s, what));
            }
        for (int from = 0; from <= Words; from++)
            foreach (int count in new[] { 0, 1, 2, 5, 17, 23, 51, 90 })
            {
                Say($"starts_listed,{from},{count}", () => Starts.Listed(from, count));
                Say($"starts_arrayed,{from},{count}", () => Starts.Arrayed(from, count));
                Say($"starts_kept,{from},{count}", () => Starts.Kept(from, count));
            }
        for (int s = 0; s <= Words; s++) Say($"starts_sorted,{s}", () => Starts.Sorted(s));
        foreach ((int s, int what) in new[] { (1, 0), (0, 1), (12, 0), (0, 12), (12, 12), (13, 0), (0, 14), (26, 27) })
        {
            Say($"starts_ordered,{s},{what}", () => Starts.Ordered(s, what));
            Say("starts_trail", () => Starts.Trail());
            Say($"starts_tried,{s},{what}", () => Starts.Tried(s, what));
        }
        Say("starts_tried,5,5", () => Starts.Tried(5, 5));
        return 0;
    }
}
