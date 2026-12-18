// .NET's side of `lib.cs`: each call as node's `heap.mjs` writes it, `stop` where .NET throws.
using System;
public static class RunAll
{
    static void Say(string call, Func<int> work)
    {
        try { Console.WriteLine($"{call} = {work()}"); }
        catch (Exception) { Console.WriteLine($"{call} stop"); }
    }

    static void Say(string call, Func<ulong> work)
    {
        try { Console.WriteLine($"{call} = {work()}"); }
        catch (Exception) { Console.WriteLine($"{call} stop"); }
    }

    public static int Main()
    {
        // Asked for by name: the code units and the pairs a test names (`lib.rs`).
        string only = Environment.GetEnvironmentVariable("FROST_LIB_CALLS") ?? "";
        foreach (string call in only.Split(' ', StringSplitOptions.RemoveEmptyEntries))
        {
            int[] given = Array.ConvertAll(call.Split(',')[1..], int.Parse);
            Say(call, () => call.StartsWith("lib_cases,") ? Lib.Cases(given[0], given[1]) : Lib.Pairs(given[0]));
        }
        if (only != "") return 0;
        foreach (int k in new[] { 0, 1, 5, 40 }) Say($"lib_inserted,{k}", () => Lib.Inserted(k));
        foreach (int k in new[] { 6, 23 }) Say($"lib_ranged,{k}", () => Lib.Ranged(k));
        foreach (int k in new[] { 2, 3, 12 }) Say($"lib_turned,{k}", () => Lib.Turned(k));
        foreach (int k in new[] { 0, 9 }) Say($"lib_joined,{k}", () => Lib.Joined(k));
        foreach (int k in new[] { 2, 9 }) Say($"lib_filled,{k}", () => Lib.Filled(k));
        foreach (int k in new[] { 4, 16, 17, 90 }) Say($"lib_sorted,{k}", () => Lib.Sorted(k));
        foreach (int k in new[] { 0, 1, 2, 3, 16, 17, 60, 300 })
            for (int how = 0; how < 4; how++) Say($"lib_dealt,{k},{how}", () => Lib.Dealt(k, how));
        foreach (int k in new[] { 0, 3, 50 }) Say($"lib_crated,{k}", () => Lib.Crated(k));
        foreach (int k in new[] { 1, 2, 8, 70 }) Say($"lib_floats,{k}", () => Lib.Floats(k));
        foreach (int k in new[] { 0, 20, 64 }) Say($"lib_asked,{k}", () => Lib.Asked(k));
        foreach (int k in new[] { 3, 16, 17, 200 }) Say($"lib_counted,{k}", () => Lib.Counted(k));
        foreach (int k in new[] { 0, 7, 100 }) Say($"lib_sets,{k}", () => Lib.Sets(k));
        foreach (int k in new[] { 0, 9, 60 }) Say($"lib_keyed,{k}", () => Lib.Keyed(k));
        foreach (int k in new[] { 1, 77 }) Say($"lib_maths,{k}", () => Lib.Maths(k));
        for (int which = 0; which < 24; which++) Say($"lib_stops,{which}", () => Lib.Stops(which));
        for (int which = 0; which < 12; which++) Say($"lib_changing,{which}", () => Lib.Changing(which));
        foreach (int k in new[] { 0, 7 }) Say($"lib_worded,{k}", () => Lib.Worded(k));
        for (int which = 0; which < 8; which++) Say($"lib_wordless,{which}", () => Lib.Wordless(which));
        // What a seed draws: lists of every length about the sort's three ways (16 and
        // under, the quicksort, the heapsort past its depth), of few keys and of many.
        for (int seed = 1; seed <= 40; seed++)
            for (int how = 0; how < 4; how++)
            {
                int count = seed < 20 ? seed + 8 : seed * 23, keys = seed % 3 == 0 ? 2 : seed % 3 == 1 ? 7 : count;
                Say($"lib_sorts,{seed},{count},{keys},{how}", () => Lib.Sorts(seed, count, keys, how));
            }
        for (int seed = 1; seed <= 30; seed++) Say($"lib_numbers,{seed},{seed * 13}", () => Lib.Numbers(seed, seed * 13));
        for (int seed = 1; seed <= 30; seed++) Say($"lib_lists,{seed},400", () => Lib.Lists(seed, 400));
        for (int seed = 1; seed <= 30; seed++) Say($"lib_mixed,{seed},1500", () => Lib.Mixed(seed, 1500));
        for (int seed = 1; seed <= 30; seed++) Say($"lib_things,{seed},1000", () => Lib.Things(seed, 1000));
        for (int seed = 1; seed <= 30; seed++) Say($"lib_words,{seed},200", () => Lib.Words(seed, 200));
        // The alphabets most written: Latin up to U+017F, and Greek, Cyrillic and Armenian.
        // The rest is asked for by name.
        foreach (var (from, to) in new[] { (0, 0x180), (0x370, 0x590) }) Say($"lib_cases,{from},{to}", () => Lib.Cases(from, to));
        return 0;
    }
}
