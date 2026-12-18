using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Coldwave;

// What C# makes of text where no rule is named, each answer a field of `Said`: a game's
// world holds the same under `frost run`, exported to a desktop and in a browser,
// since .NET runs with invariant globalization on every one. The words are written as
// escapes so that no editor changes them: U+00AD is a soft hyphen, which a culture's rules
// pass over; U+0131 and U+0130 are the Turkish i's; U+017F is the long s.
public static class Main
{
    static Thing said;

    static void Say(string field, double value) => World.Set(said, "Said", field, value);
    static void Say(string field, bool value) => World.Set(said, "Said", field, value ? 1 : 0);
    static void Say(string field, string value) => World.Set(said, "Said", field, value);
    static double Sign(int order) => order < 0 ? -1 : order > 0 ? 1 : 0;

    static double Thrown(Action work)
    {
        try { work(); return 0; }
        catch (Exception) { return 1; }
    }

    public static void Step(float dt)
    {
        said = World.Find("said");
        // A part of each text is made as the game runs, so that no compiler answers for it:
        // `n` is "0", and `none` is no text at all.
        string n = ((int)(dt * 0)).ToString(), none = n.Substring(1), pad = "Pad" + n;

        // Where one text is in another.
        Say("starts", ("\u00AD" + pad).StartsWith(pad));
        Say("ends", (pad + "\u00AD").EndsWith(pad));
        Say("index", ("co\u00ADop" + n).IndexOf("oo"));
        Say("index_soft", ("coop" + n).IndexOf("\u00AD"));
        Say("last", ("co\u00ADop" + n).LastIndexOf("oo"));
        Say("contains", ("co\u00ADop" + n).Contains("oo"));
        Say("starts_accent", ("re\u0301sume" + n).StartsWith("r\u00E9"));

        // Which of two texts is first.
        Say("compare_to", Sign(("a" + n).CompareTo("B" + n)));
        Say("compare", Sign(string.Compare("\u00E9" + n, "f" + n)));
        Say("compare_case", Sign(string.Compare("a" + n, "A" + n)));
        Say("compare_ignoring", Sign(string.Compare("\u00E4" + n, "\u00C4" + n, true)));
        Say("compare_hyphen", Sign(string.Compare("co-op" + n, "coop" + n)));
        Say("equals_invariant", ("stra\u00DFe" + n).Equals("strasse" + n, StringComparison.InvariantCulture));
        Say("equals_ignoring", ("\u00C9COLE" + n).Equals("\u00E9cole" + n, StringComparison.InvariantCultureIgnoreCase));
        Say("ignoring_marks", Sign(string.Compare("e\u0301" + n, "e" + n, CultureInfo.InvariantCulture, CompareOptions.IgnoreNonSpace)));
        Say("comparer", Sign(Comparer<string>.Default.Compare("a" + n, "B" + n)));
        Say("culture_comparer", Sign(StringComparer.CurrentCulture.Compare("a" + n, "B" + n)));

        // A text's case.
        string mixed = "stra\u00DFe \u00E9\u00E0 \u01C6 \u017F \u0131 i \u03C2 \u00FF" + n;
        string capital = "\u0130 I \u03A3 \u00C9 \u01C4 \u1E9E \u0178" + n;
        Say("upper", mixed.ToUpper());
        Say("lower", capital.ToLower());
        Say("upper_invariant", mixed.ToUpperInvariant());
        Say("lower_invariant", capital.ToLowerInvariant());
        Say("dotless_upper", ("\u0131" + n).ToUpper()[0]);
        Say("dotted_lower", ("\u0130" + n).ToLower()[0]);
        Say("i_upper", ("i" + n).ToUpper()[0]);
        Say("capital_i_lower", ("I" + n).ToLower()[0]);
        Say("long_s_upper", char.ToUpper((char)(0x17F + none.Length)));
        Say("title", CultureInfo.InvariantCulture.TextInfo.ToTitleCase("hello w\u00F6rld \u01C6x" + n));
        Say("normalized_length", ("e\u0301" + n).Normalize().Length);

        // Words in their own order.
        string[] words = { "zebra", "\u00C4pfel", "apple", "Zoo", "\u00E9clair", "eclair", "\u00D6l", "co-op", "coop", "co\u00ADop", "r\u00E9sum\u00E9", "resume", "Resume" };
        var list = new List<string>(words);
        list.Sort();
        var ordinal = new List<string>(words);
        ordinal.Sort(string.CompareOrdinal);
        Say("sorted", string.Join(",", list));
        Say("sorted_as_ordinal", list.SequenceEqual(ordinal));
        string[] array = (string[])words.Clone();
        Array.Sort(array);
        Say("array_sorted", string.Join(",", array));
        Say("ordered", string.Join(",", words.OrderBy(word => word)));
        Say("set_first", new SortedSet<string>(words).Min ?? "");

        // A number and a date as text.
        double big = 1234567.891 + dt * 0;
        float tenth = 0.1f + dt * 0;
        Say("number", big.ToString());
        Say("single", tenth.ToString());
        Say("interpolated", $"{tenth}|{1.5f + dt * 0}|{-big}|{big * 1e15}|{float.MaxValue}|{tenth + 0.2f}|{12 + n.Length}");
        Say("grouped", big.ToString("N2"));
        Say("currency", big.ToString("C"));
        Say("percent", (0.5 + dt * 0).ToString("P0"));
        Say("money", (1.50m).ToString());
        Say("formatted", string.Format("{0:N1}|{1:E2}|{2:F3}", big, big, tenth));
        var day = new DateTime(2026, 12, 6, 13, 5, 9).AddDays(dt * 0);
        Say("date", day.ToString());
        Say("date_long", day.ToString("D"));
        Say("date_named", $"{day:MMMM dddd tt}|{day:g}|{day:d}");
        Say("span", TimeSpan.FromSeconds(3725.5 + dt * 0).ToString());

        // Text read as a number: a comma groups thousands and is no decimal point.
        Say("parsed_comma", float.Parse("1,5" + none));
        Say("parsed_point", float.Parse("1.5" + none));
        Say("tried_comma", double.TryParse("1,5" + none, out double tried) ? tried : -1);
        Say("whole_comma", Thrown(() => int.Parse("1,5" + none)));
        Say("converted", Convert.ToDouble("2,5" + none));
        Say("parsed_date", DateTime.Parse("12/06/2026" + none).Day);

        // A culture of one's own: there is none to be had.
        Say("culture_named", CultureInfo.CurrentCulture.Name.Length);
        Say("turkish", Thrown(() => Say("turkish_upper", ("i" + n).ToUpper(new CultureInfo("tr-TR")))));
    }
}
