// What Fusion does with text, written in the C# Fusion compiles: the walk makes `text.ir`
// of this file (`--auto --engine`, its own forms only, named `frost.text.*`, `frost.big.*`
// and `frost.Big`), and the engine adds those trees to every module, where folding leaves
// out what no script calls. A script's `a + b`, `$"..."`, `x.ToString()`, `==` of strings,
// `Substring` and the rest are calls of these (`dotnet/Fusion.Text.cs`). Everything here
// gives what .NET 6 and later give under the invariant culture, to the character: numbers
// above all, which is where two routes drift. Held: `text.ir` to this file, and the text
// against .NET on a grid of a quarter of a million numbers (`fusion_oracle/text.cs`).
//
// Floats are written as .NET writes them: the shortest digits that read back as the same
// number (the free-format algorithm of Steele and White, as Burger and Dybvig give it, in
// whole numbers of any size), then .NET's layout; `F<n>` from the exact value cut at the
// last place, `0.00` from fifteen significant digits cut again. Our own code.
public sealed class Big
{
    // Little end first, 32 bits a word: enough for 2^1100 times ten.
    public readonly uint[] Words = new uint[48];
    public int Count;

    public void Set(ulong value)
    {
        System.Array.Clear(Words);
        Words[0] = (uint)value;
        Words[1] = (uint)(value >> 32);
        Count = Words[1] != 0 ? 2 : Words[0] != 0 ? 1 : 0;
    }

    public void Copy(Big from)
    {
        System.Array.Copy(from.Words, Words, Words.Length);
        Count = from.Count;
    }

    public void Shift(int bits)
    {
        int words = bits / 32, rest = bits % 32;
        for (int at = Count - 1 + words + 1; at >= 0; at--)
        {
            ulong high = at - words >= 0 && at - words < Count ? Words[at - words] : 0u;
            ulong low = at - words - 1 >= 0 && at - words - 1 < Count ? Words[at - words - 1] : 0u;
            Words[at] = rest == 0 ? (uint)high : (uint)((high << rest) | (low >> (32 - rest)));
        }
        Count += words + 1;
        Trim();
    }

    public void Times(uint by)
    {
        ulong carry = 0;
        for (int at = 0; at < Count; at++)
        {
            ulong made = (ulong)Words[at] * by + carry;
            Words[at] = (uint)made;
            carry = made >> 32;
        }
        if (carry != 0) Words[Count++] = (uint)carry;
    }

    public void TimesTen(int times)
    {
        for (int at = 0; at < times; at++) Times(10);
    }

    public void Add(Big other)
    {
        ulong carry = 0;
        int most = Count > other.Count ? Count : other.Count;
        for (int at = 0; at < most; at++)
        {
            ulong made = (ulong)Words[at] + other.Words[at] + carry;
            Words[at] = (uint)made;
            carry = made >> 32;
        }
        Count = most;
        if (carry != 0) Words[Count++] = (uint)carry;
    }

    // This less one not greater than it.
    public void Take(Big other)
    {
        long borrow = 0;
        for (int at = 0; at < Count; at++)
        {
            long made = (long)Words[at] - (at < other.Count ? other.Words[at] : 0u) - borrow;
            borrow = made < 0 ? 1 : 0;
            Words[at] = (uint)made;
        }
        Trim();
    }

    void Trim()
    {
        while (Count > 0 && Words[Count - 1] == 0) Count--;
    }

    // Below zero, zero or above as this is less than, as great as or greater than `other`.
    public int Against(Big other)
    {
        if (Count != other.Count) return Count < other.Count ? -1 : 1;
        for (int at = Count - 1; at >= 0; at--)
            if (Words[at] != other.Words[at]) return Words[at] < other.Words[at] ? -1 : 1;
        return 0;
    }

    // Against `other` of the sum of this and `more`.
    public int SumAgainst(Big more, Big other, Big spare)
    {
        spare.Copy(this);
        spare.Add(more);
        return spare.Against(other);
    }

    // The digit this holds of `of` (below ten), and what is left in this.
    public int Digit(Big of)
    {
        int digit = 0;
        while (Against(of) >= 0)
        {
            Take(of);
            digit++;
        }
        return digit;
    }
}

public static class FusionText
{
    public static string Concat(string a, string b)
    {
        int first = a == null ? 0 : a.Length, second = b == null ? 0 : b.Length;
        char[] all = new char[first + second];
        for (int at = 0; at < first; at++) all[at] = a![at];
        for (int at = 0; at < second; at++) all[first + at] = b![at];
        return new string(all, 0, first + second);
    }

    public static bool Same(string a, string b)
    {
        if (a == null || b == null) return a == null && b == null;
        if (a.Length != b.Length) return false;
        for (int at = 0; at < a.Length; at++)
            if (a[at] != b[at]) return false;
        return true;
    }

    public static string Part(string s, int start, int length)
    {
        if (start < 0 || length < 0 || start > s.Length - length) throw new System.ArgumentOutOfRangeException();
        char[] all = new char[length];
        for (int at = 0; at < length; at++) all[at] = s[start + at];
        return new string(all, 0, length);
    }

    public static string Rest(string s, int start) => Part(s, start, s.Length - start);

    public static int Find(string s, string what, int from)
    {
        if (what == null) throw new System.ArgumentNullException();
        for (int at = from; at + what.Length <= s.Length; at++)
        {
            bool here = true;
            for (int k = 0; k < what.Length && here; k++) here = s[at + k] == what[k];
            if (here) return at;
        }
        return -1;
    }

    public static int FindChar(string s, char what)
    {
        for (int at = 0; at < s.Length; at++)
            if (s[at] == what) return at;
        return -1;
    }

    public static bool Has(string s, string what) => Find(s, what, 0) >= 0;
    public static bool HasChar(string s, char what) => FindChar(s, what) >= 0;
    public static bool Starts(string s, string what) => what.Length <= s.Length && Find(Part(s, 0, what.Length), what, 0) == 0;
    public static bool Ends(string s, string what) => what.Length <= s.Length && Find(Part(s, s.Length - what.Length, what.Length), what, 0) == 0;
    public static bool Empty(string s) => s == null || s.Length == 0;

    public static string OfBool(bool value) => value ? "True" : "False";

    // A `StringBuilder` is a list of characters (`dotnet/Fusion.Builder.cs`), and what
    // it does with text is no function of this file's: the walk writes an `Append` of a
    // text as the trees' `list.addall`, which puts all of a text's code units at the
    // list's end at once (one `memory.copy`, the list grown as one add a unit would grow
    // it; `fusion/emit/append.rs`), and a text that is none as nothing; a text joined
    // by `+` (`Append("row " + i)`) as an `Append` of each piece in turn, so that no
    // joined text is made; and `ToString()` as `fromchars` of the list itself, which
    // copies its units once into the text (`fusion/emit/heap.rs`).
    //
    // Until 16 Dec 2026 these were two functions here: `Append`, a `list.add` a unit,
    // which looked at the list's room for each, and `OfList`, which made an array of
    // the list's length, copied the units into it one at a time (each read checked)
    // and then made the text of the array, a second copy. The text kernel spent 70,000
    // and 20,000 instructions a step in them where .NET spent 30,000 and none.
    // (These lines keep the lines of the functions below where they were.)

    public static string OfChar(char value)
    {
        char[] one = new char[1];
        one[0] = value;
        return new string(one, 0, 1);
    }

    // A whole number in decimal, at least `least` digits, with a minus below zero.
    static string Whole(ulong magnitude, bool below, int least)
    {
        char[] all = new char[21 + least];
        int at = all.Length;
        int written = 0;
        while (true)
        {
            all[--at] = (char)('0' + (int)(magnitude % 10));
            magnitude /= 10;
            written++;
            if (magnitude == 0) break;
        }
        while (written < least)
        {
            all[--at] = '0';
            written++;
        }
        if (below) all[--at] = '-';
        return new string(all, at, all.Length - at);
    }

    public static string OfInt(int value) => Whole(value < 0 ? (ulong)(-(long)value) : (ulong)value, value < 0, 1);
    public static string OfLong(long value) => Whole(value < 0 ? (ulong)(-(value + 1)) + 1 : (ulong)value, value < 0, 1);
    public static string OfUInt(uint value) => Whole(value, false, 1);
    public static string OfULong(ulong value) => Whole(value, false, 1);
    // `D<n>`.
    public static string OfIntDigits(int value, int least) => Whole(value < 0 ? (ulong)(-(long)value) : (ulong)value, value < 0, least);
    public static string OfLongDigits(long value, int least) => Whole(value < 0 ? (ulong)(-(value + 1)) + 1 : (ulong)value, value < 0, least);

    // `x<n>` and `X<n>` of the bits of a whole number of `width` bits.
    public static string Hex(ulong bits, int width, int least, bool capital)
    {
        if (width == 32) bits &= 0xFFFFFFFFUL;
        char[] all = new char[16 + least];
        int at = all.Length, written = 0;
        while (true)
        {
            int nibble = (int)(bits & 15);
            all[--at] = (char)(nibble < 10 ? '0' + nibble : (capital ? 'A' : 'a') + nibble - 10);
            bits >>= 4;
            written++;
            if (bits == 0) break;
        }
        while (written < least)
        {
            all[--at] = '0';
            written++;
        }
        return new string(all, at, all.Length - at);
    }

    // The shortest digits that read back as the float of `mantissa` times two to `exponent`
    // (a float of `bits` bits of mantissa, the least exponent `least`), into `digits`; how
    // many, and the place of the point (the value is 0.d1d2... times ten to it).
    static int Shortest(ulong mantissa, int exponent, int bits, int least, char[] digits, out int point)
    {
        Big r = new Big(), s = new Big(), up = new Big(), down = new Big(), spare = new Big();
        bool even = (mantissa & 1) == 0;
        ulong hidden = 1UL << (bits - 1);
        bool edge = mantissa == hidden && exponent > least;
        r.Set(mantissa);
        if (exponent >= 0)
        {
            r.Shift(exponent + (edge ? 2 : 1));
            s.Set(edge ? 4UL : 2UL);
            up.Set(1);
            up.Shift(exponent + (edge ? 1 : 0));
            down.Set(1);
            down.Shift(exponent);
        }
        else
        {
            r.Shift(edge ? 2 : 1);
            s.Set(1);
            s.Shift(-exponent + (edge ? 2 : 1));
            up.Set(edge ? 2UL : 1UL);
            down.Set(1);
        }
        // Ten to about the magnitude: from the highest bit, a little under log10(2) a bit.
        int high = exponent;
        for (ulong m = mantissa; m > 1; m >>= 1) high++;
        int k = high >= 0 ? (int)(((long)high * 78913) >> 18) : -(int)(((long)(-high) * 78913 + 262143) >> 18);
        if (k >= 0) s.TimesTen(k);
        else
        {
            r.TimesTen(-k);
            up.TimesTen(-k);
            down.TimesTen(-k);
        }
        // So that the first digit is not a zero, and the value is below one in that place.
        while (even ? r.SumAgainst(up, s, spare) >= 0 : r.SumAgainst(up, s, spare) > 0)
        {
            s.Times(10);
            k++;
        }
        int count = 0;
        while (true)
        {
            r.Times(10);
            up.Times(10);
            down.Times(10);
            int digit = r.Digit(s);
            bool low = even ? r.Against(down) <= 0 : r.Against(down) < 0;
            bool over = even ? r.SumAgainst(up, s, spare) >= 0 : r.SumAgainst(up, s, spare) > 0;
            if (!low && !over)
            {
                digits[count++] = (char)('0' + digit);
                continue;
            }
            if (low && over)
            {
                // Both are as near: the nearer of the two, an even digit at a tie.
                spare.Copy(r);
                spare.Times(2);
                int side = spare.Against(s);
                if (side > 0 || (side == 0 && digit % 2 == 1)) digit++;
            }
            else if (over) digit++;
            digits[count++] = (char)('0' + digit);
            break;
        }
        point = k;
        return count;
    }

    // .NET's "G" layout of the shortest digits and the place of the point: as a decimal
    // while the point is within `most` digits of the start (the digits that read back a
    // double, 17, or a float, 9) and no more than three zeros after it, else as a digit,
    // the rest, and `E+dd` or `E-dd`.
    static string General(bool below, char[] digits, int count, int point, int most)
    {
        char[] all = new char[count + 32];
        int at = 0;
        if (below) all[at++] = '-';
        if (point > most || point < -3)
        {
            all[at++] = digits[0];
            if (count > 1)
            {
                all[at++] = '.';
                for (int d = 1; d < count; d++) all[at++] = digits[d];
            }
            all[at++] = 'E';
            int power = point - 1;
            all[at++] = power < 0 ? '-' : '+';
            if (power < 0) power = -power;
            if (power >= 100) all[at++] = (char)('0' + power / 100);
            all[at++] = (char)('0' + power / 10 % 10);
            all[at++] = (char)('0' + power % 10);
            return new string(all, 0, at);
        }
        if (point <= 0)
        {
            all[at++] = '0';
            all[at++] = '.';
            for (int z = 0; z < -point; z++) all[at++] = '0';
            for (int d = 0; d < count; d++) all[at++] = digits[d];
            return new string(all, 0, at);
        }
        for (int d = 0; d < point; d++) all[at++] = d < count ? digits[d] : '0';
        if (count > point)
        {
            all[at++] = '.';
            for (int d = point; d < count; d++) all[at++] = digits[d];
        }
        return new string(all, 0, at);
    }

    public static string OfDouble(double value)
    {
        if (value != value) return "NaN";
        if (value == double.PositiveInfinity) return "Infinity";
        if (value == double.NegativeInfinity) return "-Infinity";
        long bits = System.BitConverter.DoubleToInt64Bits(value);
        bool below = bits < 0;
        if (value == 0) return below ? "-0" : "0";
        int stored = (int)((bits >> 52) & 0x7FF);
        ulong mantissa = (ulong)bits & 0xFFFFFFFFFFFFFUL;
        int exponent = stored == 0 ? -1074 : stored - 1075;
        if (stored != 0) mantissa |= 1UL << 52;
        char[] digits = new char[20];
        int count = Shortest(mantissa, exponent, 53, -1074, digits, out int point);
        return General(below, digits, count, point, 17);
    }

    public static string OfFloat(float value)
    {
        if (value != value) return "NaN";
        if (value == float.PositiveInfinity) return "Infinity";
        if (value == float.NegativeInfinity) return "-Infinity";
        int bits = System.BitConverter.SingleToInt32Bits(value);
        bool below = bits < 0;
        if (value == 0) return below ? "-0" : "0";
        int stored = (bits >> 23) & 0xFF;
        ulong mantissa = (ulong)(bits & 0x7FFFFF);
        int exponent = stored == 0 ? -149 : stored - 150;
        if (stored != 0) mantissa |= 1UL << 23;
        char[] digits = new char[12];
        int count = Shortest(mantissa, exponent, 24, -149, digits, out int point);
        return General(below, digits, count, point, 9);
    }

    // The exact digits of a double's magnitude, cut where `significant` digits are (when it
    // is above zero) or else `places` digits after the point, the last rounded to the
    // nearer, an even one at a tie, as .NET's own cut does. Into `digits`; how many, and the
    // place of the point (the value is 0.d1d2... times ten to it).
    static int Cut(ulong mantissa, int exponent, int significant, int places, char[] digits, out int point)
    {
        Big r = new Big(), s = new Big();
        r.Set(mantissa);
        s.Set(1);
        if (exponent >= 0) r.Shift(exponent);
        else s.Shift(-exponent);
        point = 0;
        if (mantissa == 0) return 0;
        // The place of the point: the least k with r < s times ten to k, and below one the
        // greatest k with r times ten to -k still below s.
        while (r.Against(s) >= 0)
        {
            s.Times(10);
            point++;
        }
        while (true)
        {
            r.Times(10);
            if (r.Against(s) >= 0) break;
            point--;
        }
        int wanted = significant > 0 ? significant : point + places;
        int count = 0;
        // The first digit is already one place up.
        for (; count < wanted; count++)
        {
            if (count > 0) r.Times(10);
            digits[count] = (char)('0' + r.Digit(s));
        }
        if (wanted < 0) return 0;
        if (wanted == 0)
        {
            // Nothing kept: the value is below one in the last place, and up only past a
            // half (a half itself goes to the even zero).
            int first = r.Digit(s);
            if (first > 5 || (first == 5 && r.Count > 0))
            {
                digits[0] = '1';
                point++;
                return 1;
            }
            return 0;
        }
        r.Times(2);
        int half = r.Against(s);
        if (half > 0 || (half == 0 && (digits[count - 1] - '0') % 2 == 1)) count = Up(digits, count, ref point);
        return count;
    }

    // One more in the last digit, carried.
    static int Up(char[] digits, int count, ref int point)
    {
        int at = count - 1;
        while (at >= 0 && digits[at] == '9') digits[at--] = '0';
        if (at >= 0)
        {
            digits[at]++;
            return count;
        }
        for (int d = count; d > 0; d--) digits[d] = digits[d - 1];
        digits[0] = '1';
        point++;
        return count + 1;
    }

    // `F<places>` (`custom` false) and `0.00`, `0.000`, ... (`custom` true) of a double. `F`
    // cuts the exact value at the last place; `0.00` first at fifteen significant digits
    // and then at the last place, a five or more up: as .NET does.
    public static string Fixed(double value, int places, bool custom)
    {
        if (value != value) return "NaN";
        if (value == double.PositiveInfinity) return "Infinity";
        if (value == double.NegativeInfinity) return "-Infinity";
        long bits = System.BitConverter.DoubleToInt64Bits(value);
        bool below = bits < 0;
        int stored = (int)((bits >> 52) & 0x7FF);
        ulong mantissa = (ulong)bits & 0xFFFFFFFFFFFFFUL;
        int exponent = stored == 0 ? -1074 : stored - 1075;
        if (stored != 0) mantissa |= 1UL << 52;
        char[] digits = new char[340 + places];
        int count = Cut(mantissa, exponent, custom ? 15 : 0, places, digits, out int point);
        if (custom && count > point + places)
        {
            // The fifteen digits cut again at the last place.
            int keep = point + places;
            bool up = keep >= 0 && digits[keep] >= '5';
            count = keep > 0 ? keep : 0;
            if (up)
            {
                if (count == 0)
                {
                    digits[0] = '1';
                    count = 1;
                    point++;
                }
                else count = Up(digits, count, ref point);
            }
        }
        int whole = point;
        char[] all = new char[(whole > 1 ? whole : 1) + places + 3];
        int at = 0;
        // A minus whatever is left, a zero too: as .NET writes `-0.00`.
        if (below) all[at++] = '-';
        if (whole <= 0) all[at++] = '0';
        for (int d = 0; d < whole; d++) all[at++] = d < count ? digits[d] : '0';
        if (places > 0)
        {
            all[at++] = '.';
            for (int d = 0; d < places; d++)
            {
                int from = whole + d;
                all[at++] = from >= 0 && from < count ? digits[from] : '0';
            }
        }
        return new string(all, 0, at);
    }

    // ---- What a string does beyond being joined, cut and searched: each as .NET does it
    // whatever the culture (`Split`, `Replace`, `Join` and `Trim` compare code units alone).
    // None of these stops the step: where .NET throws (a string that is null, nothing to
    // replace), the walk stops on the script's own line before the call.

    // `s.Split(by)` of a string: the parts between each place `by` is at, found from the
    // start and never overlapping; the whole string when `by` is null or empty.
    public static string[] Split(string s, string by)
    {
        if (by == null || by.Length == 0) return new[] { s };
        int count = 1;
        for (int at = Find(s, by, 0); at >= 0; at = Find(s, by, at + by.Length)) count++;
        string[] parts = new string[count];
        int start = 0, made = 0;
        for (int at = Find(s, by, 0); at >= 0; at = Find(s, by, at + by.Length))
        {
            parts[made] = Part(s, start, at - start);
            made++;
            start = at + by.Length;
        }
        parts[made] = Part(s, start, s.Length - start);
        return parts;
    }

    // What `char.IsWhiteSpace` says yes to: Unicode's spaces and its line and paragraph ends.
    static bool White(char c) => c == ' ' || (c >= '\t' && c <= '\r') || c == '\u0085' || c == '\u00a0' || c == '\u1680'
        || (c >= '\u2000' && c <= '\u200a') || c == '\u2028' || c == '\u2029' || c == '\u202f' || c == '\u205f' || c == '\u3000';

    // `Trim`, `TrimStart` (ends 1) and `TrimEnd` (ends 2), of white space or of one character.
    public static string Trim(string s, int ends, bool white, char only)
    {
        int start = 0, end = s.Length;
        if ((ends & 1) != 0)
            while (start < end && (white ? White(s[start]) : s[start] == only)) start++;
        if ((ends & 2) != 0)
            while (end > start && (white ? White(s[end - 1]) : s[end - 1] == only)) end--;
        return Part(s, start, end - start);
    }

    public static string ReplaceChar(string s, char from, char to)
    {
        char[] all = new char[s.Length];
        for (int at = 0; at < s.Length; at++) all[at] = s[at] == from ? to : s[at];
        return new string(all, 0, s.Length);
    }

    // `s.Replace(from, to)` of strings: each place `from` is at, found from the start and
    // never overlapping; `to` that is null is nothing. `from` is neither null nor empty.
    public static string Replace(string s, string from, string to)
    {
        int count = 0, put = to == null ? 0 : to.Length;
        for (int at = Find(s, from, 0); at >= 0; at = Find(s, from, at + from.Length)) count++;
        char[] all = new char[s.Length + count * (put - from.Length)];
        int start = 0, made = 0;
        for (int at = Find(s, from, 0); at >= 0; at = Find(s, from, at + from.Length))
        {
            for (int k = start; k < at; k++) all[made++] = s[k];
            for (int k = 0; k < put; k++) all[made++] = to![k];
            start = at + from.Length;
        }
        for (int k = start; k < s.Length; k++) all[made++] = s[k];
        return new string(all, 0, made);
    }

    // `string.Join(by, parts)` of an array and of a list: a part or a `by` that is null is nothing.
    public static string Join(string by, string[] parts)
    {
        int between = by == null ? 0 : by.Length, length = 0;
        for (int at = 0; at < parts.Length; at++) length += (parts[at] == null ? 0 : parts[at].Length) + (at > 0 ? between : 0);
        char[] all = new char[length];
        int made = 0;
        for (int at = 0; at < parts.Length; at++)
        {
            if (at > 0)
                for (int k = 0; k < between; k++) all[made++] = by![k];
            string part = parts[at];
            if (part != null)
                for (int k = 0; k < part.Length; k++) all[made++] = part[k];
        }
        return new string(all, 0, made);
    }

    public static string JoinList(string by, System.Collections.Generic.List<string> parts)
    {
        string[] all = new string[parts.Count];
        for (int at = 0; at < all.Length; at++) all[at] = parts[at];
        return Join(by, all);
    }

    // `string.CompareOrdinal(a, b)`: how far apart the first two code units that differ
    // are, or the lengths; none is before everything. .NET looks at the first two code
    // units of each before the lengths, and what is after a string's end is a zero.
    public static int Order(string a, string b)
    {
        if (a == null || b == null) return a == null ? (b == null ? 0 : -1) : 1;
        for (int at = 0; at < 2; at++)
        {
            int apart = (a.Length > at ? a[at] : 0) - (b.Length > at ? b[at] : 0);
            if (apart != 0) return apart;
        }
        int shared = a.Length < b.Length ? a.Length : b.Length;
        for (int at = 2; at < shared; at++)
            if (a[at] != b[at]) return a[at] - b[at];
        return a.Length - b.Length;
    }

    // `ToUpperInvariant` and `ToLowerInvariant`: each code point changed alone, by .NET's
    // own rules as the tables below have them (a pair of surrogates is one code point).
    public static string Upper(string s) => Cased(s, true);
    public static string Lower(string s) => Cased(s, false);

    static string Cased(string s, bool upper)
    {
        char[] all = new char[s.Length];
        string? rules = null, pairs = null;
        for (int at = 0; at < s.Length; at++)
        {
            char c = s[at];
            if (c < 0x80) all[at] = upper ? (c >= 'a' && c <= 'z' ? (char)(c - 32) : c) : (c >= 'A' && c <= 'Z' ? (char)(c + 32) : c);
            else if (c >= 0xD800 && c <= 0xDBFF && at + 1 < s.Length && s[at + 1] >= 0xDC00 && s[at + 1] <= 0xDFFF)
            {
                if (pairs == null) pairs = upper ? UpperPairs : LowerPairs;
                char low = s[at + 1];
                for (int rule = 0; rule < pairs.Length; rule += 4)
                    if (pairs[rule] == c && low >= pairs[rule + 1] && low <= pairs[rule + 2])
                    {
                        low = (char)((low + pairs[rule + 3]) & 0xFFFF);
                        break;
                    }
                all[at] = c;
                all[at + 1] = low;
                at++;
            }
            else
            {
                if (rules == null) rules = upper ? UpperRules : LowerRules;
                all[at] = c;
                // The rules are in the order of their first code points.
                for (int rule = 0; rule < rules.Length && c >= rules[rule]; rule += 4)
                    if (c <= rules[rule + 1] && (c - rules[rule]) % rules[rule + 2] == 0)
                    {
                        all[at] = (char)((c + rules[rule + 3]) & 0xFFFF);
                        break;
                    }
            }
        }
        return new string(all, 0, s.Length);
    }

    // .NET 11's own casing, ASCII left out: what it has with invariant globalization, as the
    // engine runs every game's C# on every route, and takes from no system's library
    // (`tests/fusion_oracle/Casing.cs` prints these). A rule is four code units: the first and
    // the last code point of a run, how far apart they are, and what is added to each (sixteen
    // bits). A pair's rule is the high surrogate, the first and the last low one, and what is added.
    const string UpperRules =
        "\u00b5\u00b5\u0001\u02e7\u00e0\u00f6\u0001\uffe0\u00f8\u00fe\u0001\uffe0\u00ff\u00ff\u0001\u0079" +
        "\u0101\u012f\u0002\uffff\u0133\u0137\u0002\uffff\u013a\u0148\u0002\uffff\u014b\u0177\u0002\uffff" +
        "\u017a\u017e\u0002\uffff\u0180\u0180\u0001\u00c3\u0183\u0185\u0002\uffff" +
        "\u0188\u0188\u0001\uffff\u018c\u018c\u0001\uffff\u0192\u0192\u0001\uffff\u0195\u0195\u0001\u0061" +
        "\u0199\u0199\u0001\uffff\u019a\u019a\u0001\u00a3\u019b\u019b\u0001\ua641\u019e\u019e\u0001\u0082" +
        "\u01a1\u01a5\u0002\uffff\u01a8\u01a8\u0001\uffff\u01ad\u01ad\u0001\uffff\u01b0\u01b0\u0001\uffff" +
        "\u01b4\u01b6\u0002\uffff\u01b9\u01b9\u0001\uffff\u01bd\u01bd\u0001\uffff\u01bf\u01bf\u0001\u0038" +
        "\u01c5\u01c5\u0001\uffff\u01c6\u01c6\u0001\ufffe\u01c8\u01c8\u0001\uffff\u01c9\u01c9\u0001\ufffe" +
        "\u01cb\u01cb\u0001\uffff\u01cc\u01cc\u0001\ufffe\u01ce\u01dc\u0002\uffff\u01dd\u01dd\u0001\uffb1" +
        "\u01df\u01ef\u0002\uffff\u01f2\u01f2\u0001\uffff\u01f3\u01f3\u0001\ufffe\u01f5\u01f5\u0001\uffff" +
        "\u01f9\u021f\u0002\uffff\u0223\u0233\u0002\uffff\u023c\u023c\u0001\uffff\u023f\u0240\u0001\u2a3f" +
        "\u0242\u0242\u0001\uffff\u0247\u024f\u0002\uffff\u0250\u0250\u0001\u2a1f\u0251\u0251\u0001\u2a1c" +
        "\u0252\u0252\u0001\u2a1e\u0253\u0253\u0001\uff2e\u0254\u0254\u0001\uff32\u0256\u0257\u0001\uff33" +
        "\u0259\u0259\u0001\uff36\u025b\u025b\u0001\uff35\u025c\u025c\u0001\ua54f\u0260\u0260\u0001\uff33" +
        "\u0261\u0261\u0001\ua54b\u0263\u0263\u0001\uff31\u0264\u0264\u0001\ua567\u0265\u0265\u0001\ua528" +
        "\u0266\u0266\u0001\ua544\u0268\u0268\u0001\uff2f\u0269\u0269\u0001\uff2d\u026a\u026a\u0001\ua544" +
        "\u026b\u026b\u0001\u29f7\u026c\u026c\u0001\ua541\u026f\u026f\u0001\uff2d\u0271\u0271\u0001\u29fd" +
        "\u0272\u0272\u0001\uff2b\u0275\u0275\u0001\uff2a\u027d\u027d\u0001\u29e7\u0280\u0280\u0001\uff26" +
        "\u0282\u0282\u0001\ua543\u0283\u0283\u0001\uff26\u0287\u0287\u0001\ua52a\u0288\u0288\u0001\uff26" +
        "\u0289\u0289\u0001\uffbb\u028a\u028b\u0001\uff27\u028c\u028c\u0001\uffb9\u0292\u0292\u0001\uff25" +
        "\u029d\u029d\u0001\ua515\u029e\u029e\u0001\ua512\u0345\u0345\u0001\u0054\u0371\u0373\u0002\uffff" +
        "\u0377\u0377\u0001\uffff\u037b\u037d\u0001\u0082\u03ac\u03ac\u0001\uffda\u03ad\u03af\u0001\uffdb" +
        "\u03b1\u03c1\u0001\uffe0\u03c2\u03c2\u0001\uffe1\u03c3\u03cb\u0001\uffe0\u03cc\u03cc\u0001\uffc0" +
        "\u03cd\u03ce\u0001\uffc1\u03d0\u03d0\u0001\uffc2\u03d1\u03d1\u0001\uffc7\u03d5\u03d5\u0001\uffd1" +
        "\u03d6\u03d6\u0001\uffca\u03d7\u03d7\u0001\ufff8\u03d9\u03ef\u0002\uffff\u03f0\u03f0\u0001\uffaa" +
        "\u03f1\u03f1\u0001\uffb0\u03f2\u03f2\u0001\u0007\u03f3\u03f3\u0001\uff8c\u03f5\u03f5\u0001\uffa0" +
        "\u03f8\u03f8\u0001\uffff\u03fb\u03fb\u0001\uffff\u0430\u044f\u0001\uffe0\u0450\u045f\u0001\uffb0" +
        "\u0461\u0481\u0002\uffff\u048b\u04bf\u0002\uffff\u04c2\u04ce\u0002\uffff\u04cf\u04cf\u0001\ufff1" +
        "\u04d1\u052f\u0002\uffff\u0561\u0586\u0001\uffd0\u10d0\u10fa\u0001\u0bc0\u10fd\u10ff\u0001\u0bc0" +
        "\u13f8\u13fd\u0001\ufff8\u1c80\u1c80\u0001\ue792\u1c81\u1c81\u0001\ue793\u1c82\u1c82\u0001\ue79c" +
        "\u1c83\u1c84\u0001\ue79e\u1c85\u1c85\u0001\ue79d\u1c86\u1c86\u0001\ue7a4\u1c87\u1c87\u0001\ue7db" +
        "\u1c88\u1c88\u0001\u89c2\u1c8a\u1c8a\u0001\uffff\u1d79\u1d79\u0001\u8a04\u1d7d\u1d7d\u0001\u0ee6" +
        "\u1d8e\u1d8e\u0001\u8a38\u1e01\u1e95\u0002\uffff\u1e9b\u1e9b\u0001\uffc5\u1ea1\u1eff\u0002\uffff" +
        "\u1f00\u1f07\u0001\u0008\u1f10\u1f15\u0001\u0008\u1f20\u1f27\u0001\u0008\u1f30\u1f37\u0001\u0008" +
        "\u1f40\u1f45\u0001\u0008\u1f51\u1f57\u0002\u0008\u1f60\u1f67\u0001\u0008\u1f70\u1f71\u0001\u004a" +
        "\u1f72\u1f75\u0001\u0056\u1f76\u1f77\u0001\u0064\u1f78\u1f79\u0001\u0080\u1f7a\u1f7b\u0001\u0070" +
        "\u1f7c\u1f7d\u0001\u007e\u1f80\u1f87\u0001\u0008\u1f90\u1f97\u0001\u0008\u1fa0\u1fa7\u0001\u0008" +
        "\u1fb0\u1fb1\u0001\u0008\u1fb3\u1fb3\u0001\u0009\u1fbe\u1fbe\u0001\ue3db\u1fc3\u1fc3\u0001\u0009" +
        "\u1fd0\u1fd1\u0001\u0008\u1fe0\u1fe1\u0001\u0008\u1fe5\u1fe5\u0001\u0007\u1ff3\u1ff3\u0001\u0009" +
        "\u214e\u214e\u0001\uffe4\u2170\u217f\u0001\ufff0\u2184\u2184\u0001\uffff\u24d0\u24e9\u0001\uffe6" +
        "\u2c30\u2c5f\u0001\uffd0\u2c61\u2c61\u0001\uffff\u2c65\u2c65\u0001\ud5d5\u2c66\u2c66\u0001\ud5d8" +
        "\u2c68\u2c6c\u0002\uffff\u2c73\u2c73\u0001\uffff\u2c76\u2c76\u0001\uffff\u2c81\u2ce3\u0002\uffff" +
        "\u2cec\u2cee\u0002\uffff\u2cf3\u2cf3\u0001\uffff\u2d00\u2d25\u0001\ue3a0\u2d27\u2d27\u0001\ue3a0" +
        "\u2d2d\u2d2d\u0001\ue3a0\ua641\ua66d\u0002\uffff\ua681\ua69b\u0002\uffff\ua723\ua72f\u0002\uffff" +
        "\ua733\ua76f\u0002\uffff\ua77a\ua77c\u0002\uffff\ua77f\ua787\u0002\uffff\ua78c\ua78c\u0001\uffff" +
        "\ua791\ua793\u0002\uffff\ua794\ua794\u0001\u0030\ua797\ua7a9\u0002\uffff\ua7b5\ua7c3\u0002\uffff" +
        "\ua7c8\ua7ca\u0002\uffff\ua7cd\ua7cd\u0001\uffff\ua7d1\ua7d1\u0001\uffff\ua7d7\ua7db\u0002\uffff\ua7f6\ua7f6\u0001\uffff\uab53\uab53\u0001\ufc60" +
        "\uab70\uabbf\u0001\u6830\uff41\uff5a\u0001\uffe0";
    const string UpperPairs =
        "\ud801\udc28\udc4f\uffd8\ud801\udcd8\udcfb\uffd8\ud801\udd97\udda1\uffd9\ud801\udda3\uddb1\uffd9" +
        "\ud801\uddb3\uddb9\uffd9\ud801\uddbb\uddbc\uffd9\ud803\udcc0\udcf2\uffc0\ud803\udd70\udd85\uffe0" +
        "\ud806\udcc0\udcdf\uffe0\ud81b\ude60\ude7f\uffe0\ud83a\udd22\udd43\uffde";
    const string LowerRules =
        "\u00c0\u00d6\u0001\u0020\u00d8\u00de\u0001\u0020\u0100\u012e\u0002\u0001\u0132\u0136\u0002\u0001" +
        "\u0139\u0147\u0002\u0001\u014a\u0176\u0002\u0001\u0178\u0178\u0001\uff87\u0179\u017d\u0002\u0001" +
        "\u0181\u0181\u0001\u00d2\u0182\u0184\u0002\u0001\u0186\u0186\u0001\u00ce\u0187\u0187\u0001\u0001" +
        "\u0189\u018a\u0001\u00cd\u018b\u018b\u0001\u0001\u018e\u018e\u0001\u004f\u018f\u018f\u0001\u00ca" +
        "\u0190\u0190\u0001\u00cb\u0191\u0191\u0001\u0001\u0193\u0193\u0001\u00cd\u0194\u0194\u0001\u00cf" +
        "\u0196\u0196\u0001\u00d3\u0197\u0197\u0001\u00d1\u0198\u0198\u0001\u0001\u019c\u019c\u0001\u00d3" +
        "\u019d\u019d\u0001\u00d5\u019f\u019f\u0001\u00d6\u01a0\u01a4\u0002\u0001\u01a6\u01a6\u0001\u00da" +
        "\u01a7\u01a7\u0001\u0001\u01a9\u01a9\u0001\u00da\u01ac\u01ac\u0001\u0001\u01ae\u01ae\u0001\u00da" +
        "\u01af\u01af\u0001\u0001\u01b1\u01b2\u0001\u00d9\u01b3\u01b5\u0002\u0001\u01b7\u01b7\u0001\u00db" +
        "\u01b8\u01b8\u0001\u0001\u01bc\u01bc\u0001\u0001\u01c4\u01c4\u0001\u0002\u01c5\u01c5\u0001\u0001" +
        "\u01c7\u01c7\u0001\u0002\u01c8\u01c8\u0001\u0001\u01ca\u01ca\u0001\u0002\u01cb\u01db\u0002\u0001" +
        "\u01de\u01ee\u0002\u0001\u01f1\u01f1\u0001\u0002\u01f2\u01f4\u0002\u0001\u01f6\u01f6\u0001\uff9f" +
        "\u01f7\u01f7\u0001\uffc8\u01f8\u021e\u0002\u0001\u0220\u0220\u0001\uff7e\u0222\u0232\u0002\u0001" +
        "\u023a\u023a\u0001\u2a2b\u023b\u023b\u0001\u0001\u023d\u023d\u0001\uff5d\u023e\u023e\u0001\u2a28" +
        "\u0241\u0241\u0001\u0001\u0243\u0243\u0001\uff3d\u0244\u0244\u0001\u0045\u0245\u0245\u0001\u0047" +
        "\u0246\u024e\u0002\u0001\u0370\u0372\u0002\u0001\u0376\u0376\u0001\u0001\u037f\u037f\u0001\u0074" +
        "\u0386\u0386\u0001\u0026\u0388\u038a\u0001\u0025\u038c\u038c\u0001\u0040\u038e\u038f\u0001\u003f" +
        "\u0391\u03a1\u0001\u0020\u03a3\u03ab\u0001\u0020\u03cf\u03cf\u0001\u0008\u03d8\u03ee\u0002\u0001" +
        "\u03f4\u03f4\u0001\uffc4\u03f7\u03f7\u0001\u0001\u03f9\u03f9\u0001\ufff9\u03fa\u03fa\u0001\u0001" +
        "\u03fd\u03ff\u0001\uff7e\u0400\u040f\u0001\u0050\u0410\u042f\u0001\u0020\u0460\u0480\u0002\u0001" +
        "\u048a\u04be\u0002\u0001\u04c0\u04c0\u0001\u000f\u04c1\u04cd\u0002\u0001\u04d0\u052e\u0002\u0001" +
        "\u0531\u0556\u0001\u0030\u10a0\u10c5\u0001\u1c60\u10c7\u10c7\u0001\u1c60\u10cd\u10cd\u0001\u1c60" +
        "\u13a0\u13ef\u0001\u97d0\u13f0\u13f5\u0001\u0008\u1c89\u1c89\u0001\u0001\u1c90\u1cba\u0001\uf440" +
        "\u1cbd\u1cbf\u0001\uf440\u1e00\u1e94\u0002\u0001\u1e9e\u1e9e\u0001\ue241\u1ea0\u1efe\u0002\u0001" +
        "\u1f08\u1f0f\u0001\ufff8\u1f18\u1f1d\u0001\ufff8\u1f28\u1f2f\u0001\ufff8\u1f38\u1f3f\u0001\ufff8" +
        "\u1f48\u1f4d\u0001\ufff8\u1f59\u1f5f\u0002\ufff8\u1f68\u1f6f\u0001\ufff8\u1f88\u1f8f\u0001\ufff8" +
        "\u1f98\u1f9f\u0001\ufff8\u1fa8\u1faf\u0001\ufff8\u1fb8\u1fb9\u0001\ufff8\u1fba\u1fbb\u0001\uffb6" +
        "\u1fbc\u1fbc\u0001\ufff7\u1fc8\u1fcb\u0001\uffaa\u1fcc\u1fcc\u0001\ufff7\u1fd8\u1fd9\u0001\ufff8" +
        "\u1fda\u1fdb\u0001\uff9c\u1fe8\u1fe9\u0001\ufff8\u1fea\u1feb\u0001\uff90\u1fec\u1fec\u0001\ufff9" +
        "\u1ff8\u1ff9\u0001\uff80\u1ffa\u1ffb\u0001\uff82\u1ffc\u1ffc\u0001\ufff7\u2126\u2126\u0001\ue2a3" +
        "\u212a\u212a\u0001\udf41\u212b\u212b\u0001\udfba\u2132\u2132\u0001\u001c\u2160\u216f\u0001\u0010" +
        "\u2183\u2183\u0001\u0001\u24b6\u24cf\u0001\u001a\u2c00\u2c2f\u0001\u0030\u2c60\u2c60\u0001\u0001" +
        "\u2c62\u2c62\u0001\ud609\u2c63\u2c63\u0001\uf11a\u2c64\u2c64\u0001\ud619\u2c67\u2c6b\u0002\u0001" +
        "\u2c6d\u2c6d\u0001\ud5e4\u2c6e\u2c6e\u0001\ud603\u2c6f\u2c6f\u0001\ud5e1\u2c70\u2c70\u0001\ud5e2" +
        "\u2c72\u2c72\u0001\u0001\u2c75\u2c75\u0001\u0001\u2c7e\u2c7f\u0001\ud5c1\u2c80\u2ce2\u0002\u0001" +
        "\u2ceb\u2ced\u0002\u0001\u2cf2\u2cf2\u0001\u0001\ua640\ua66c\u0002\u0001\ua680\ua69a\u0002\u0001" +
        "\ua722\ua72e\u0002\u0001\ua732\ua76e\u0002\u0001\ua779\ua77b\u0002\u0001\ua77d\ua77d\u0001\u75fc" +
        "\ua77e\ua786\u0002\u0001\ua78b\ua78b\u0001\u0001\ua78d\ua78d\u0001\u5ad8\ua790\ua792\u0002\u0001" +
        "\ua796\ua7a8\u0002\u0001\ua7aa\ua7aa\u0001\u5abc\ua7ab\ua7ab\u0001\u5ab1\ua7ac\ua7ac\u0001\u5ab5" +
        "\ua7ad\ua7ad\u0001\u5abf\ua7ae\ua7ae\u0001\u5abc\ua7b0\ua7b0\u0001\u5aee\ua7b1\ua7b1\u0001\u5ad6" +
        "\ua7b2\ua7b2\u0001\u5aeb\ua7b3\ua7b3\u0001\u03a0\ua7b4\ua7c2\u0002\u0001\ua7c4\ua7c4\u0001\uffd0" +
        "\ua7c5\ua7c5\u0001\u5abd\ua7c6\ua7c6\u0001\u75c8\ua7c7\ua7c9\u0002\u0001\ua7cb\ua7cb\u0001\u5a99" +
        "\ua7cc\ua7cc\u0001\u0001\ua7d0\ua7d0\u0001\u0001\ua7d6\ua7da\u0002\u0001\ua7dc\ua7dc\u0001\u59bf\ua7f5\ua7f5\u0001\u0001\uff21\uff3a\u0001\u0020";
    const string LowerPairs =
        "\ud801\udc00\udc27\u0028\ud801\udcb0\udcd3\u0028\ud801\udd70\udd7a\u0027\ud801\udd7c\udd8a\u0027" +
        "\ud801\udd8c\udd92\u0027\ud801\udd94\udd95\u0027\ud803\udc80\udcb2\u0040\ud803\udd50\udd65\u0020" +
        "\ud806\udca0\udcbf\u0020\ud81b\ude40\ude5f\u0020\ud83a\udd00\udd21\u0022";

    // `0.00` and its kin of a `float` (handed over as the `double` it is): .NET cuts a float
    // at seven significant digits before it cuts at the last place, where it cuts a double
    // at fifteen. A function of its own, and the last of this file, so that `Fixed` and
    // everything above are the trees they were, each statement on the line it had.
    public static string FixedSingle(double value, int places)
    {
        if (value != value) return "NaN";
        if (value == double.PositiveInfinity) return "Infinity";
        if (value == double.NegativeInfinity) return "-Infinity";
        long bits = System.BitConverter.DoubleToInt64Bits(value);
        bool below = bits < 0;
        int stored = (int)((bits >> 52) & 0x7FF);
        ulong mantissa = (ulong)bits & 0xFFFFFFFFFFFFFUL;
        int exponent = stored == 0 ? -1074 : stored - 1075;
        if (stored != 0) mantissa |= 1UL << 52;
        char[] digits = new char[340 + places];
        int count = Cut(mantissa, exponent, 7, places, digits, out int point);
        if (count > point + places)
        {
            // The seven digits cut again at the last place.
            int keep = point + places;
            bool up = keep >= 0 && digits[keep] >= '5';
            count = keep > 0 ? keep : 0;
            if (up)
            {
                if (count == 0)
                {
                    digits[0] = '1';
                    count = 1;
                    point++;
                }
                else count = Up(digits, count, ref point);
            }
        }
        int whole = point;
        char[] all = new char[(whole > 1 ? whole : 1) + places + 3];
        int at = 0;
        if (below) all[at++] = '-';
        if (whole <= 0) all[at++] = '0';
        for (int d = 0; d < whole; d++) all[at++] = d < count ? digits[d] : '0';
        if (places > 0)
        {
            all[at++] = '.';
            for (int d = 0; d < places; d++)
            {
                int from = whole + d;
                all[at++] = from >= 0 && from < count ? digits[from] : '0';
            }
        }
        return new string(all, 0, at);
    }

    // `s.LastIndexOf(what)` of a `char`: the last place it is at, or -1. Code units alone,
    // as .NET compares a `char`. After `FixedSingle`, as everything new is: what is above
    // stays the trees it was.
    public static int FindLastChar(string s, char what)
    {
        for (int at = s.Length - 1; at >= 0; at--)
            if (s[at] == what) return at;
        return -1;
    }

    // `s.LastIndexOf(what)` of a string: the last place it starts at, or -1, by code units,
    // as .NET finds it with no `StringComparison` (it runs with invariant globalization)
    // and with `Ordinal`. A text of no characters is found at the text's end.
    public static int FindLast(string s, string what)
    {
        if (what == null) throw new System.ArgumentNullException();
        for (int at = s.Length - what.Length; at >= 0; at--)
        {
            bool here = true;
            for (int k = 0; k < what.Length && here; k++) here = s[at + k] == what[k];
            if (here) return at;
        }
        return -1;
    }

    // `a.CompareTo(b)` and `string.Compare(a, b)`, .NET's very number where it has no
    // culture: how far apart the first two code units that differ are, or the lengths when
    // none do; none is before everything. `Order` above has the sign of it and is another
    // number (`string.CompareOrdinal` reads past a string's end). Held to .NET, as the
    // rest here that a culture could have a say in, by `tests/fusion_oracle/StartsProof.cs`.
    public static int Compare(string a, string b)
    {
        if (a == null || b == null) return a == null ? (b == null ? 0 : -1) : 1;
        int shared = a.Length < b.Length ? a.Length : b.Length;
        for (int at = 0; at < shared; at++)
            if (a[at] != b[at]) return a[at] - b[at];
        return a.Length - b.Length;
    }

    // `PadLeft` (`left`) and `PadRight`: as wide as asked, `with` before or after it; as it is
    // when it is as wide already. .NET throws for a width below zero.
    public static string Pad(string s, int width, char with, bool left)
    {
        if (width < 0) throw new System.ArgumentOutOfRangeException();
        if (width <= s.Length) return s;
        char[] all = new char[width];
        int start = left ? width - s.Length : 0;
        for (int at = 0; at < width; at++) all[at] = with;
        for (int at = 0; at < s.Length; at++) all[start + at] = s[at];
        return new string(all, 0, width);
    }

    // A whole number in decimal appended to a builder, the characters `Whole` writes (one
    // digit at least, a minus below zero), from the highest digit down: what `b.Append(n)`
    // and a piece `n` of `b.Append("x" + n)` do, with no text made for the number. The
    // digits of what is left are the trees' `list.addall`, which counts them, grows the
    // builder once and writes each where it goes.
    static void AppendWhole(System.Text.StringBuilder to, ulong magnitude, bool below)
    {
        if (below) to.Append('-');
        to.Append(magnitude);
    }

    public static void AppendInt(System.Text.StringBuilder to, int value) => AppendWhole(to, value < 0 ? (ulong)(-(long)value) : (ulong)value, value < 0);
    public static void AppendLong(System.Text.StringBuilder to, long value) => AppendWhole(to, value < 0 ? (ulong)(-(value + 1)) + 1 : (ulong)value, value < 0);
    public static void AppendUInt(System.Text.StringBuilder to, uint value) => AppendWhole(to, value, false);

    // A number written in full (`-1234.50`; a whole number has no point) laid out as a format
    // of `0`, `#` and `,` lays it out: at least `least` digits before the point (none for a
    // zero there when that is 0), the zeros it ends in left out down to `keep` places and
    // written up to them, and a comma between the thousands. Nothing at all, no sign either,
    // when no digit is; what is not a number, or is infinite, is the word it is.
    public static string Shaped(string text, int least, int keep, bool grouped)
    {
        int from = text[0] == '-' ? 1 : 0;
        if (text[from] > '9') return text;
        int point = from;
        while (point < text.Length && text[point] != '.') point++;
        int end = text.Length;
        while (end > point + 1 + keep && text[end - 1] == '0') end--;
        int places = end > point + 1 ? end - point - 1 : 0;
        int whole = point - from;
        if (least == 0 && whole == 1 && text[from] == '0') whole = 0;
        int before = whole > least ? whole : least, after = places > keep ? places : keep;
        if (before + after == 0) return "";
        char[] all = new char[from + before + (grouped ? before / 3 : 0) + 1 + after];
        int at = 0;
        if (from == 1) all[at++] = '-';
        for (int left = before; left > 0; left--)
        {
            all[at++] = left > whole ? '0' : text[point - left];
            if (grouped && left > 1 && left % 3 == 1) all[at++] = ',';
        }
        if (after > 0) all[at++] = '.';
        for (int d = 0; d < after; d++) all[at++] = d < places ? text[point + 1 + d] : '0';
        return new string(all, 0, at);
    }
}
