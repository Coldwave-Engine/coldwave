// `StringBuilder` against .NET (docs/fusion-native.md, "The library"): each method gives a
// whole number made of the text built, or stops where .NET throws, on the line marked
// `// stop: NAME`. `RunBuilders.cs` is .NET's side. A builder is the trees' list of
// characters: made three ways, appended to with every kind of thing, chained, handed to a
// method, held in an object's field and in a static field, cleared, read by its length and
// its characters, and long enough that a text made anew at each `Append` would not fit.
using System;
using System.Collections.Generic;
using System.Text;

public sealed class Page
{
    public readonly StringBuilder Text = new StringBuilder();
    public int Lines;
    public void Line(string words)
    {
        Text.Append(Lines).Append(": ").Append(words).Append('\n');
        Lines++;
    }
}

public static class Builders
{
    static readonly StringBuilder kept = new StringBuilder("k");

    // What a text comes to: its length, then every character.
    static int Sum(string text)
    {
        int sum = text.Length;
        for (int i = 0; i < text.Length; i++) sum = sum * 31 + text[i];
        return sum;
    }

    // Every kind of thing a builder takes, each as .NET writes it.
    public static int Kinds(int n)
    {
        var b = new StringBuilder();
        b.Append("n=").Append(n).Append(' ').Append((long)n * 1000000007L).Append(';').Append((uint)n + 4000000000u);
        b.Append(n * 0.25f).Append('/').Append(n / 3.0).Append(n % 2 == 0).Append((ulong)n << 40);
        string none = n > 2 ? null : "s";
        b.Append(none).Append("");
        return Sum(b.ToString());
    }

    // Whole numbers at their edges, written straight into the builder, alone and as pieces.
    public static int Wholes(int n)
    {
        var b = new StringBuilder();
        b.Append(int.MinValue).Append(int.MaxValue).Append(-n).Append(n * 10 - 1).Append(n * 100).Append(n * 1000 + 999);
        b.Append(long.MinValue).Append(long.MaxValue).Append(-(long)n * 1000000000000L).Append(ulong.MaxValue);
        b.Append(10000000000000000000UL + (ulong)n).Append(9999999999999999999UL - (ulong)n).Append(uint.MaxValue).Append((uint)n).Append((byte)n);
        b.Append("joined " + (-n) + long.MinValue + ulong.MaxValue + (uint)n + '.');
        return Sum(b.ToString());
    }

    // Made with a size and from a string; what is appended after reads the text so far.
    public static int Made(int n)
    {
        var sized = new StringBuilder(n);
        var from = new StringBuilder("from ").Append(n).Append('!');
        for (int i = 0; i < n; i++) sized.Append(from.Length + sized.Length).Append(',');
        from.Append(sized.ToString()).Append(from.ToString().Length);
        return Sum(from.ToString()) + sized.Length;
    }

    static void Tag(StringBuilder to, string name, int value)
    {
        if (value != 0) to.Append(name).Append('=').Append(value).Append('\n');
    }

    // Handed to a method, which appends to the one builder.
    public static int Handed(int n)
    {
        var b = new StringBuilder(8);
        for (int i = 0; i < n; i++) Tag(b, i % 2 == 0 ? "even" : "odd", i % 3);
        return Sum(b.ToString()) * 7 + b.Length;
    }

    // In an object's field.
    public static int Paged(int n)
    {
        var page = new Page();
        for (int i = 0; i < n; i++) page.Line(i % 2 == 0 ? "left" : "right");
        return Sum(page.Text.ToString()) + page.Lines;
    }

    // A static field's builder goes on from call to call.
    public static int Kept(int n)
    {
        if (n < 0) kept.Clear();
        else kept.Append(n).Append('.');
        return Sum(kept.ToString());
    }

    // Its characters by their places, read and written, and cleared and used again.
    public static int Places(int n, int at)
    {
        var b = new StringBuilder("abcdef");
        for (int i = 0; i < n; i++) b.Append((char)('g' + i));
        char was = b[at]; // stop: place
        b[at] = (char)(was + 1);
        int sum = Sum(b.ToString()) + was;
        b.Clear().Append(sum).Append(b.Length);
        return Sum(b.ToString());
    }

    // A builder that is null: .NET throws at the call, after what is appended was worked out.
    public static int None(int n)
    {
        var b = new StringBuilder("x");
        StringBuilder none = n > 3 ? null : b;
        int worked = 0;
        if (n % 3 == 0) none.Append(Worked(ref worked)); // stop: none
        if (n % 3 == 1) worked = none.Length; // stop: none
        string text = none.ToString(); // stop: none
        return Sum(text) + worked + b.Length;
    }

    static string Worked(ref int worked)
    {
        worked += 100;
        return "w";
    }

    // Long: every `Append` made a new text once, a text of `n` lines taking the square of it.
    public static int Long(int n)
    {
        var b = new StringBuilder();
        for (int i = 0; i < n; i++) b.Append("line ").Append(i).Append('\n');
        string all = b.ToString();
        return Sum(all);
    }

    // Texts joined by `+` appended (each piece in its turn, in the order `+` works them
    // out), a piece that is none, a character, a number added before it is joined, a
    // builder made from a text that is none, and a builder that is null after its pieces.
    public static int Joined(int n)
    {
        string none = n > 2 ? null : "s";
        var b = new StringBuilder(none);
        int k = 1;
        for (int i = 0; i < n % 50; i++) b.Append("row " + i + ": hp " + (i * 7) + '/' + 100 + '\n');
        b.Append("a" + none + "b").Append(none + none).Append(1 + 2 + "x" + 1 + 2);
        b.Append(Counted(ref k, "p") + n + Counted(ref k, "q") + (char)('A' + n % 26));
        for (int i = 0; i < n / 50; i++) b.Append("line " + i + "\n");
        StringBuilder gone = n % 4 == 3 ? null : b;
        int worked = 0;
        gone.Append("w" + Worked(ref worked) + n); // stop: joined
        return Sum(b.ToString()) * 3 + k + worked;
    }

    static string Counted(ref int k, string what)
    {
        k = k * 10 + what.Length + 1;
        return what + k;
    }
}
