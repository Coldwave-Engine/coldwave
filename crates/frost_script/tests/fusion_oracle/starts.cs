// Text where C# names no rule, against .NET (docs/fusion-native.md, "Text compared by
// culture"): `StartsWith`, `EndsWith`, `IndexOf` and `LastIndexOf` of a string with no
// `StringComparison`, `CompareTo`, `string.Compare`, `Sort()` of strings and a
// `SortedSet<string>` with no comparer. C# says by the culture's rules; the engine's .NET
// has no culture on any route (invariant globalization), so each is the code
// units' own answer, and Fusion gives it. Each method gives a whole number or stops, for a
// text that is null, on .NET's line. `RunStarts.cs` is .NET's side, run as the oracle's
// .NET is (`walk.sh`: invariant globalization); `flow.mjs` is node's.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Starts
{
    // What ran, a digit each, in the order it ran.
    static int trail;

    static void Note(int digit) { trail = trail * 10 + digit; }
    public static int Trail() { int was = trail; trail = 0; return was; }

    // Texts a game has (an action's key, a row's name, a line of an item's words), then
    // ones with characters a culture has rules for: a hyphen and an apostrophe, a line's
    // end and a tab, no text at all, a soft hyphen, a combining accent, a zero, a letter
    // with an accent, a pair of surrogates, a space of no width, the last of ASCII.
    static string Word(int which) => which switch
    {
        0 => "Pad", 1 => "PadA", 2 => "Mouse1", 3 => "", 4 => "track_drum", 5 => "The Road",
        6 => "ring_far", 7 => "pad", 8 => "co-op", 9 => "it's", 10 => "Pad\n", 11 => "\tPad",
        12 => null!, 13 => "­Pad", 14 => "Pad­", 15 => "Pád", 16 => "\0Pad",
        17 => "Pad\0", 18 => "café", 19 => "😀Pad", 20 => "Pad​",
        21 => "Pad\u007f", 22 => "_far", 23 => "track_", 24 => "The ", 25 => "a", 26 => "Sells for 12 — dear",
        27 => "Sells for ", 28 => "é", 29 => "é", 30 => "A", 31 => "d", 32 => "~",
        // The words of `fixtures/csharp/text`, which holds every route of .NET to one answer.
        33 => "co\u00ADop", 34 => "coop", 35 => "oo", 36 => "\u00AD", 37 => "re\u0301sume", 38 => "r\u00E9",
        39 => "B", 40 => "f", 41 => "Zoo", 42 => "\u00C4pfel", 43 => "r\u00E9sum\u00E9", 44 => "resume",
        45 => "Resume", 46 => "zebra", 47 => "\u00E9clair", 48 => "eclair", 49 => "\u00D6l",
        _ => "\u00E4",
    };

    // The same text made while the step runs, so that nothing of it is known beforehand.
    static string Made(int which)
    {
        string word = Word(which);
        return word == null ? null! : word + "";
    }

    public static int Began(int s, int what) => Made(s).StartsWith(Made(what)) ? 1 : 0;

    public static int Ended(int s, int what) => Made(s).EndsWith(Made(what)) ? 1 : 0;

    public static int Found(int s, int what) => Made(s).IndexOf(Made(what));

    public static int Last(int s, int what) => Made(s).LastIndexOf(Made(what));

    public static int LastNamed(int s, int what) => Made(s).LastIndexOf(Made(what), StringComparison.Ordinal);

    // .NET's very number, not only its sign.
    public static int Compared(int s, int what) => Made(s).CompareTo(Made(what));

    public static int Before(int s, int what) => string.Compare(Made(s), Made(what));

    // Every character of some texts and their lengths, in the order they are in.
    static int Sum(int sum, string word)
    {
        if (word == null) return sum * 31 + 7;
        sum = sum * 31 + word.Length;
        foreach (char c in word) sum = sum * 31 + c;
        return sum;
    }

    // Words in their own order: a list and an array sorted with nothing named, and a sorted
    // set made with none, one that is null among them.
    public static int Listed(int from, int count)
    {
        var words = new List<string>();
        for (int at = 0; at < count; at++) words.Add(Made((from + at * 7) % 51));
        words.Sort();
        int sum = 0;
        foreach (string word in words) sum = Sum(sum, word);
        return sum;
    }

    public static int Arrayed(int from, int count)
    {
        var words = new string[count];
        for (int at = 0; at < count; at++) words[at] = Made((from + at * 11) % 51);
        Array.Sort(words);
        int sum = 0;
        foreach (string word in words) sum = Sum(sum, word);
        return sum;
    }

    public static int Kept(int from, int count)
    {
        var words = new SortedSet<string>();
        int sum = 0;
        for (int at = 0; at < count; at++) sum = sum * 2 + (words.Add(Made((from + at * 5) % 51)) ? 1 : 0);
        foreach (string word in words) sum = Sum(sum, word);
        return sum * 4 + (words.Contains(Made(from)) ? 2 : 0) + (words.Contains(Made(from + 1)) ? 1 : 0) + words.Count * 8;
    }

    // As a game writes them: a row's name by what it starts with, a name without its
    // article, a picture's half by what it ends with, an action's key.
    public static int Sorted(int s)
    {
        string name = Made(s);
        if (name.StartsWith("track_")) return 1;
        if (name.StartsWith("The ")) return name.Substring(4).Length;
        return (name.EndsWith("_far") ? 0 : 128) + (name.StartsWith("Pad") && name.Length > 3 ? 7 : 0);
    }

    // What the call is on and what it is given are worked out, in that order, before
    // either is found to be null; a `finally` runs before the step stops.
    static string Noted(int which, int digit) { Note(digit); return Made(which); }

    public static int Ordered(int s, int what)
    {
        try
        {
            return Noted(s, 1).StartsWith(Noted(what, 2)) ? 1 : 0;
        }
        finally { Note(3); }
    }

    // One of the script's own exceptions is caught around it; the stop is not one.
    public static int Tried(int s, int what)
    {
        try
        {
            if (s == what) throw new Odd("the same");
            return Made(s).EndsWith(Made(what)) ? 1 : 0;
        }
        catch (Odd) { return -1; }
    }
}

public sealed class Odd : Exception { public Odd(string message) : base(message) { } }
