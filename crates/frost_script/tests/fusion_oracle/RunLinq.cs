// .NET's side of `linq.cs`: each call as node's `flow.mjs` writes it; where .NET throws,
// `stop` and the line of `linq.cs` the .NET host would name.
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
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("linq.cs", StringComparison.Ordinal)) { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line} {e.GetType().Name}");
        }
    }

    public static int Main()
    {
        int[] sizes = { 0, 1, 2, 5, 24, 100 };
        foreach (int n in sizes)
        {
            Say($"linq_counts,{n}", () => Linq.Counts(n));
            Say($"linq_listed,{n}", () => Linq.Listed(n));
            foreach (int below in new[] { -20, 0, 6, 20 }) Say($"linq_asked,{n},{below}", () => Linq.Asked(n, below));
            for (int which = 0; which < 19; which++) if (n > 0 || which is not (15 or 16 or 17)) Say($"linq_order,{which},{n}", () => Linq.Order(which, n));
            foreach (int above in new[] { -20, 3, 50 }) Say($"linq_firsts,{n},{above}", () => Linq.Firsts(n, above));
            Say($"linq_head,{n}", () => Linq.Head(n));
            Say($"linq_sums,{n}", () => Linq.Sums(n));
            foreach (int by in new[] { 1, 40000000, 200000000 }) Say($"linq_overby,{n},{by}", () => Linq.OverBy(n, by));
            Say($"linq_floats,{n}", () => Linq.Floats(n));
            for (int which = 0; which < 5; which++) Say($"linq_means,{which},{n}", () => Linq.Means(which, n));
            Say($"linq_least,{n}", () => Linq.Least(n));
            Say($"linq_most,{n}", () => Linq.Most(n));
            Say($"linq_made,{n}", () => Linq.Made(n));
            Say($"linq_objects,{n}", () => Linq.Objects(n));
            foreach (int limit in new[] { 0, 4, 30 }) Say($"linq_gone,{n},{limit}", () => Linq.Gone(n, limit));
            foreach (int k in new[] { 0, 3 }) Say($"linq_inside,{n},{k}", () => Linq.Inside(n, k));
            Say($"linq_half,{n}", () => Linq.Half(n));
            Say($"linq_halfway,{n}", () => Linq.Halfway(n));
            Say($"linq_spans,{n}", () => Linq.Spans(n));
            Say($"linq_letters,{n}", () => Linq.Letters(n));
            Say($"linq_own,{n}", () => Linq.Own(n));
            for (int which = 0; which < 9; which++) Say($"linq_instead,{which},{n}", () => Linq.Instead(which, n));
        }
        Say("linq_counts,-1", () => Linq.Counts(-1));
        Say("linq_listed,-1", () => Linq.Listed(-1));
        for (int which = 0; which < 6; which++) Say($"linq_over,{which}", () => Linq.Over(which));
        for (int which = 0; which < 3; which++) Say($"linq_overlong,{which}", () => Linq.OverLong(which));
        for (int which = 0; which < 6; which++)
            for (int code = 0; code < 4096; code += which < 2 ? 1 : 7) Say($"linq_ends,{which},{code}", () => Linq.Ends(which, code));
        return 0;
    }
}
