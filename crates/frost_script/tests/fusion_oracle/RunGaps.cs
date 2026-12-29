// .NET's side of `gaps.cs`: each call as node's `flow.mjs` writes it; where .NET throws,
// `stop` and the line of `gaps.cs` the .NET host would name.
using System;
using System.Diagnostics;
public static class RunAll
{
    static void Say<T>(string call, Func<T> work)
    {
        try { Console.WriteLine($"{call} = {work()}"); }
        catch (Exception e)
        {
            int line = 0;
            foreach (StackFrame frame in new StackTrace(e, true).GetFrames())
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("gaps.cs", StringComparison.Ordinal)) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line} {e.GetType().Name}");
        }
    }

    public static int Main()
    {
        for (int which = 0; which < 16; which++)
            for (int seed = 1; seed <= 40; seed++)
            {
                (int w, int s) = (which, seed);
                Say($"gaps_doubles,{w},{s}", () => Gaps.Doubles(w, s));
                Say($"gaps_singles,{w},{s}", () => Gaps.Singles(w, s));
            }
        for (int kind = 0; kind < 10; kind++)
            for (int seed = 1; seed <= 40; seed++)
            {
                (int k, int s) = (kind, seed);
                Say($"gaps_formats,{k},{s}", () => Gaps.Formats(k, s));
            }
        foreach (int digits in new[] { -1, 0, 3, 6, 7, 15, 16 })
        {
            Say($"gaps_places,{digits}", () => Gaps.Places(digits));
            Say($"gaps_places32,{digits}", () => Gaps.Places32(digits));
        }
        foreach (int a in new[] { -4, 0, 9 })
            foreach (int b in new[] { -7, 2 }) Say($"gaps_whole,{a},{b}", () => Gaps.Whole(a, b));
        for (int a = -1; a < 12; a += 2)
            for (int b = 0; b < 12; b += 3)
            {
                (int from, int to) = (a, b);
                Say($"gaps_ends,{from},{to}", () => Gaps.Ends(from, to));
                Say($"gaps_cut,{from},{to}", () => Gaps.Cut(from, to));
                Say($"gaps_cutback,{from},{to}", () => Gaps.CutBack(from, to));
                Say($"gaps_parted,{from},{to}", () => Gaps.Parted(from, to));
            }
        for (int n = -1; n < 16; n++)
        {
            int at = n;
            Say($"gaps_named,{at}", () => Gaps.Named(at));
            Say($"gaps_texts,{at}", () => Gaps.Texts(at));
            Say($"gaps_nullables,{at}", () => Gaps.Nullables(at));
            Say($"gaps_objects,{at}", () => Gaps.Objects(at));
            Say($"gaps_structs,{at}", () => Gaps.Structs(at));
            Say($"gaps_arms,{at}", () => Gaps.Arms(at));
            Say($"gaps_sections,{at}", () => Gaps.Sections(at));
            Say($"gaps_turned,{at}", () => Gaps.Turned(at));
        }
        return 0;
    }
}
