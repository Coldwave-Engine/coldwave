// A set of strings against .NET (docs/fusion-native.md, "The library"): `HashSet<string>`,
// which is the engine's own `FusedStrings` under Fusion. Each method gives a whole number
// or stops where .NET throws. `RunSets.cs` is .NET's side, `flow.mjs` node's.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Sets
{
    static string Name(int n) => n < 0 ? null! : "k" + n % 37;

    // The items in the order a `foreach` goes over them, as one number.
    static int Order(HashSet<string> set)
    {
        int all = set.Count;
        foreach (string one in set) all = all * 31 + (one == null ? 7 : one.Length == 0 ? 3 : one.Length * 100 + one[one.Length - 1]);
        return all;
    }

    // Added, found, removed and counted; an item added twice is there once.
    public static int Kept(int n)
    {
        var set = new HashSet<string>();
        int got = 0;
        for (int i = 0; i < n; i++) got += set.Add(Name(i * 5)) ? 1 : 0;
        got = got * 10 + (set.Contains(Name(5)) ? 1 : 0);
        got = got * 10 + (set.Contains("K5") ? 1 : 0);
        got = got * 10 + (set.Remove(Name(10)) ? 1 : 0);
        got = got * 10 + (set.Remove(Name(10)) ? 1 : 0);
        return got * 100 + set.Count;
    }

    // A string that is null is an item like any other.
    public static int None(int n)
    {
        var set = new HashSet<string> { "a", null!, "b" };
        int got = set.Contains(null!) ? 1 : 0;
        got = got * 10 + (set.Add(null!) ? 1 : 0);
        got = got * 10 + (set.Add(Name(-1)) ? 1 : 0);
        if (n > 0) got = got * 10 + (set.Remove(Name(-n)) ? 1 : 0);
        got = got * 10 + (set.Contains(Name(-1)) ? 1 : 0);
        got = got * 10 + (set.Contains("") ? 1 : 0);
        if (n > 1) set.Add("");
        return got * 1000 + Order(set) % 1000;
    }

    // The slot a removed item left is the next one taken; clearing starts again.
    public static int Ordered(int n)
    {
        var set = new HashSet<string>(n % 4);
        for (int i = 0; i < 12; i++) set.Add(Name(i));
        set.Remove(Name(3));
        set.Remove(Name(8));
        set.Remove(Name(0));
        if (n > 0) set.Add("first");
        if (n > 1) set.Add("second");
        if (n > 2) set.Add(null!);
        if (n > 3) set.Add("fourth");
        if (n > 4) { set.Clear(); set.Add("z"); set.Add(Name(2)); }
        return Order(set);
    }

    // What a seed draws: items added and removed in any order, the order gone over held.
    public static int Drawn(int seed, int steps)
    {
        var set = new HashSet<string>();
        uint state = (uint)seed * 2654435761u + 1;
        int sum = 0;
        for (int step = 0; step < steps; step++)
        {
            state = state * 1664525u + 1013904223u;
            int item = (int)(state >> 16) % 41 - 2, how = (int)(state >> 8) % 7;
            if (how < 3) sum += set.Add(Name(item)) ? 1 : 0;
            else if (how < 5) sum += set.Remove(Name(item)) ? 3 : 0;
            else if (how < 6) sum += set.Contains(Name(item)) ? 5 : 0;
            else if (step % 29 == 0) set.Clear();
            sum = sum * 3 + Order(set);
        }
        return sum;
    }

    // Where .NET throws: a capacity below zero, a set that is none, an item added while a
    // `foreach` goes over it. Removing one meanwhile throws nothing.
    public static int Stops(int which)
    {
        HashSet<string> none = which == 1 ? null! : new HashSet<string> { "a", "b", "c" };
        switch (which)
        {
            case 0: return new HashSet<string>(which - 1).Count; // stop: size
            case 1: return none.Add("x") ? 1 : 0; // stop: none
            case 2:
                foreach (string one in none) none.Add(one + "x"); // stop: added
                return none.Count;
            case 3:
                foreach (string one in none) none.Add(one);
                return none.Count;
            default:
                int went = 0;
                foreach (string one in none) { none.Remove("c"); went++; }
                return went * 10 + none.Count;
        }
    }
}
