// A game that reads its tables from data files as it starts, and again every 90 steps:
// `Data.Get` gives a file's values, the rows are its tables in the order of their names,
// and what is read of them is kept in static fields, which are in the world. Under .NET
// the table is the library's `Table`; under Fusion the same loader is compiled, over the
// same call of the engine (docs/fusion-native.md, "Data tables").
using System.Collections.Generic;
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
        if (!table.Has(Path(field))) throw new DataError($"{Where(field)} is missing (a number)");
        return table.GetNumber(Path(field), double.NaN) is double n && !double.IsNaN(n) ? n : throw new DataError($"{Where(field)} must be a number");
    }

    public double Num(string field, double otherwise) => table.Has(Path(field)) ? Num(field) : otherwise;

    public string Text(string field)
    {
        if (!table.Has(Path(field))) throw new DataError($"{Where(field)} is missing (a text)");
        string text = table.GetString(Path(field), "\u0001");
        return text != "\u0001" ? text : throw new DataError($"{Where(field)} must be a text in quotes");
    }

    public bool Flag(string field) => table.GetBool(Path(field));

    public double[] Nums(string field)
    {
        var all = new double[table.Count(Path(field))];
        for (int i = 0; i < all.Length; i++) all[i] = table.GetNumber(Path(field) + "." + (i + 1));
        return all;
    }

    public string[] Texts(string field)
    {
        var all = new string[table.Count(Path(field))];
        for (int i = 0; i < all.Length; i++) all[i] = table.GetString(Path(field) + "." + (i + 1));
        return all;
    }
}

[FusionCompile]
public static class Rows
{
    /// Every `[name]` table of a data file, in the order of their names.
    public static List<Row> Of(string file)
    {
        Table table = Data.Get(file);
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
public sealed class StallDef
{
    public string Name = "", Keeper = "";
    public double Price, Stock;
    public bool Open;
    public string[] Wares = new string[0];
    public double[] Gains = new double[0];
}

[FusionCompile]
public static class Market
{
    const string File = "data/stalls.toml";
    // What the loader fills: in the world, with every other static field.
    static readonly List<StallDef> stalls = new List<StallDef>();
    static readonly Dictionary<string, int> byName = new Dictionary<string, int>();
    static string motto = "";
    static double pace, tithe, weight;
    static int turns, loads, refused, empties, partly;
    static bool loaded, stale;
    // The rows as they were read, which hold the file's table between them, and a table
    // of the market's own file: kept as they are, and asked again in later steps.
    static readonly List<Row> rows = new List<Row>();
    static Table rules;

    static void Load(string file)
    {
        stalls.Clear();
        byName.Clear();
        rows.Clear();
        if (file == File) rules = Data.Get(file);
        foreach (Row row in Rows.Of(file))
        {
            rows.Add(row);
            if (row.Name == "rules")
            {
                pace = row.Num("pace");
                motto = row.Text("motto");
                tithe = row.Num("tithe", 0);
                weight = row.Num("weight", 1);
                if (row.Num("most") < 1) throw new DataError($"{row.Where("most")} must be 1 or more");
                continue;
            }
            var def = new StallDef { Name = row.Name, Keeper = row.Text("keeper"), Price = row.Num("price"), Stock = row.Num("stock"), Open = row.Flag("open") };
            def.Wares = row.Texts("wares");
            def.Gains = row.Nums("gains");
            byName[def.Name] = stalls.Count;
            stalls.Add(def);
        }
        loads++;
    }

    public static void Step(float dt, StallColumns stall)
    {
        turns++;
        if (!loaded || stale || turns % 90 == 0)
        {
            Load(File);
            loaded = true;
            stale = false;
        }
        // A file with a row that is wrong: the `DataError` is caught, and what was read of
        // the rows before it is what the market has for this one step.
        if (turns % 37 == 0)
        {
            try { Load("data/broken.toml"); }
            catch (DataError) { refused++; partly += stalls.Count; stale = true; }
        }
        if (turns % 53 == 0 && Rows.Of("data/empty.toml").Count == 0) empties++;
        for (int row = 0; row < stall.Rows; row++)
        {
            StallDef def = stalls[(row + turns / 30) % stalls.Count];
            double gain = def.Gains.Length > 0 ? def.Gains[turns % def.Gains.Length] : 1;
            stall.Price[row] = (float)(def.Price * (1 + gain * pace) + tithe * turns);
            stall.Stock[row] = (int)(def.Stock % 1000) + byName[def.Name] + (weight > 1e23 ? 1 : 0);
            // A row kept from the load answers from the table it holds.
            Row read = rows[(row + turns) % rows.Count];
            stall.Lean[row] += (float)(pace * dt) * (def.Open ? 1 : -1) + (float)(read.Num("stock", 0) * 1e-9);
            stall.Open[row] = def.Open;
        }
        // What was read as text goes into the world's text fields: its checksum holds it.
        StallDef shown = stalls[turns % stalls.Count];
        string ware = shown.Wares.Length > 0 ? shown.Wares[turns % shown.Wares.Length] : "nothing";
        World.Set(World.Find("stall_" + turns % 5), "Text", "text", $"{shown.Keeper}: {ware} at {shown.Price}");
        World.Set(World.Find("board"), "Text", "text", $"{motto} | {loads} loads, {refused} refused after {partly}, {empties} empty, {rules.Count("stall_salt.wares")} salts of {rules.GetString("stall_salt.keeper").Length}");
    }
}
