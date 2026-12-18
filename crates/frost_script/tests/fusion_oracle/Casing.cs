// Test only, run by hand: prints the four tables `src/fusion/text/Text.cs` changes a
// string's case by (`UpperRules`, `UpperPairs`, `LowerRules`, `LowerPairs`), made from what
// the .NET it runs on gives for `ToUpperInvariant` and `ToLowerInvariant` of every code
// point. Run with invariant globalization, as `walk.sh` writes its settings and as every
// game's C# runs, .NET takes these from its own table, so only another .NET may know
// letters this one does not: when `casing_is_dotnet_s_for_every_code_point` (ignored, run
// by hand) says so, compile this as `Walk.cs` is compiled (`walk.sh`), run it, and put its
// four lines in Text.cs.
//
// A rule is a run of code points that change by the same amount, every one or every other
// one: four code units (first, last, step, the amount as sixteen bits). A pair's rule is
// for two surrogates: the high one, the first and the last low one, and the amount.
using System;
using System.Collections.Generic;
using System.Text;

public static class Program
{
    static string Escaped(IEnumerable<int> units)
    {
        var text = new StringBuilder("\"");
        foreach (int unit in units) text.Append($"\\u{unit & 0xFFFF:x4}");
        return text.Append('"').ToString();
    }

    public static int Main()
    {
        foreach (bool upper in new[] { true, false })
        {
            var maps = new List<(int From, int To)>();
            for (int point = 0; point <= 0x10FFFF; point++)
            {
                if (point >= 0xD800 && point <= 0xDFFF) continue;
                string one = char.ConvertFromUtf32(point), other = upper ? one.ToUpperInvariant() : one.ToLowerInvariant();
                if (other.Length != one.Length) throw new Exception($"U+{point:X} changes its length");
                if (char.ConvertToUtf32(other, 0) != point) maps.Add((point, char.ConvertToUtf32(other, 0)));
            }
            var rules = new List<int>();
            var pairs = new List<int>();
            for (int at = 0; at < maps.Count;)
            {
                int amount = maps[at].To - maps[at].From, end = at;
                int step = at + 1 < maps.Count && maps[at + 1].To - maps[at + 1].From == amount && maps[at + 1].From - maps[at].From == 2 ? 2 : 1;
                while (end + 1 < maps.Count && maps[end + 1].To - maps[end + 1].From == amount && maps[end + 1].From - maps[end].From == step) end++;
                // ASCII is done before the table is looked at.
                if (maps[end].From < 0x80) { at = end + 1; continue; }
                if (maps[at].From < 0x10000)
                {
                    if (maps[end].To > 0xFFFF || maps[at].To > 0xFFFF) throw new Exception("a rule leaves the first plane");
                    rules.AddRange(new[] { maps[at].From, maps[end].From, step, amount });
                }
                else
                {
                    string first = char.ConvertFromUtf32(maps[at].From), last = char.ConvertFromUtf32(maps[end].From), to = char.ConvertFromUtf32(maps[at].To), toLast = char.ConvertFromUtf32(maps[end].To);
                    if (step != 1 || first[0] != last[0] || to[0] != first[0] || toLast[0] != first[0]) throw new Exception("a pair's rule is not of one high surrogate");
                    pairs.AddRange(new[] { first[0], first[1], last[1], amount });
                }
                at = end + 1;
            }
            string name = upper ? "Upper" : "Lower";
            Console.WriteLine($"    static string {name}Rules() => {Escaped(rules)};");
            Console.WriteLine($"    static string {name}Pairs() => {Escaped(pairs)};");
        }
        return 0;
    }
}
