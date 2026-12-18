// A `Table` as Fusion has it: what `Data.Get` and `Save.Get` give a step once Fusion compiles
// it, and what a step makes for `Save.Set` (`Fusion.Data.cs` turns each use of `Table` into a
// use of this one), as `FusedDictionary` is its dictionary. Under .NET a script's table is
// `Table` (`Table.cs`) and this class is never used.
//
// It is made from the same text the engine hands `Table.Read`, and gives what that table
// gives: every value under its path, the paths in ordinal order, a later entry of one path
// in place of an earlier. A number is read to the `double` .NET's `double.Parse` reads of
// the same text, to the bit (`Number`, below): the engine writes each as the shortest
// digits that read back to it. A table made with `new Table()` is changed with `Set` and
// `Remove`, its arrays always as long as its entries (what the world keeps of it is the same
// as of the `Table` .NET has), and written for the engine as `Table.Write` writes it.
//
// Nothing here stops the step: where .NET throws (a table that is null, a path that is
// null, a number .NET does not read), the walk stops on the script's own line.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// Values by their paths, read from the engine's text.
    [FusionCompile]
    public sealed class FusedTable
    {
        // Each entry's path, in ordinal order, its kind (0 a number, 1 true or false, 2 text)
        // and its value: a number (1 for true), or a text (empty for what is not one). The
        // arrays are as long as the entries: what the world keeps of a table in a static
        // field is these fields, and .NET's `Table` hands out the same (`Table.cs`, `Fused`).
        internal string[]? paths;
        internal int[]? kinds;
        internal double[]? numbers;
        internal string[]? texts;
        /// How many paths hold a value.
        public int Size;
        /// Whether the text had a number .NET's `double.Parse` throws for: `Data.Get` then throws.
        public bool Bad;
        /// How many times it was changed: a `foreach` over its `Paths` stops when it was
        /// changed meanwhile, where .NET's throws (every `Set` and `Remove` is a change to .NET,
        /// even of a path it has not).
        public int Version;

        /// The table of the engine's text: entries between U+001E, each a path, a kind and
        /// a value between U+001F (`src/csharp/tables.rs`), as `Table.Read` reads it.
        public static FusedTable Read(string text)
        {
            var table = new FusedTable();
            int entries = 1;
            for (int at = 0; at < text.Length; at++)
                if (text[at] == '\u001e') entries++;
            table.paths = new string[entries];
            table.kinds = new int[entries];
            table.numbers = new double[entries];
            table.texts = new string[entries];
            int from = 0;
            while (from <= text.Length)
            {
                int end = from;
                while (end < text.Length && text[end] != '\u001e') end++;
                // The path up to the first separator, the kind up to the second, the value after it.
                int first = from;
                while (first < end && text[first] != '\u001f') first++;
                int second = first + 1;
                while (second < end && text[second] != '\u001f') second++;
                if (second < end)
                {
                    string path = text.Substring(from, first - from);
                    bool number = second - first == 2 && text[first + 1] == 'n', truth = second - first == 2 && text[first + 1] == 'b';
                    double value = 0;
                    if (number)
                    {
                        value = Number(text, second + 1, end, out bool read);
                        if (!read) table.Bad = true;
                    }
                    else if (truth) value = end - second == 2 && text[second + 1] == '1' ? 1 : 0;
                    table.Put(path, number ? 0 : truth ? 1 : 2, value, number || truth ? "" : text.Substring(second + 1, end - second - 1));
                }
                from = end + 1;
            }
            if (table.Size < entries) table.Fit();
            return table;
        }

        // The arrays as long as the entries held: cut, after an entry cut short or a path given
        // twice, or one longer for a path set anew.
        void Fit()
        {
            string[] fewer = new string[Size], words = new string[Size];
            int[] sorts = new int[Size];
            double[] values = new double[Size];
            for (int at = 0; at < Size && paths != null && at < paths.Length; at++)
            {
                fewer[at] = paths![at];
                sorts[at] = kinds![at];
                values[at] = numbers![at];
                words[at] = texts![at];
            }
            paths = fewer;
            kinds = sorts;
            numbers = values;
            texts = words;
        }

        // Where a path is, or the complement of where it would go.
        int Find(string path)
        {
            int low = 0, high = Size - 1;
            while (low <= high)
            {
                int middle = low + (high - low) / 2;
                int order = string.CompareOrdinal(paths![middle], path);
                if (order == 0) return middle;
                if (order < 0) low = middle + 1;
                else high = middle - 1;
            }
            return ~low;
        }

        // An entry in its place among the paths; one of a path already there takes its place.
        void Put(string path, int kind, double number, string text)
        {
            int at = Find(path);
            if (at < 0)
            {
                at = ~at;
                for (int move = Size; move > at; move--)
                {
                    paths![move] = paths![move - 1];
                    kinds![move] = kinds![move - 1];
                    numbers![move] = numbers![move - 1];
                    texts![move] = texts![move - 1];
                }
                Size++;
            }
            paths![at] = path;
            kinds![at] = kind;
            numbers![at] = number;
            texts![at] = text;
        }

        /// `new Table()`: a table of no entries.
        public static FusedTable Made()
        {
            var table = new FusedTable();
            table.Fit();
            return table;
        }

        /// `Set`: a number, true or false (kind 1, 1 for true), or a text (kind 2; none is
        /// kept as none, which `GetString` passes over as .NET's does) at a path, in place of
        /// what it held. The arrays grow by the one entry a new path takes.
        public FusedTable Set(string path, int kind, double number, string text)
        {
            if (Find(path) < 0)
            {
                Size++;
                Fit();
                Size--;
            }
            Put(path, kind, number, text);
            Version++;
            return this;
        }

        /// `Remove`: a path's entry taken away, the arrays one shorter.
        public FusedTable Remove(string path)
        {
            Version++;
            int at = Find(path);
            if (at < 0) return this;
            for (int move = at; move < Size - 1; move++)
            {
                paths![move] = paths![move + 1];
                kinds![move] = kinds![move + 1];
                numbers![move] = numbers![move + 1];
                texts![move] = texts![move + 1];
            }
            Size--;
            Fit();
            return this;
        }

        /// The text `Save.Set` hands the engine, as `Table.Write` writes it: each entry's path,
        /// kind and value between U+001F, the entries between U+001E; a number as .NET writes
        /// it with `R`, which is how it writes one with nothing asked.
        public string Write()
        {
            var all = new System.Text.StringBuilder();
            for (int at = 0; at < Size; at++)
            {
                if (at > 0) all.Append('\u001e');
                all.Append(paths![at]).Append('\u001f').Append(kinds![at] == 0 ? 'n' : kinds[at] == 1 ? 'b' : 't').Append('\u001f');
                if (kinds[at] == 0) all.Append(numbers![at].ToString(System.Globalization.CultureInfo.InvariantCulture));
                else if (kinds[at] == 1) all.Append(numbers![at] != 0 ? '1' : '0');
                else all.Append(texts![at]);
            }
            return all.ToString();
        }

        /// The path at a place in the order, for `foreach` over `Paths`.
        public string PathAt(int at) => paths![at];

        /// Whether a path holds a value.
        public bool Has(string path) => Find(path) >= 0;

        /// The number at a path, or `otherwise` when it holds none.
        public double GetNumber(string path, double otherwise)
        {
            int at = Find(path);
            return at >= 0 && kinds![at] == 0 ? numbers![at] : otherwise;
        }

        /// The text at a path, or `otherwise`.
        public string GetString(string path, string otherwise)
        {
            int at = Find(path);
            return at >= 0 && kinds![at] == 2 && texts![at] != null ? texts![at] : otherwise;
        }

        /// True or false at a path, or `otherwise`.
        public bool GetBool(string path, bool otherwise)
        {
            int at = Find(path);
            return at >= 0 && kinds![at] == 1 ? numbers![at] != 0 : otherwise;
        }

        /// How many of a list's entries there are under a path, counted from 1 with no gap.
        public int Count(string path)
        {
            string under = path == "" ? "" : path + ".";
            int count = 0;
            while (true)
            {
                string next = under + (count + 1).ToString(System.Globalization.CultureInfo.InvariantCulture);
                string inside = next + ".";
                bool there = false;
                // The first path not before `next`: `next` itself, or the first of those under it.
                int at = Find(next);
                if (at >= 0) there = true;
                else
                    for (at = ~at; at < Size && !there; at++)
                    {
                        if (paths![at].StartsWith(inside, System.StringComparison.Ordinal)) there = true;
                        else if (!paths![at].StartsWith(next, System.StringComparison.Ordinal)) break;
                    }
                if (!there) return count;
                count++;
            }
        }

        // The `double` of the digits `text` has from `from` up to `to`, as `double.Parse`
        // reads them under the invariant culture: the nearest, an even last bit at a tie.
        // What the engine writes is read (`-`, digits, `.`, digits, `e`, `-`, digits, and
        // `NaN`); `read` is false for anything else, among it the engine's `inf`, which
        // `double.Parse` throws for.
        static double Number(string text, int from, int to, out bool read)
        {
            read = false;
            if (to - from == 3 && text[from] == 'N' && text[from + 1] == 'a' && text[from + 2] == 'N')
            {
                read = true;
                return double.NaN;
            }
            int at = from;
            bool below = at < to && text[at] == '-';
            if (below || (at < to && text[at] == '+')) at++;
            // The digits with no zeros before them: where the first and the last that is not
            // a zero are, how many there are up to that one, and how many follow the point.
            int digits = 0, start = -1, last = -1, kept = 0, seen = 0, places = 0;
            bool point = false;
            for (; at < to; at++)
            {
                char c = text[at];
                if (c == '.' && !point) { point = true; continue; }
                if (c < '0' || c > '9') break;
                seen++;
                if (point) places++;
                if (c == '0' && digits == 0) continue;
                if (digits == 0) start = at;
                digits++;
                if (c != '0') (last, kept) = (at, digits);
            }
            if (seen == 0) return 0;
            int exponent = 0;
            if (at < to && (text[at] == 'e' || text[at] == 'E'))
            {
                at++;
                bool under = at < to && text[at] == '-';
                if (under || (at < to && text[at] == '+')) at++;
                int some = 0;
                for (; at < to && text[at] >= '0' && text[at] <= '9'; at++, some++)
                    if (exponent < 100000) exponent = exponent * 10 + (text[at] - '0');
                if (some == 0) return 0;
                if (under) exponent = -exponent;
            }
            if (at != to) return 0;
            read = true;
            if (digits == 0) return below ? -0.0 : 0.0;
            // The digits up to the last that is not a zero are the number, times ten to
            // `scale`: down a place for each digit after the point, up one for each zero left out.
            int scale = exponent - places + (digits - kept);
            double value;
            if (kept <= 15 && scale >= -22 && scale <= 22)
            {
                // Both are whole numbers a `double` holds exactly: one operation, rounded once.
                long small = 0;
                for (int look = start; look <= last; look++)
                    if (text[look] != '.') small = small * 10 + (text[look] - '0');
                double ten = 1;
                for (int power = scale < 0 ? -scale : scale; power > 0; power--) ten *= 10;
                value = scale < 0 ? small / ten : small * ten;
            }
            else if (kept + scale > 310) value = double.PositiveInfinity;
            else if (kept + scale < -330) value = 0;
            else value = Exact(text, start, last, kept, scale);
            return below ? -value : value;
        }

        // The digits from `start` to `last` (`kept` of them) times ten to `scale`, rounded to
        // the nearest `double` in whole numbers of any size: the quotient of two of them to
        // 56 bits and whether anything was left, cut to the bits a `double` has there.
        static double Exact(string text, int start, int last, int kept, int scale)
        {
            int room = (kept + (scale < 0 ? -scale : scale)) / 9 + 8;
            uint[] top = new uint[room], bottom = new uint[room];
            int tops = 0, bottoms = 1;
            bottom[0] = 1;
            for (int look = start; look <= last; look++)
                if (text[look] != '.') tops = Times(top, tops, 10, (uint)(text[look] - '0'));
            for (int power = scale; power > 0; power--) tops = Times(top, tops, 10, 0);
            for (int power = scale; power < 0; power++) bottoms = Times(bottom, bottoms, 10, 0);
            // The quotient is made to have 55 or 56 bits.
            int shift = 55 - (Bits(top, tops) - Bits(bottom, bottoms));
            if (shift > 0) tops = Shift(top, tops, shift);
            else bottoms = Shift(bottom, bottoms, -shift);
            bottoms = Shift(bottom, bottoms, 56);
            ulong quotient = 0;
            for (int bit = 0; bit < 56; bit++)
            {
                bottoms = Halve(bottom, bottoms);
                quotient <<= 1;
                if (Against(top, tops, bottom, bottoms) >= 0)
                {
                    tops = Take(top, tops, bottom, bottoms);
                    quotient |= 1;
                }
            }
            bool left = tops != 0;
            // The value is `quotient` times two to `-shift`, and a little more when `left`.
            int width = (quotient >> 55) != 0 ? 56 : 55;
            int drop = width - 53, two = -shift;
            if (two + drop < -1074) drop = -1074 - two;
            if (drop >= 64) return 0;
            ulong mantissa = quotient >> drop, rest = quotient & ((1UL << drop) - 1), half = 1UL << (drop - 1);
            if (rest > half || (rest == half && (left || (mantissa & 1) == 1))) mantissa++;
            double value = (long)mantissa;
            for (int power = two + drop; power > 0; power -= 60) value *= 1L << (power < 60 ? power : 60);
            for (int power = -(two + drop); power > 0; power -= 60) value /= 1L << (power < 60 ? power : 60);
            return value;
        }

        // A whole number of 32-bit words, little end first, times `by` and `add` more: how many words it has then.
        static int Times(uint[] words, int count, uint by, uint add)
        {
            ulong carry = add;
            for (int at = 0; at < count; at++)
            {
                ulong made = (ulong)words[at] * by + carry;
                words[at] = (uint)made;
                carry = made >> 32;
            }
            if (carry != 0) words[count++] = (uint)carry;
            return count;
        }

        static int Bits(uint[] words, int count)
        {
            if (count == 0) return 0;
            int bits = (count - 1) * 32;
            for (uint high = words[count - 1]; high != 0; high >>= 1) bits++;
            return bits;
        }

        // Times two to `bits`.
        static int Shift(uint[] words, int count, int bits)
        {
            int whole = bits / 32, rest = bits % 32;
            for (int at = count + whole; at >= 0; at--)
            {
                ulong high = at - whole >= 0 && at - whole < count ? words[at - whole] : 0u;
                ulong low = at - whole - 1 >= 0 && at - whole - 1 < count ? words[at - whole - 1] : 0u;
                words[at] = rest == 0 ? (uint)high : (uint)((high << rest) | (low >> (32 - rest)));
            }
            count += whole + 1;
            while (count > 0 && words[count - 1] == 0) count--;
            return count;
        }

        // Half of an even number.
        static int Halve(uint[] words, int count)
        {
            for (int at = 0; at < count; at++)
                words[at] = (words[at] >> 1) | (at + 1 < count ? words[at + 1] << 31 : 0u);
            while (count > 0 && words[count - 1] == 0) count--;
            return count;
        }

        static int Against(uint[] a, int many, uint[] b, int others)
        {
            if (many != others) return many < others ? -1 : 1;
            for (int at = many - 1; at >= 0; at--)
                if (a[at] != b[at]) return a[at] < b[at] ? -1 : 1;
            return 0;
        }

        // `a` less `b`, which is not greater.
        static int Take(uint[] a, int many, uint[] b, int others)
        {
            long borrow = 0;
            for (int at = 0; at < many; at++)
            {
                long made = (long)a[at] - (at < others ? b[at] : 0u) - borrow;
                borrow = made < 0 ? 1 : 0;
                a[at] = (uint)made;
            }
            while (many > 0 && a[many - 1] == 0) many--;
            return many;
        }
    }
}
