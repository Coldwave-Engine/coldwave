// A data file's table against .NET (docs/fusion-native.md, "Data tables"): `Data.Get` and
// what a `Table` answers, a loader shaped like a game's (rows of a file in the order of
// their names, each read into what static fields keep, a `DataError` thrown where a row is
// wrong), and a sorted set of strings. Each method gives one whole number, under .NET
// (`RunTable.cs`, the engine's own library for C# over a stand-in for the engine) and as
// Fusion's module in node (`table.mjs`, the same stand-in, which answers `Data.Get` with
// the files of `tables.txt`); where .NET throws, Fusion stops on the same line, with the
// same words when a `DataError` says them. What the class keeps goes on from call to call.
using System.Collections.Generic;
using System.Globalization;
using Coldwave;

public sealed class DataError : System.Exception
{
    public DataError(string message) : base(message) { }
}

/// One table of a data file: `[name]` and its fields.
[FusionCompile]
public readonly struct Row
{
    readonly Table table;
    public readonly string File, Name;

    public Row(Table table, string file, string name) { this.table = table; File = file; Name = name; }

    string Path(string field) => Name + "." + field;
    public string Where(string field) => $"{File}: [{Name}] {field}";

    public double Num(string field)
    {
        if (!table.Has(Path(field))) throw new DataError($"{Where(field)} is missing (a number)"); // stop: missing
        return table.GetNumber(Path(field), double.NaN) is double n && !double.IsNaN(n) ? n : throw new DataError($"{Where(field)} must be a number"); // stop: number
    }

    public double Num(string field, double otherwise) => table.Has(Path(field)) ? Num(field) : otherwise;

    public string Text(string field)
    {
        if (!table.Has(Path(field))) throw new DataError($"{Where(field)} is missing (a text)"); // stop: lacking
        string text = table.GetString(Path(field), "\u0001");
        return text != "\u0001" ? text : throw new DataError($"{Where(field)} must be a text in quotes"); // stop: text
    }

    public string Text(string field, string otherwise) => table.Has(Path(field)) ? Text(field) : otherwise;

    public bool Flag(string field) => table.GetBool(Path(field));

    /// A list of numbers; none when the field is absent.
    public double[] Nums(string field)
    {
        int count = table.Count(Path(field));
        var all = new double[count];
        for (int i = 0; i < count; i++) all[i] = table.GetNumber(Path(field) + "." + (i + 1));
        return all;
    }

    public string[] Texts(string field)
    {
        int count = table.Count(Path(field));
        var all = new string[count];
        for (int i = 0; i < count; i++) all[i] = table.GetString(Path(field) + "." + (i + 1));
        return all;
    }
}

[FusionCompile]
public static class Rows
{
    /// Every `[name]` table of a data file, in the order of their names.
    public static List<Row> Of(string file)
    {
        Table table = Data.Get(file); // stop: got
        var names = new SortedSet<string>(System.StringComparer.Ordinal);
        foreach (string path in table.Paths)
        {
            int dot = path.IndexOf('.');
            if (dot > 0) names.Add(path.Substring(0, dot));
        }
        var rows = new List<Row>();
        foreach (string name in names) rows.Add(new Row(table, file, name));
        return rows;
    }
}

[FusionCompile]
public sealed class Guard
{
    public string Name = "";
    public double Hp, Speed;
    public bool Brave;
    public string[] Tags = new string[0];
    public double[] Gains = new double[0];
}

[FusionCompile]
public static class Loads
{
    // What the loaders fill and the steps after them read.
    static readonly List<Guard> guards = new List<Guard>();
    static readonly Dictionary<string, int> byName = new Dictionary<string, int>();
    static string title = "none";
    static double most;
    static int loads;

    static int Hash(string s)
    {
        int sum = 17;
        foreach (char c in s) sum = sum * 31 + c;
        return sum;
    }

    // A number by its shortest digits: two that are written alike are the same number.
    static int Mix(int sum, double value) => sum * 31 + Hash(value.ToString(CultureInfo.InvariantCulture));

    static string File(int k) => k switch { 0 => "data/guards.toml", 1 => "data/odd.toml", 2 => "data/small.toml", 3 => "data/empty.toml", 4 => "data/gappy.toml", 5 => "data/numbers.toml", 6 => "data/nan.toml", 7 => "data/inf.toml", 8 => "data/neg.toml", _ => "data/none.toml" };

    static readonly string[] asked = { "a.x", "a", "a.y", "a.z", "a-b.x", "b.1.x", "b.1", "b.10.x", "list.3", "list.4", "", "cut", "cut short", "1", "3", "3.deep", "é.x", "😀.x", "￮.x", "z.kind", "z.sep", "z.flag", "z.flags", "z.none", "A.X", "guard_1.hp", "guard_2.name", "guard_3.tags.1", "strewn", "row_b.name" };

    // Which paths hold a value: a later entry of a path is the one, an entry cut short is none.
    public static int Has(int k)
    {
        Table t = Data.Get(File(k));
        int sum = 0;
        foreach (string path in asked) sum = sum * 2 + (t.Has(path) ? 1 : 0);
        return sum;
    }

    // The number at a path, or what was given: for none, for a text, for a truth.
    public static int Number(int k)
    {
        Table t = Data.Get(File(k));
        int sum = 0;
        foreach (string path in asked) sum = Mix(Mix(sum, t.GetNumber(path, -7.5)), t.GetNumber(path));
        return sum;
    }

    public static int Text(int k)
    {
        Table t = Data.Get(File(k));
        int sum = 0;
        foreach (string path in asked) sum = sum * 31 + Hash(t.GetString(path, "none")) + t.GetString(path).Length + (t.GetString(path, null) == null ? 1000 : 0);
        return sum;
    }

    public static int Truth(int k)
    {
        Table t = Data.Get(File(k));
        int sum = 0;
        foreach (string path in asked) sum = sum * 4 + (t.GetBool(path) ? 1 : 0) + (t.GetBool(path, true) ? 2 : 0);
        return sum;
    }

    // How many of a list there are from 1 with no gap: of the file itself, of a path, of none.
    public static int Counted(int k)
    {
        Table t = Data.Get(File(k));
        string none = null;
        return t.Count("") + 10 * t.Count("b") + 100 * t.Count("list") + 1000 * t.Count("a") + 10000 * t.Count("guard_1.tags") + 100000 * t.Count("guard_1.gains") + 1000000 * t.Count(none) + 10000000 * t.Count("b.1");
    }

    // The paths in their order, which is by code unit.
    public static int Paths(int k)
    {
        int sum = 0, count = 0;
        foreach (string path in Data.Get(File(k)).Paths)
        {
            sum = sum * 31 + Hash(path);
            count++;
        }
        return sum + count;
    }

    // Every number the engine writes is the number .NET reads of it.
    public static int Numbers(int from)
    {
        Table t = Data.Get(File(5));
        int sum = 0, at = 0;
        foreach (string path in t.Paths)
        {
            if (at >= from && at < from + 40) sum = Mix(sum, t.GetNumber(path, 1));
            at++;
        }
        return sum + at;
    }

    // What is not a number is one; below zero is told from zero.
    public static int Unread(int k)
    {
        Table t = Data.Get(File(k)); // stop: unread
        double x = t.GetNumber("a.x", 5), y = t.GetNumber("a.y", 5);
        return (double.IsNaN(x) ? 1 : 0) + (1 / y < 0 ? 2 : 0) + (y == 0 ? 4 : 0);
    }

    // Where .NET throws: no table, no path, no file's name.
    public static int Nulled(int k)
    {
        Table t = k == 0 ? null : Data.Get(File(2));
        string path = k == 1 || k == 2 || k == 3 || k == 4 ? null : "one.x";
        if (k == 2) return (int)t.GetNumber(path); // stop: nonumber
        if (k == 3) return t.GetString(path).Length; // stop: notext
        if (k == 4) return t.GetBool(path) ? 1 : 0; // stop: notruth
        if (k == 5) return t.Count(null) + 50;
        if (k == 6)
        {
            Table none = null;
            int count = 0;
            foreach (string each in none.Paths) count++; // stop: nopaths
            return count;
        }
        if (k == 7) return Data.Get(path == null ? "data/small.toml" : null).Has("x") ? 1 : 0; // stop: noname
        return t.Has(path) ? 1 : 0; // stop: nohas
    }

    // What a call is given is worked out before the table is found to be none.
    static int Noted(int digit) { loads = loads * 10 + digit; return digit; }
    public static int Ordered(int k)
    {
        Table t = k == 0 ? null : Data.Get(File(2));
        return (int)t.GetNumber("one.x", Noted(7)) + Noted(1); // stop: ordered
    }
    public static int Trail() { int was = loads; loads = 0; return was; }

    // A file the project has not is the engine's to refuse.
    public static int Missing(int k) => Data.Get(File(k)).Has("a.x") ? 1 : 0; // stop: refused

    // A loader: every row of a file in the order of the rows' names, into what is kept.
    static void Load(string file, bool named)
    {
        guards.Clear();
        byName.Clear();
        List<Row> rows = Rows.Of(file);
        if (rows.Count == 0) throw new DataError($"{file}: no rows"); // stop: norows
        foreach (Row row in rows)
        {
            if (row.Name == "rules")
            {
                most = row.Num("most");
                title = row.Text("title", "untitled");
                continue;
            }
            var guard = new Guard { Hp = row.Num("hp"), Speed = row.Num("speed", 1) };
            if (named) guard.Name = row.Text("name");
            guard.Brave = row.Flag("brave");
            guard.Tags = row.Texts("tags");
            guard.Gains = row.Nums("gains");
            if (guard.Hp > 1000 && named) guard.Name += " " + row.Text("title", "untitled");
            byName[row.Name] = guards.Count;
            guards.Add(guard);
        }
        if (most != 0 && guards.Count > most) throw new DataError($"{file}: {guards.Count} guards, and the road has room for {most}");
    }

    public static int Loaded(int k)
    {
        Load(File(k), k % 2 == 0);
        return guards.Count;
    }

    // A `DataError` thrown part way through a load, and caught: what was read before it stays.
    public static int Tried(int k)
    {
        try { Load(File(k), true); }
        catch (DataError) { return -1 - guards.Count; }
        return guards.Count;
    }

    // What the loaders left, read by a later call.
    public static int Kept(int k)
    {
        int sum = Hash(title) + guards.Count;
        sum = Mix(sum, most);
        foreach (Guard guard in guards)
        {
            sum = Mix(Mix(sum * 31 + Hash(guard.Name), guard.Hp), guard.Speed) + (guard.Brave ? 1 : 0);
            foreach (string tag in guard.Tags) sum = sum * 31 + Hash(tag);
            foreach (double gain in guard.Gains) sum = Mix(sum, gain);
        }
        foreach (var (name, at) in byName) sum = sum * 31 + Hash(name) + at;
        return sum + (byName.TryGetValue("guard_2", out int second) ? second * 1000 : -1);
    }

    // The names of a file's tables, each once, in ordinal order.
    public static int Named(int k)
    {
        int sum = 0;
        foreach (Row row in Rows.Of(File(k))) sum = sum * 31 + Hash(row.Name) + Hash(row.Where("x"));
        return sum;
    }

    static readonly string[] words = { "pear", "apple", "", "Pear", "apple", "éclair", "fig", "😀", "￮", "apple pie", "fig" };

    // A sorted set of strings: each once, a string that is none first, by code unit.
    public static int Sorted(int k)
    {
        var set = new SortedSet<string>(System.StringComparer.Ordinal);
        int added = 0;
        for (int i = 0; i < k && i < words.Length; i++) added = added * 2 + (set.Add(words[i]) ? 1 : 0);
        if (k > 11) added = added * 4 + (set.Add(null) ? 2 : 0) + (set.Add(null) ? 1 : 0);
        int sum = set.Count + (set.Contains("fig") ? 100 : 0) + (set.Contains(null) ? 200 : 0) + (set.Contains("figs") ? 400 : 0);
        foreach (string word in set) sum = sum * 31 + (word == null ? 7 : Hash(word));
        return sum + added;
    }

    // An `Add` while a `foreach` goes over it stops it, whether or not the item was there.
    public static int Stirred(int k)
    {
        var set = new SortedSet<string>(System.StringComparer.Ordinal) { "b", "a", "c" };
        int count = 0;
        foreach (string word in set) // stop: stirred
        {
            count++;
            if (k == 1 && word == "b") set.Add("a");
            if (k == 2 && word == "a") set.Add("z");
            if (k == 3 && word == "c") set.Add("c");
            if (k == 4) set.Contains("z");
        }
        return count + set.Count * 10;
    }

    // A set that is none.
    public static int Unset(int k)
    {
        SortedSet<string> set = k == 0 ? null : new SortedSet<string>(System.StringComparer.Ordinal);
        if (k == 2) set = null;
        if (k == 0) return set.Add("a") ? 1 : 0; // stop: noset
        if (k == 2) return set.Count; // stop: nocount
        return set.Contains("a") ? 1 : 0;
    }
}
