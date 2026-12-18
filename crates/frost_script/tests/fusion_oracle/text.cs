// Text against .NET on a grid: each method writes many numbers (and strings) as text and
// gives an FNV-1a hash of every character written, so that Fusion's module in node and
// .NET (`RunText.cs`) are held to each other character for character. The doubles are made
// by arithmetic that is exact on both sides: a mantissa times a power of two.
public static class Grid
{
    static ulong Mix(ulong hash, string text)
    {
        for (int at = 0; at < text.Length; at++) hash = (hash ^ text[at]) * 1099511628211UL;
        return (hash ^ 0xFFFF) * 1099511628211UL;
    }

    // A double from a draw: every exponent, subnormals and edges among them.
    static double Made(ulong draw)
    {
        int kind = (int)(draw % 16);
        ulong mantissa = (draw >> 4) & 0xFFFFFFFFFFFFFUL;
        int power = (int)((draw >> 56) % 2100) - 1075;
        double value = kind switch
        {
            0 => (double)(draw >> 20 & 0xFFFFF) / 1000.0,
            1 => (double)(long)(draw >> 34) / 100.0,
            2 => (double)(draw >> 40),
            3 => 0.5 + (double)(draw >> 50) * 0.125,
            _ => (double)(mantissa | 1UL << 52),
        };
        if (kind >= 4)
        {
            for (int at = 0; at < power; at++) value *= 2.0;
            for (int at = 0; at > power; at--) value *= 0.5;
        }
        return (draw >> 63) != 0 ? -value : value;
    }

    static ulong Step(ulong x)
    {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        return x;
    }

    // `kind` picks what is written of each of `count` doubles from the seed.
    public static ulong Doubles(int seed, int kind, int count)
    {
        ulong hash = 14695981039346656037UL, x = (ulong)seed * 0x9E3779B97F4A7C15UL + 1;
        for (int at = 0; at < count; at++)
        {
            x = Step(x);
            double value = Made(x);
            string text = kind switch
            {
                0 => value.ToString(),
                1 => ((float)value).ToString(),
                2 => value.ToString("F2"),
                3 => value.ToString("0.00"),
                4 => value.ToString("F0"),
                5 => ((float)value).ToString("F3"),
                6 => $"{value:F1}|{(float)value}|{value}",
                _ => value.ToString("0.0000"),
            };
            hash = Mix(hash, text);
        }
        return hash;
    }

    public static ulong Wholes(int seed, int count)
    {
        ulong hash = 14695981039346656037UL, x = (ulong)seed * 0x9E3779B97F4A7C15UL + 1;
        for (int at = 0; at < count; at++)
        {
            x = Step(x);
            int small = (int)x;
            long wide = (long)x;
            hash = Mix(hash, $"{small} {wide} {(uint)small} {x} {small.ToString("D5")} {wide.ToString("D12")} {small.ToString("x8")} {x.ToString("X")} {(small & 1) == 0} {(char)('a' + (int)(x % 26))}");
        }
        return hash;
    }

    // Strings themselves: joined, cut, searched, compared.
    public static ulong Strings(int seed, int count)
    {
        ulong hash = 14695981039346656037UL, x = (ulong)seed * 0x9E3779B97F4A7C15UL + 1;
        string kept = "koi";
        for (int at = 0; at < count; at++)
        {
            x = Step(x);
            string word = "w" + (int)(x % 1000) + "-" + kept;
            int cut = (int)(x % (ulong)word.Length);
            string part = word.Substring(cut);
            bool same = part == word.Substring(cut, word.Length - cut) && !(part != part);
            string said = $"{word}:{part}:{word.Contains("-k")}:{word.IndexOf('-')}:{word.StartsWith("w1", System.StringComparison.Ordinal)}:{part.EndsWith('i')}:{same}:{string.IsNullOrEmpty(part)}:{word.Length}:{word[0]}";
            hash = Mix(hash, said);
            kept = said.Length > 40 ? part : said;
            string named = (int)(x % 3) switch { 0 => "zero", 1 => "one", _ => "two" };
            hash = Mix(hash, named switch { "zero" => "0", "one" => "1", _ => named });
        }
        return hash;
    }
}
