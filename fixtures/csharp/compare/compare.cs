using Coldwave;

// Which of two texts is first, and by how much: `string.Compare(a, b)` and `a.CompareTo(b)`
// give a number whose sign C# fixes and whose size it does not. With invariant
// globalization, which .NET has on every route of the engine's, the number is how
// far apart the first two code units that differ are, or the difference of the lengths.
// Each step compares one text with every text, both ways, and folds each number into what
// is kept, so the world's checksum after every step holds every number so far: the same
// under `frost run`, compiled ahead of time for a desktop, in a browser's .NET and as
// Fusion's module in a page and as machine code (docs/fusion-native.md, "Text compared by
// culture").
[State] public struct Kept
{
    public int Steps;
    public int Hash;
    public int Least;
    public int Most;
    public int Last;
}

[FusionCompile]
public static class Compared
{
    public static void Step(float dt, ref Kept kept)
    {
        // None; nothing; one code unit, small and capital; a soft hyphen, which a culture
        // passes over; a hyphen and none; an accent composed and not; a pair of surrogates,
        // half of one and the last code unit; a zero; long texts alike but for their last
        // character or their lengths, which .NET compares several characters at a time.
        string?[] texts =
        {
            null, "", "a", "A", "b", "ab", "abc", "­", "­ab", "co-op", "coop", "co­op",
            "é", "é", "😀", "\uD83D", "￿", "\u0000", "Zoo", "zebra",
            "the long road east, past the wells and the dunes, to the market", "the long road east, past the wells and the dunes, to the marked",
            "the long road east, past the wells and the dunes, to the market!", "THE LONG ROAD EAST",
        };
        string? one = texts[kept.Steps % texts.Length];
        kept.Steps++;
        foreach (string? other in texts)
        {
            int compared = string.Compare(one, other);
            kept.Hash = kept.Hash * 31 + compared;
            if (one != null)
            {
                int to = one.CompareTo(other);
                kept.Hash = kept.Hash * 31 + to;
                compared += to;
            }
            if (compared < kept.Least) kept.Least = compared;
            if (compared > kept.Most) kept.Most = compared;
            kept.Last = compared;
        }
    }
}
