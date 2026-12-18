// Small things a game's loaders asked for, against .NET (docs/fusion-native.md, "The
// library"): `LastIndexOf` of a `char`, `FindLastIndex` of a list, and a list made of
// another list or of an array. Each method gives a whole number or stops where .NET
// throws. `RunSmall.cs` is .NET's side, `flow.mjs` node's.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;

[FusionCompile]
public static class Small
{
    static string Name(int n) => n < 0 ? null! : n == 0 ? "" : n == 1 ? "rarity_fine" : n == 2 ? "_" : n == 3 ? "plain" : "a_b_c" + n;

    // The last place a character is at, or -1; none of a string that is null.
    public static int Last(int n) => Name(n).LastIndexOf('_') * 100 + Name(n).LastIndexOf('e'); // stop: last

    // What is after the last underscore, as a loader cuts a row's name.
    public static int Cut(int n)
    {
        string name = Name(n);
        return name.Substring(name.LastIndexOf('_') + 1).Length;
    }

    // The last item a test says yes to, or -1: asked from the end.
    public static int Found(int n, int below)
    {
        List<int> all = n < 0 ? null! : new List<int>();
        for (int i = 0; i < n; i++) all.Add(i * 7 % 10);
        int asked = 0;
        int at = all.FindLastIndex(one => { asked++; return one < below; }); // stop: found
        return at * 100 + asked;
    }

    // A list made of a list holds the same items and is another list.
    public static int Copied(int n)
    {
        List<int> all = n < 0 ? null! : new List<int>();
        for (int i = 0; i < n; i++) all.Add(i * i);
        var copy = new List<int>(all); // stop: copied
        copy.Add(-1);
        if (n > 0) all[0] = 50;
        int sum = copy.Count * 1000 + all.Count;
        foreach (int one in copy) sum += one;
        return sum;
    }

    // And of an array; of strings too.
    public static int Arrayed(int n)
    {
        string[] names = n < 0 ? null! : new string[n];
        for (int i = 0; i < n; i++) names[i] = Name(i + 1);
        var all = new List<string>(names); // stop: arrayed
        all.Add("end");
        int sum = all.Count;
        foreach (string one in all) sum = sum * 31 + one.Length;
        return sum;
    }

    // A `foreach` over two lists joined (`Concat`): all of the first, then all of the
    // second as it is when the first ends; a list changed while it is gone over stops, and
    // so does none of either, before anything is gone over.
    public static int Joined(int n)
    {
        var first = new List<int> { 1, 2, 3 };
        var second = new List<int> { 10, 20 };
        int sum = 0;
        foreach (int one in first.Concat(second))
        {
            if (one == 2) continue;
            sum = sum * 3 + one;
            if (one == 3) second.Add(n);
            if (n == 4 && one == 20) second.Add(1); // stop: joined
        }
        List<int> none = n == 5 ? null! : first;
        int[] more = { 7, n };
        foreach (int one in none.Concat(more)) sum += one; // stop: joined none
        return sum;
    }
}
