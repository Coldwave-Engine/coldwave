// The proof of the engine's text where C# names no rule (`src/fusion/text/Text.cs`, which
// is compiled into this program): `FusionText.Starts`, `Ends`, `Find`, `FindLast` and
// `Compare` give what .NET's `StartsWith(string)`, `EndsWith(string)`, `IndexOf(string)`,
// `LastIndexOf(string)`, `CompareTo` and `string.Compare` give with no `StringComparison`,
// which is what they give with `StringComparison.Ordinal` (and for the last two the sign
// of `string.CompareOrdinal`, which `Order` has too). Run by `starts.rs` as the oracle's
// .NET runs (`walk.sh`): with invariant globalization, as the engine starts .NET for a
// game and as every export of one is compiled. It prints how many cases it
// tried, how many questions it asked of them, and how many answers were not .NET's (none,
// or this fails).
using System;
using System.Collections.Generic;
using System.Globalization;
public static class RunAll
{
    static long cases, asked, wrong, said;
    static ulong seed = 0x9e3779b97f4a7c15;

    static int Next(int below)
    {
        seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
        return (int)((seed >> 33) % (ulong)below);
    }

    static string Shown(string s)
    {
        var all = new System.Text.StringBuilder("\"");
        foreach (char c in s) all.Append(c >= 32 && c < 127 ? c.ToString() : "\\u" + ((int)c).ToString("x4", CultureInfo.InvariantCulture));
        return all.Append('"').ToString();
    }

    static void Wrong(string s, string what, string call, object dotnet, object named, object ours)
    {
        if (wrong++ < 20) Console.WriteLine($"wrong: {Shown(s)}.{call}({Shown(what)}) is {dotnet} with nothing named and {named} with `Ordinal`; Fusion says {ours}");
    }

    // One case: the text's start or its end (`end`), then where what is sought is from
    // that side, then which of the two is first, as the instance's method or the static one.
    static void One(string s, string what, bool end)
    {
        cases++;
        asked += 3;
        bool bare = end ? s.EndsWith(what) : s.StartsWith(what);
        bool named = end ? s.EndsWith(what, StringComparison.Ordinal) : s.StartsWith(what, StringComparison.Ordinal);
        bool ours = end ? FusionText.Ends(s, what) : FusionText.Starts(s, what);
        if (bare != named || ours != bare) Wrong(s, what, end ? "EndsWith" : "StartsWith", bare, named, ours);
        int at = end ? s.LastIndexOf(what) : s.IndexOf(what);
        int atNamed = end ? s.LastIndexOf(what, StringComparison.Ordinal) : s.IndexOf(what, StringComparison.Ordinal);
        int atOurs = end ? FusionText.FindLast(s, what) : FusionText.Find(s, what, 0);
        if (at != atNamed || atOurs != at) Wrong(s, what, end ? "LastIndexOf" : "IndexOf", at, atNamed, atOurs);
        int order = end ? string.Compare(s, what) : s.CompareTo(what);
        int units = string.CompareOrdinal(s, what), mine = FusionText.Compare(s, what);
        if (mine != order || Math.Sign(order) != Math.Sign(units) || Math.Sign(FusionText.Order(s, what)) != Math.Sign(order)) Wrong(s, what, end ? "Compare" : "CompareTo", order, units, mine);
    }

    static void Both(string s, string what) { One(s, what, false); One(s, what, true); }

    // A case by name, with the answer the code units give written beside it.
    static void Named(string s, string what, bool end, bool answer)
    {
        said++;
        if ((end ? FusionText.Ends(s, what) : FusionText.Starts(s, what)) != answer) { wrong++; Console.WriteLine($"not {answer}: {Shown(s)} {Shown(what)}"); }
        One(s, what, end);
    }

    // What a culture has rules for: controls, a hyphen and an apostrophe, the last of ASCII,
    // a soft hyphen, combining accents, spaces and joiners of no width, a byte order mark,
    // letters with accents and of two cases, a wide letter, a pair of surrogates and each
    // half alone, a kana and its mark, a digit of another script.
    const string Odd = "\0\u0001\t\n\r\u001f-'\u007f\u0080 ­̧́̈​‌‍⁠﻿éßİıǅＡ😀が٠—·ͅ가";

    static char Drawn()
    {
        int kind = Next(100);
        return kind < 70 ? (char)(32 + Next(95)) : kind < 88 ? Odd[Next(Odd.Length)] : kind < 94 ? (char)Next(128) : (char)Next(0x10000);
    }

    public static int Main()
    {
        // Invariant globalization, or this proves nothing of the engine's .NET: a soft hyphen
        // is a character like any other there, and nothing to a culture's rules.
        if ("\u00adPad".StartsWith("Pad")) { Console.WriteLine("this .NET compares by a culture's rules"); return 1; }
        // Every printable character of ASCII with every code unit there is, before it, after
        // it and alone, as the text and as what is sought.
        for (int c = 32; c <= 126; c++)
            for (int u = 0; u < 0x10000; u++)
            {
                string one = ((char)c).ToString(), other = ((char)u).ToString();
                Both(one, other); Both(other, one); Both(one + other, one); Both(other + one, one); Both(one, one + other); Both(one, other + one);
            }
        // Every text of up to two printable characters with every one of up to one, both ways round.
        var shorts = new List<string> { "" };
        for (int c = 32; c <= 126; c++) shorts.Add(((char)c).ToString());
        var pairs = new List<string>(shorts);
        for (int c = 32; c <= 126; c++) for (int d = 32; d <= 126; d++) pairs.Add(new string(new[] { (char)c, (char)d }));
        foreach (string s in pairs) foreach (string what in shorts) { Both(s, what); Both(what, s); }
        // Every text of up to three of a few characters with every other: letters of two
        // cases, and what a culture ignores, joins or orders its own way.
        char[] few = { 'a', 'b', 'A', '-', '\'', '\0', '\n', '­', '́', '‍' };
        var small = new List<string> { "" };
        for (int from = 0, length = 0; length < 3; length++)
        {
            int until = small.Count;
            for (int at = from; at < until; at++) foreach (char c in few) small.Add(small[at] + c);
            from = until;
        }
        foreach (string s in small) foreach (string what in small) Both(s, what);
        // Drawn texts: what is sought is the text's own start or end, or a text of its own,
        // then one character of either changed; and a text of printable characters with
        // anything at all after (or before) the character that follows what is sought.
        for (int n = 0; n < 6_000_000; n++)
        {
            int length = Next(12), sought = Next(6), kind = Next(5);
            var s = new char[length];
            var what = new char[sought];
            for (int at = 0; at < length; at++) s[at] = kind == 0 ? Drawn() : (char)(32 + Next(95));
            for (int at = 0; at < sought; at++) what[at] = kind == 0 ? Drawn() : (char)(32 + Next(95));
            bool end = Next(2) == 1;
            if (kind != 0) for (int at = 0; at < Math.Min(length, sought); at++) { if (end) what[sought - 1 - at] = s[length - 1 - at]; else what[at] = s[at]; }
            if (kind == 2 && length > 0) s[Next(length)] = Drawn();
            if (kind == 3 && sought > 0) what[Next(sought)] = Drawn();
            if (kind == 4) for (int at = sought + 1; at < length; at++) s[end ? length - 1 - at : at] = Drawn();
            One(new string(s), new string(what), end);
        }
        // Long texts, which .NET compares several characters at a time: alike but for one
        // character, or for their lengths.
        for (int n = 0; n < 200_000; n++)
        {
            int length = 1 + Next(96);
            var s = new char[length];
            for (int at = 0; at < length; at++) s[at] = n % 4 == 0 ? Drawn() : (char)(32 + Next(95));
            var what = (char[])s.Clone();
            if (n % 3 != 0) what[Next(length)] = Drawn();
            Both(new string(s), new string(what, 0, n % 5 == 0 ? Next(length + 1) : length));
            Both(new string(what, n % 7 == 0 ? Next(length) : 0, 1), new string(s));
        }
        // The edges by name: what a culture's rules would answer otherwise is the second half.
        Named("", "", false, true); Named("", "", true, true); Named("Pad", "", false, true); Named("", "Pad", true, false);
        Named("PadA", "Pad", false, true); Named("pad", "Pad", false, false); Named("co-op", "co-", false, true); Named("it's", "'s", true, true);
        Named("Pad\n", "Pad", false, true); Named("\tPad", "Pad", true, true); Named("Pad\0", "Pad", false, true); Named("Sells for 2 \u2014 dear", "Sells for ", false, true);
        Named("\u00adPad", "Pad", false, false); Named("Pad", "Pad\u00ad", false, false); Named("Pad\u00ad", "Pad", true, false); Named("Pad", "Pad\0", false, false);
        Named("\0Pad", "Pad", false, false); Named("P\u00e1d", "Pa", false, false); Named("\u00e9", "e\u0301", false, false); Named("Pad\u200b", "Pad", false, true);
        Named("a\ud83d\ude00", "a", false, true); Named("\ud83d\ude00", "\ud83d", false, true); Named("cafe\u0301", "\u00e9", true, false); Named("Pad\u007f", "Pad\u007f", true, true);
        Console.WriteLine($"proof: {cases} cases, {asked} questions, {wrong} wrong, {said} named");
        return wrong == 0 ? 0 : 1;
    }
}
