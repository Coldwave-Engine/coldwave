// .NET's side of `heap.cs`: each call as node's `heap.mjs` writes it, `stop` where .NET throws.
using System;
public static class RunAll
{
    static void Say(string call, Func<int> work)
    {
        try { Console.WriteLine($"{call} = {work()}"); }
        catch (Exception) { Console.WriteLine($"{call} stop"); }
    }

    static void Say(string call, Func<long> work)
    {
        try { Console.WriteLine($"{call} = {unchecked((ulong)work())}"); }
        catch (Exception) { Console.WriteLine($"{call} stop"); }
    }

    public static int Main()
    {
        Say("heap_squares,12", () => Heap.Squares(12));
        Say("heap_listed,9", () => Heap.Listed(9));
        Say("heap_bags,6,2", () => Heap.Bags(6, 2));
        Say("heap_spans,9", () => Heap.Spans(9));
        Say("heap_refs,5", () => Heap.Refs(5));
        Say("heap_copied,7", () => Heap.Copied(7));
        Say("heap_chain,9", () => Heap.Chain(9));
        Say("heap_pairs,6", () => Heap.Pairs(6));
        foreach (int seed in new[] { 0, 1, 42, -7, int.MinValue, int.MaxValue }) Say($"heap_dice,{seed},20", () => Heap.Dice(seed, 20));
        foreach (int seed in new[] { 3, -99 }) Say($"heap_wide,{seed}", () => Heap.Wide(seed));
        Say("heap_outside,3", () => Heap.Outside(3));
        Say("heap_outside,-1", () => Heap.Outside(-1));
        Say("heap_outside,2", () => Heap.Outside(2));
        Say("heap_none,0", () => Heap.None(0));
        Say("heap_none,2", () => Heap.None(2));
        Say("heap_changed,4", () => Heap.Changed(4));
        Say("heap_negative,3", () => Heap.Negative(3));
        Say("heap_nothing,5", () => Heap.Nothing(5));
        Say("heap_rewritten,3", () => Heap.Rewritten(3));
        foreach (int n in new[] { 1, 9 }) Say($"heap_same,{n}", () => Heap.Same(n));
        foreach (int n in new[] { 0, 1, 30 }) Say($"heap_built,{n}", () => Heap.Built(n));
        return 0;
    }
}
