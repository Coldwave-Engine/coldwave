// .NET's side of `simdheap.cs`: each call as node's `heap.mjs` writes it, `stop` where .NET throws.
using System;
public static class RunAll
{
    static void Say(string call, Func<int> work)
    {
        try { Console.WriteLine($"{call} = {work()}"); }
        catch (Exception) { Console.WriteLine($"{call} stop"); }
    }

    public static int Main()
    {
        foreach (int n in new[] { 4, 7, 16, 33 }) Say($"simdheap_arrays,{n}", () => SimdHeap.Arrays(n));
        foreach (int n in new[] { 4, 9, 64 }) Say($"simdheap_spans,{n}", () => SimdHeap.Spans(n));
        foreach (int at in new[] { 0, 4, 5, -1 }) Say($"simdheap_past,{at}", () => SimdHeap.Past(at));
        foreach (int at in new[] { 4, 5, 8, -2 }) Say($"simdheap_pastspan,{at}", () => SimdHeap.PastSpan(at));
        return 0;
    }
}
