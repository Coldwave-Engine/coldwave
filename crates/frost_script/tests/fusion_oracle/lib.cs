// .NET's library against .NET (docs/fusion-native.md, "The library"): what a list, an
// array, a set, a dictionary keyed by a `Thing` or a tuple, a string and `System.Math` do,
// each written in the engine's own C# and compiled by Fusion with the script. Every method
// takes whole numbers and gives one (`RunLib.cs` is .NET's side, `heap.mjs` node's); none is
// marked. The first half is one method for each thing, and the lines .NET throws on; the
// second is the same on what a seed draws, many times over: lists with many equal keys
// sorted by a key with a tag beside it, the tags' order being .NET's own.
using System;
using System.Collections.Generic;
using Coldwave;

public struct Card : IComparable<Card>
{
    public int Key, Tag;
    public int CompareTo(Card other) => Key.CompareTo(other.Key);
}
public class Crate
{
    public int Key, Tag;
}

public static class Lib
{
    static ulong Next(ulong x)
    {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        return x;
    }
    static ulong Seed(int seed) => (ulong)seed * 0x9E3779B97F4A7C15UL + 1;
    static ulong Mix(ulong hash, long value) => (hash ^ (ulong)value) * 1099511628211UL;
    static ulong Mix(ulong hash, string? text)
    {
        if (text == null) return Mix(hash, -2);
        for (int at = 0; at < text.Length; at++) hash = Mix(hash, text[at]);
        return Mix(hash, -1);
    }
    static ulong Mix(ulong hash, string[] texts)
    {
        foreach (string text in texts) hash = Mix(hash, text);
        return Mix(hash, texts.Length);
    }
    const ulong Start = 14695981039346656037UL;

    static int ByKey(Card a, Card b) => a.Key.CompareTo(b.Key);
    static int Down(Card a, Card b) => b.Key - a.Key;
    static int ByCrate(Crate a, Crate b) => a.Key < b.Key ? -1 : a.Key > b.Key ? 1 : 0;
    static int Backwards(int a, int b) => b.CompareTo(a);
    static bool Odd(int x) => (x & 1) != 0;
    static bool Big(int x) => x > 40;
    static bool Heavy(Card card) => card.Key % 3 == 0;
    static bool Light(Crate crate) => crate.Key < 3;
    static int Count(int a, int b)
    {
        compared++;
        return a.CompareTo(b);
    }
    static int compared;

    static ulong Hashed(List<int> all)
    {
        ulong hash = Mix(Start, all.Count);
        foreach (int one in all) hash = Mix(hash, one);
        return hash;
    }
    static ulong Hashed(int[] all)
    {
        ulong hash = Mix(Start, all.Length);
        foreach (int one in all) hash = Mix(hash, one);
        return hash;
    }
    static ulong Hashed(List<Card> all)
    {
        ulong hash = Mix(Start, all.Count);
        foreach (Card one in all) hash = Mix(Mix(hash, one.Key), one.Tag);
        return hash;
    }

    static List<int> Made(int k)
    {
        var all = new List<int>();
        for (int i = 0; i < k; i++) all.Add((i * 7 + 3) % 11);
        return all;
    }

    // `Insert` at the front, in the middle and at the end, growing as it goes.
    public static ulong Inserted(int k)
    {
        var all = new List<int>();
        for (int i = 0; i < k; i++) all.Insert(i % 3 == 0 ? 0 : i % 3 == 1 ? all.Count : all.Count / 2, i);
        return Hashed(all);
    }

    public static ulong Ranged(int k)
    {
        List<int> all = Made(k);
        all.RemoveRange(2, k / 3);
        all.RemoveRange(all.Count, 0);
        all.RemoveRange(0, 1);
        all.RemoveRange(all.Count - 2, 2);
        return Hashed(all);
    }

    public static ulong Turned(int k)
    {
        List<int> all = Made(k);
        all.Reverse();
        int[] copy = all.ToArray();
        Array.Reverse(copy, 1, copy.Length - 2);
        all.Add(-1);
        Array.Reverse(copy);
        return Mix(Hashed(all), (long)Hashed(copy));
    }

    // A list given a list, an array, itself, and nothing.
    public static ulong Joined(int k)
    {
        List<int> all = Made(k), more = Made(k / 2);
        all.AddRange(more);
        all.AddRange(new[] { 100, 101, 102 });
        all.AddRange(all);
        all.AddRange(new List<int>());
        all.AddRange(Array.Empty<int>());
        return Hashed(all);
    }

    public static ulong Filled(int k)
    {
        int[] all = new int[k];
        Array.Fill(all, 7);
        Array.Fill(all, k, 1, k - 2);
        long[] wide = new long[3];
        Array.Fill(wide, -5L);
        var cards = new Card[4];
        Array.Fill(cards, new Card { Key = 3, Tag = k });
        return Mix(Mix(Hashed(all), wide[2]), cards[3].Tag + Array.Empty<Card>().Length);
    }

    // Whole numbers sorted, a part of an array sorted, both searched: found, and the
    // complement of where one not found would go.
    public static ulong Sorted(int k)
    {
        List<int> all = Made(k);
        all.Sort();
        int[] part = Made(k).ToArray();
        Array.Sort(part, 2, k - 4);
        int[] whole = Made(k).ToArray();
        Array.Sort(whole);
        ulong hash = Mix(Mix(Hashed(all), (long)Hashed(part)), (long)Hashed(whole));
        for (int sought = -1; sought < 12; sought++) hash = Mix(Mix(hash, all.BinarySearch(sought)), Array.BinarySearch(whole, sought));
        return hash;
    }

    // What the sort leaves of equal keys is its own: by the cards' own `CompareTo`, by a
    // method, and backwards by another.
    public static ulong Dealt(int k, int how)
    {
        var cards = new List<Card>();
        for (int i = 0; i < k; i++) cards.Add(new Card { Key = (i * 7 + 3) % 5, Tag = i });
        switch (how)
        {
            case 0: cards.Sort(); break;
            case 1: cards.Sort(ByKey); break;
            case 2: cards.Sort(Down); break;
            default:
                Card[] dealt = cards.ToArray();
                Array.Sort(dealt, Down);
                cards.Clear();
                cards.AddRange(dealt);
                Array.Sort(dealt);
                cards.AddRange(dealt);
                break;
        }
        return Hashed(cards);
    }

    // Objects sorted by a method; one of them none, which the method is never asked of here.
    public static ulong Crated(int k)
    {
        var crates = new List<Crate>();
        for (int i = 0; i < k; i++) crates.Add(new Crate { Key = (i * 5 + 1) % 4, Tag = i });
        crates.Sort(ByCrate);
        ulong hash = Start;
        foreach (Crate crate in crates) hash = Mix(Mix(hash, crate.Key), crate.Tag);
        hash = Mix(hash, crates.FindIndex(Light));
        hash = Mix(hash, crates.RemoveAll(Light));
        Crate? found = crates.Find(Light);
        return Mix(Mix(hash, crates.Count), found == null ? -1 : found.Tag);
    }

    public static ulong Floats(int k)
    {
        var all = new List<double>();
        for (int i = 0; i < k; i++) all.Add(i % 5 == 0 ? double.NaN : i % 7 == 0 ? -0.0 : i % 7 == 3 ? 0.0 : ((i * 7 + 3) % 11 - 5) * 0.5);
        all.Sort();
        float[] single = new float[k];
        for (int i = 0; i < k; i++) single[i] = i % 4 == 0 ? float.NaN : i % 3 == 0 ? -0f : (float)((i * 5) % 7) - 3f;
        Array.Sort(single);
        ulong hash = Start;
        foreach (double one in all) hash = Mix(hash, double.IsNaN(one) ? 99 : one == 0.0 ? (1.0 / one < 0 ? -1 : 1) * 77 : (long)(one * 2));
        foreach (float one in single) hash = Mix(hash, float.IsNaN(one) ? 99 : one == 0f ? (1f / one < 0 ? -1 : 1) * 77 : (long)one);
        hash = Mix(Mix(hash, all.BinarySearch(1.5)), all.BinarySearch(double.NaN));
        return Mix(Mix(hash, all.LastIndexOf(double.NaN)), all.LastIndexOf(0.0));
    }

    // A list asked of each item, by methods named here.
    public static ulong Asked(int k)
    {
        List<int> all = Made(k);
        ulong hash = Mix(Mix(Mix(Start, all.FindIndex(Odd)), all.FindIndex(Big)), all.Find(Odd));
        hash = Mix(Mix(hash, all.Exists(Big) ? 1 : 0), all.Find(Big));
        hash = Mix(Mix(hash, all.LastIndexOf(3)), all.LastIndexOf(77));
        hash = Mix(hash, all.RemoveAll(Big));
        hash = Mix(hash, all.RemoveAll(Odd));
        all.Sort(Backwards);
        var cards = new List<Card> { new Card { Key = 3, Tag = 1 }, new Card { Key = 4, Tag = 2 }, new Card { Key = 6, Tag = 3 } };
        hash = Mix(Mix(hash, cards.RemoveAll(Heavy)), cards.Find(Heavy).Tag);
        return Mix(Mix(hash, (long)Hashed(all)), (long)Hashed(cards));
    }

    // How often .NET's sort asks its method, and in what it leaves a static: the same sort.
    public static ulong Counted(int k)
    {
        compared = 0;
        List<int> all = Made(k);
        all.Sort(Count);
        return Mix(Hashed(all), compared);
    }

    // A set, gone over in .NET's order: the slot a removed item left is the next one taken.
    public static ulong Sets(int k)
    {
        var set = new HashSet<int> { 5, 9 };
        var wide = new HashSet<long>(k);
        ulong hash = Start;
        for (int i = 0; i < k; i++)
        {
            hash = Mix(hash, set.Add((i * 7) % 13) ? 1 : 0);
            wide.Add((long)i << 33);
            if (i % 4 == 3) hash = Mix(hash, set.Remove(i - 2) ? 1 : 0);
        }
        hash = Mix(Mix(hash, set.Count), set.Contains(5) ? 1 : 0);
        foreach (int one in set) hash = Mix(hash, one);
        foreach (long one in wide) hash = Mix(hash, one);
        set.Clear();
        set.Add(k);
        foreach (int one in set) hash = Mix(hash, one);
        return Mix(hash, set.Count + wide.Count);
    }

    // A dictionary keyed by a thing, by a pair of texts and by a tuple with a number in it.
    public static ulong Keyed(int k)
    {
        var byThing = new Dictionary<Thing, int>();
        var byName = new Dictionary<(string, string), double>();
        var byAll = new Dictionary<(string, int, long), string>();
        ulong hash = Start;
        for (int i = 0; i < k; i++)
        {
            var thing = new Thing { Place = i % 5 + 1, Uses = i % 3 };
            byThing[thing] = byThing.TryGetValue(thing, out int was) ? was + i : i;
            byName[("part" + i % 4, i % 2 == 0 ? "x" : "y")] = i * 0.5;
            byAll[("k" + i % 3, i % 2, i % 5)] = "v" + i;
            if (i % 6 == 5) hash = Mix(hash, byThing.Remove(new Thing { Place = i % 5, Uses = (i - 1) % 3 }) ? 1 : 0);
        }
        foreach (var (thing, count) in byThing) hash = Mix(Mix(Mix(hash, thing.Place), thing.Uses), count);
        foreach (var pair in byName) hash = Mix(Mix(Mix(hash, pair.Key.Item1.Length), pair.Key.Item2[0]), (long)(pair.Value * 2));
        foreach (var pair in byAll) hash = Mix(Mix(hash, pair.Key.Item2 * 10 + pair.Key.Item3), pair.Value.Length);
        hash = Mix(hash, byName.ContainsKey(("part1", "y")) ? 1 : 0);
        hash = Mix(hash, byName.ContainsKey(("part1", "x")) ? 1 : 0);
        string? none = k > 100 ? "" : null;
        byName[(none!, "x")] = 4;
        hash = Mix(hash, byName.ContainsKey((none!, "x")) ? 1 : 0);
        return Mix(hash, byThing.Count * 100 + byName.Count * 10 + byAll.Count);
    }

    // `Math.Clamp`, `Sign`, and `Min` and `Max` of a `long`: every pair and triple of a few numbers.
    public static ulong Maths(int k)
    {
        ulong hash = Start;
        int[] whole = { int.MinValue, -3, 0, 2, k, int.MaxValue };
        double[] real = { double.NegativeInfinity, -2.5, -0.0, 0.0, 1.5, k, double.PositiveInfinity, double.NaN };
        foreach (int a in whole)
        {
            hash = Mix(Mix(hash, Math.Sign(a)), Math.Sign((long)a << 8));
            foreach (int b in whole)
            {
                hash = Mix(Mix(hash, Math.Min((long)a << 20, b)), (long)Math.Max((ulong)(uint)a << 31, (uint)b));
                foreach (int c in whole)
                    if (b <= c) hash = Mix(Mix(Mix(hash, Math.Clamp(a, b, c)), Math.Clamp((long)a << 3, b, (long)c + 5)), Math.Clamp((uint)a, (uint)Math.Min((uint)b, (uint)c), (uint)Math.Max((uint)b, (uint)c)));
            }
        }
        foreach (double a in real)
            foreach (double b in real)
                foreach (double c in real)
                {
                    if (b > c) continue;
                    double held = Math.Clamp(a, b, c);
                    float single = Math.Clamp((float)a, (float)b, (float)c);
                    hash = Mix(hash, double.IsNaN(held) ? 99 : held == 0.0 ? (1.0 / held < 0 ? -7 : 7) : (held > 1e300 || held < -1e300) ? (held < 0 ? -8 : 8) : (long)(held * 2));
                    hash = Mix(hash, float.IsNaN(single) ? 99 : single == 0f ? (1f / single < 0 ? -7 : 7) : (single > 1e30f || single < -1e30f) ? (single < 0 ? -8 : 8) : (long)(single * 2));
                }
        for (int at = 0; at < 7; at++) hash = Mix(Mix(hash, Math.Sign(real[at])), MathF.Sign((float)real[at]));
        return hash;
    }

    // Where .NET throws, each on its own line.
    public static int Stops(int which)
    {
        List<int> all = Made(6);
        List<int>? none = which >= 0 ? null : all;
        int[]? nothing = which >= 0 ? null : new int[2];
        double zero = which - which;
        switch (which)
        {
            case 0: all.Insert(7, 1); return 0; // stop: insert past
            case 1: all.Insert(-1, 1); return 1; // stop: insert before
            case 2: all.Insert(6, 1); return all.Count;
            case 3: all.RemoveRange(4, 3); return 3; // stop: range past
            case 4: all.RemoveRange(-1, 1); return 4; // stop: range before
            case 5: none!.Sort(); return 5; // stop: sort none
            case 6: none!.Reverse(); return 6; // stop: reverse none
            case 7: all.AddRange(none!); return 7; // stop: add none
            case 8: return none!.ToArray().Length; // stop: array of none
            case 9: Array.Sort(nothing!); return 9; // stop: sort nothing
            case 10: Array.Reverse(nothing!); return 10; // stop: reverse nothing
            case 11: Array.Fill(nothing!, 1); return 11; // stop: fill nothing
            case 12: Array.Fill(new int[4], 1, 2, 3); return 12; // stop: fill past
            case 13: Array.Sort(new int[4], 3, 2); return 13; // stop: sort past
            case 14: return Math.Clamp(which, 9, 8); // stop: clamp
            case 15: return (int)Math.Clamp(1.5, 2.0 + zero, 1.0); // stop: clamp real
            case 16: return Math.Sign(zero / zero); // stop: sign
            case 17: return MathF.Sign((float)(zero / zero)); // stop: sign single
            case 18: return new HashSet<int>(which - 19).Count; // stop: set size
            case 19: return none!.FindIndex(Odd); // stop: find in none
            case 20: return none!.RemoveAll(Odd); // stop: remove from none
            case 21: none!.Sort(Backwards); return 21; // stop: sort none by
            case 22: return (int)Math.Clamp(zero / zero, 1.0, 2.0) + (int)Math.Clamp(1.0, zero / zero, 0.0) + 22;
            default: return all.BinarySearch(4) + none!.BinarySearch(4); // stop: search none
        }
    }

    // What a string does that is the same whatever the culture: its case under the
    // invariant one, and what compares code units alone.
    public static ulong Worded(int k)
    {
        string text = "  The quick brown fox, the lazy dog. " + k + " \u00c9cole, \u00c5ngstr\u00f6m, \u03b1\u03b2 \u0416 \ud801\udc28\u2003  ";
        ulong hash = Mix(Mix(Start, text.ToUpperInvariant()), text.ToLowerInvariant());
        hash = Mix(Mix(Mix(hash, text.Trim()), text.TrimStart()), text.TrimEnd());
        hash = Mix(Mix(Mix(hash, "xxaxx".Trim('x')), "xxaxx".TrimStart('x')), "a.b...".TrimEnd('.'));
        hash = Mix(Mix(Mix(hash, "".Trim()), "   ".TrimEnd()), "\t 9".Trim().TrimEnd('.'));
        hash = Mix(Mix(hash, text.Split(' ')), text.Split(", "));
        hash = Mix(Mix(Mix(hash, "a,,b,".Split(',')), "".Split(',')), "aaaa".Split("aa"));
        hash = Mix(Mix(hash, text.Split("")), "none".Split("xyz"));
        hash = Mix(Mix(hash, text.Replace('o', '0')), text.Replace("the", "a"));
        string? nothing = k < 0 ? "" : null;
        hash = Mix(Mix(Mix(hash, "aaaaa".Replace("aa", "b")), "banana".Replace("an", nothing)), "banana".Replace("a", "aa"));
        string[] words = text.Trim().Split(' ');
        var listed = new List<string>();
        listed.AddRange(words);
        hash = Mix(Mix(Mix(hash, string.Join(", ", words)), string.Join("", listed)), string.Join('-', words));
        hash = Mix(Mix(hash, string.Join(nothing, words)), string.Join("+", new[] { "a", nothing, "c" }));
        hash = Mix(Mix(hash, string.Join(";", new string[0])), string.Join(";", new List<string> { "one" }));
        listed.Sort(string.CompareOrdinal);
        hash = Mix(hash, string.Join("|", listed));
        hash = Mix(Mix(Mix(hash, string.CompareOrdinal("abc", "abd")), string.CompareOrdinal("b", "abc")), string.CompareOrdinal("ab", "abc"));
        hash = Mix(Mix(Mix(hash, string.CompareOrdinal(nothing, "a")), string.CompareOrdinal("a", nothing)), string.CompareOrdinal(nothing, nothing));
        return Mix(hash, (text.Contains("fox", StringComparison.Ordinal) ? 1 : 0) + (text.Equals("fox", StringComparison.Ordinal) ? 2 : 0));
    }

    // Where .NET throws for a string.
    public static int Wordless(int which)
    {
        string? none = which >= 0 ? null : "";
        string[]? nothing = which >= 0 ? null : new string[1];
        switch (which)
        {
            case 0: return none!.Trim().Length; // stop: trim none
            case 1: return none!.ToUpperInvariant().Length; // stop: upper none
            case 2: return none!.Split(' ').Length; // stop: split none
            case 3: return "abc".Replace("", "x").Length; // stop: replace nothing
            case 4: return "abc".Replace(none!, "x").Length; // stop: replace none
            case 5: return none!.Replace('a', 'b').Length; // stop: replace in none
            case 6: return string.Join(",", nothing!).Length; // stop: join nothing
            default: return "abc".Replace("b", none).Length + string.Join(none, new[] { "a", "b" }).Length;
        }
    }

    // What changes a list stops a `foreach` over it, as under .NET; what does not, does not.
    public static int Changing(int which)
    {
        List<int> all = Made(6);
        var set = new HashSet<int> { 1, 2, 3 };
        int seen = 0;
        switch (which)
        {
            case 0:
                foreach (int one in all) { all.Sort(); seen++; } // stop: sorted under
                break;
            case 1:
                foreach (int one in all) { all.Reverse(); seen++; } // stop: reversed under
                break;
            case 2:
                foreach (int one in all) { all.RemoveAll(Big); seen++; }
                break;
            case 3:
                foreach (int one in all) { all.RemoveAll(Odd); seen++; } // stop: removed under
                break;
            case 4:
                foreach (int one in all) { all.RemoveRange(0, 0); all.AddRange(new List<int>()); seen += all.FindIndex(Odd) + all.ToArray().Length + all.BinarySearch(3); }
                break;
            case 5:
                foreach (int one in all) { all.RemoveRange(0, all.Count); seen++; } // stop: emptied under
                break;
            case 6:
                foreach (int one in all) { all.Insert(0, 1); seen++; } // stop: inserted under
                break;
            case 7:
                foreach (int one in all) { all.Sort(Backwards); seen++; } // stop: sorted by under
                break;
            case 8:
                foreach (int one in set) { set.Remove(one); set.Contains(2); seen++; }
                break;
            case 9:
                foreach (int one in set) { set.Add(one + 10); seen++; } // stop: added under
                break;
            case 10:
                foreach (int one in set) { set.Add(one); set.Clear(); seen++; }
                break;
            default:
                var single = new List<int> { 4 };
                foreach (int one in single) { single.Sort(); seen++; } // stop: one sorted under
                break;
        }
        return seen;
    }

    // ---- The same, on what a seed draws.

    // Cards of few keys sorted one of four ways: where each tag lands is .NET's sort's own.
    public static ulong Sorts(int seed, int count, int keys, int how)
    {
        ulong x = Seed(seed);
        var cards = new List<Card>();
        for (int i = 0; i < count; i++)
        {
            x = Next(x);
            cards.Add(new Card { Key = (int)(x >> 20) % keys - keys / 2, Tag = i });
        }
        if (how == 0) cards.Sort();
        else if (how == 1) cards.Sort(ByKey);
        else if (how == 2) cards.Sort(Down);
        else
        {
            Card[] dealt = cards.ToArray();
            Array.Sort(dealt, count / 4, count / 2);
            Array.Sort(dealt, ByKey);
            cards.Clear();
            cards.AddRange(dealt);
        }
        return Hashed(cards);
    }

    // Numbers sorted: whole ones, and doubles and floats with both zeros and what is not a number among them.
    public static ulong Numbers(int seed, int count)
    {
        ulong x = Seed(seed);
        var whole = new List<int>();
        var wide = new long[count];
        var real = new List<double>();
        var single = new float[count];
        for (int i = 0; i < count; i++)
        {
            x = Next(x);
            whole.Add((int)(x >> 40) % 50 - 25);
            wide[i] = (long)x >> (int)(x & 31);
            int kind = (int)(x >> 8) & 15;
            real.Add(kind == 0 ? double.NaN : kind == 1 ? -0.0 : kind == 2 ? 0.0 : ((int)(x >> 30) % 64 - 32) * 0.25);
            single[i] = kind == 3 ? float.NaN : kind == 4 ? -0f : kind == 5 ? 0f : (int)(x >> 34) % 16 - 8;
        }
        whole.Sort();
        Array.Sort(wide);
        real.Sort();
        Array.Sort(single);
        ulong hash = Hashed(whole);
        foreach (long one in wide) hash = Mix(hash, one);
        foreach (double one in real) hash = Mix(hash, double.IsNaN(one) ? 99 : one == 0.0 ? (1.0 / one < 0 ? -1 : 1) * 77 : (long)(one * 4));
        foreach (float one in single) hash = Mix(hash, float.IsNaN(one) ? 99 : one == 0f ? (1f / one < 0 ? -1 : 1) * 77 : (long)one);
        for (int sought = -26; sought < 26; sought += 3) hash = Mix(Mix(hash, whole.BinarySearch(sought)), real.BinarySearch(sought * 0.25));
        return hash;
    }

    // A list changed every way the library changes one, in an order a seed gives.
    public static ulong Lists(int seed, int steps)
    {
        ulong x = Seed(seed), hash = Start;
        var all = new List<int>();
        for (int step = 0; step < steps; step++)
        {
            x = Next(x);
            int value = (int)(x >> 16) % 100, at = all.Count == 0 ? 0 : (int)((x >> 40) % (ulong)(all.Count + 1));
            switch ((int)(x & 15))
            {
                case 0: case 1: case 2: all.Insert(at, value); break;
                case 3: all.Add(value); break;
                case 4: all.RemoveRange(at, (all.Count - at) / 2); break;
                case 5: all.Reverse(); break;
                case 6: all.Sort(); break;
                case 7: all.Sort(Backwards); break;
                case 8: hash = Mix(hash, all.RemoveAll(Big)); break;
                case 9: all.AddRange(all.Count < 40 ? all : new List<int> { value, at }); break;
                case 10: all.AddRange(new[] { value, -value }); break;
                case 11: hash = Mix(Mix(hash, all.FindIndex(Odd)), all.LastIndexOf(value)); break;
                case 12: hash = Mix(Mix(hash, all.Find(Big)), all.Exists(Odd) ? 1 : 0); break;
                case 13: if (all.Count > 60) all.RemoveRange(10, all.Count - 20); break;
                case 14: hash = Mix(hash, (long)Hashed(all.ToArray())); break;
                default: all.Insert(0, -value); break;
            }
            if (step % 7 == 0) hash = Mix(hash, (long)Hashed(all));
        }
        return Mix(hash, (long)Hashed(all));
    }

    // A set added to, taken from and emptied in an order a seed gives, gone over now and then.
    public static ulong Mixed(int seed, int steps)
    {
        ulong x = Seed(seed), hash = Start;
        var set = new HashSet<int>();
        var wide = new HashSet<long>(seed & 7);
        for (int step = 0; step < steps; step++)
        {
            x = Next(x);
            int item = (int)(x >> 16) % 61 - 9;
            int what = (int)(x & 15);
            if (what < 8) hash = Mix(hash, (set.Add(item) ? 1 : 0) + (wide.Add((long)item * 4000000007L) ? 2 : 0));
            else if (what < 14) hash = Mix(hash, (set.Remove(item) ? 1 : 0) + (wide.Remove((long)item * 4000000007L) ? 2 : 0));
            else if (what == 14) hash = Mix(hash, (set.Contains(item) ? 1 : 0) + (wide.Contains(item) ? 2 : 0));
            else if ((x >> 8 & 7) == 0) set.Clear();
            if (step % 37 == 0)
            {
                foreach (int one in set) hash = Mix(hash, one);
                foreach (long one in wide) hash = Mix(hash, one);
                hash = Mix(hash, set.Count * 1000 + wide.Count);
            }
        }
        foreach (int one in set) hash = Mix(hash, one);
        return hash;
    }

    // Dictionaries keyed by a thing and by a tuple of texts, in an order a seed gives.
    public static ulong Things(int seed, int steps)
    {
        ulong x = Seed(seed), hash = Start;
        var byThing = new Dictionary<Thing, long>();
        var byName = new Dictionary<(string, string, string), int>();
        for (int step = 0; step < steps; step++)
        {
            x = Next(x);
            var thing = new Thing { Place = (int)(x >> 12) % 9, Uses = (int)(x >> 20) % 3 };
            var name = ("a" + (x >> 30) % 3, (x >> 34) % 2 == 0 ? "" : "b", "c" + (x >> 36) % 4);
            int what = (int)(x & 7);
            if (what < 4)
            {
                byThing[thing] = (long)(x >> 3);
                byName[name] = step;
            }
            else if (what < 6) hash = Mix(hash, (byThing.Remove(thing) ? 1 : 0) + (byName.Remove(name) ? 2 : 0));
            else hash = Mix(hash, (byThing.TryGetValue(thing, out long kept) ? kept : -1) + (byName.ContainsKey(name) ? 1 : 0));
            if (step % 29 == 0)
            {
                foreach (var (key, value) in byThing) hash = Mix(Mix(hash, key.Place * 4 + key.Uses), value);
                foreach (var (key, value) in byName) hash = Mix(Mix(hash, key.Item1[1] + key.Item2.Length + key.Item3[1]), value);
            }
        }
        return Mix(hash, byThing.Count * 100 + byName.Count);
    }

    // Strings a seed draws of letters of four alphabets, spaces of several kinds and
    // marks, cut, joined, changed and put in order.
    public static ulong Words(int seed, int count)
    {
        ulong x = Seed(seed), hash = Start;
        string letters = "abcXYZ ,.-_ \t" + "\u00e9\u00c9\u00df\u00ff\u0131\u0130\u03b1\u03a3\u03c2\u0416\u0436\u01c5\u0085\u00a0\u2003\u3000\u200b\ud801\udc28\ud801\udc00\ud83d\ude00\u1e9e\u2c65\u10d0";
        var kept = new List<string>();
        for (int i = 0; i < count; i++)
        {
            x = Next(x);
            char[] made = new char[(int)(x & 31)];
            for (int at = 0; at < made.Length; at++)
            {
                x = Next(x);
                made[at] = letters[(int)((x >> 24) % (ulong)letters.Length)];
            }
            string text = new string(made, 0, made.Length);
            char one = letters[(int)((x >> 8) % (ulong)letters.Length)], other = letters[(int)((x >> 16) % (ulong)letters.Length)];
            string cut = "" + one + other;
            hash = Mix(Mix(Mix(hash, text.ToUpperInvariant()), text.ToLowerInvariant()), text.Trim());
            hash = Mix(Mix(Mix(hash, text.TrimStart(one)), text.TrimEnd(other)), text.Replace(one, other));
            string[] parts = text.Split(one);
            hash = Mix(Mix(Mix(hash, parts), text.Split(cut)), text.Replace(cut, i % 3 == 0 ? null : i % 3 == 1 ? "" : cut + one));
            hash = Mix(Mix(hash, string.Join(cut, parts)), string.Join(other, parts));
            if (kept.Count < 40) kept.Add(text);
            hash = Mix(hash, string.CompareOrdinal(text, kept[i % kept.Count]));
        }
        kept.Sort(string.CompareOrdinal);
        return Mix(hash, string.Join("/", kept));
    }

    // Every code unit from `from` up to `to`, alone between two letters: its two cases, and
    // whether `Trim` takes it for white space.
    public static ulong Cases(int from, int to)
    {
        ulong hash = Start;
        char[] made = new char[3];
        for (int unit = from; unit < to; unit++)
        {
            made[0] = 'a';
            made[1] = (char)unit;
            made[2] = 'Z';
            string text = new string(made, 0, 3);
            hash = Mix(Mix(hash, text.ToUpperInvariant()), text.ToLowerInvariant());
            made[0] = (char)unit;
            made[1] = 'x';
            made[2] = (char)unit;
            hash = Mix(hash, new string(made, 0, 3).Trim().Length);
        }
        return hash;
    }

    // Every pair of the surrogate `high` with a low one: one code point past the first 65,536.
    public static ulong Pairs(int high)
    {
        ulong hash = Start;
        char[] made = new char[2];
        made[0] = (char)high;
        for (int low = 0xDC00; low < 0xE000; low++)
        {
            made[1] = (char)low;
            string text = new string(made, 0, 2);
            hash = Mix(Mix(hash, text.ToUpperInvariant()), text.ToLowerInvariant());
        }
        return hash;
    }
}
