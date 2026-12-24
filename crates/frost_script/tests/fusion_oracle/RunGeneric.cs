// .NET's side of `generic.cs`: each call as node's `heap.mjs` writes it, `stop` where .NET throws.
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
        foreach (var (a, b) in new[] { (3, 9), (9, 3), (-4, -4), (0, 1) }) Say($"gen_maxes,{a},{b}", () => Gen.Maxes(a, b));
        Say("gen_sums,0", () => Gen.Sums(0));
        Say("gen_sums,40", () => Gen.Sums(40));
        Say("gen_found,7", () => Gen.Found(7));
        Say("gen_found,12", () => Gen.Found(12));
        Say("gen_pairs,5", () => Gen.Pairs(5));
        Say("gen_piles,3", () => Gen.Piles(3));
        Say("gen_piles,20", () => Gen.Piles(20));
        Say("gen_lists,6", () => Gen.Lists(6));
        Say("gen_emptied,4", () => Gen.Emptied(4));
        foreach (int n in new[] { 0, 1, 13, 30 }) Say($"gen_ints,{n}", () => Gen.Ints(n));
        foreach (int n in new[] { 0, 7, 100 }) Say($"gen_longs,{n}", () => Gen.Longs(n));
        foreach (int n in new[] { 0, 5, 40 }) Say($"gen_texts,{n}", () => Gen.Texts(n));
        Say("gen_objects,9", () => Gen.Objects(9));
        foreach (int seed in new[] { 1, 2, 3, 42, -7 }) Say($"gen_churn,{seed},2000", () => Gen.Churn(seed, 2000));
        foreach (int seed in new[] { 5, 99 }) Say($"gen_words,{seed},500", () => Gen.Words(seed, 500));
        Say("gen_changing,6", () => Gen.Changing(6));
        Say("gen_missing,1", () => Gen.Missing(1));
        Say("gen_missing,2", () => Gen.Missing(2));
        Say("gen_doubled,3", () => Gen.Doubled(3));
        Say("gen_doubled,1", () => Gen.Doubled(1));
        Say("gen_grown,0", () => Gen.Grown(0));
        Say("gen_grown,10", () => Gen.Grown(10));
        Say("gen_nameless,1", () => Gen.Nameless(1));
        Say("gen_nameless,0", () => Gen.Nameless(0));
        Say("gen_sized,9", () => Gen.Sized(9));
        Say("gen_sized,2", () => Gen.Sized(2));
        foreach (var (a, b) in new[] { (65, 90), (200, 3), (7, 7) }) Say($"gen_apart,{a},{b}", () => Gen.Apart(a, b));
        Say("gen_alike,3,200", () => Gen.Alike(3, 200));
        Say("gen_tolds,0,4", () => Gen.Tolds(0, 4));
        Say("gen_tolds,1,4", () => Gen.Tolds(1, 4));
        Say("gen_racks,4", () => Gen.Racks(4));
        foreach (int seed in new[] { 1, 2, 3, 42, -7 }) Say($"gen_looked,{seed},3000", () => Gen.Looked(seed, 3000));
        Say("gen_looked,4,3", () => Gen.Looked(4, 3));
        return 0;
    }
}
