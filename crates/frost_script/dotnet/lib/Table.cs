// A table of Luau's as a C# script holds one: what `Save.Get` and `Data.Get` give and what
// `Save.Set` keeps. It is flat: each value under its path, the keys on the way with a `.`
// between (`waves.1.count` is Luau's `level.waves[1].count`), so a table of tables is read
// and written whole. A number is a 64-bit float, as Luau's.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    using System.Collections.Generic;
    using System.Globalization;
    using System.Text;

    /// Values by their paths.
    public sealed class Table
    {
        readonly SortedDictionary<string, object> values = new(System.StringComparer.Ordinal);

        // What the world keeps of a table a static field of a `[FusionCompile]` class holds
        // is the engine's own table of the same values (`FusedTable.cs`), which is what the
        // table is under Fusion: made once for a table, and anew after the table is changed;
        // and the table one such is, the same one each time it is asked for.
        FusedTable? fused;
        // How many times it was changed, which the engine's table keeps too.
        int version;
        static readonly System.Runtime.CompilerServices.ConditionalWeakTable<FusedTable, Table> tables = new();

        internal static FusedTable? Fused(Table? table)
        {
            if (table == null) return null;
            if (table.fused != null) return table.fused;
            int count = table.values.Count, at = 0;
            var made = new FusedTable { paths = new string[count], kinds = new int[count], numbers = new double[count], texts = new string[count], Size = count, Version = table.version };
            foreach (var (path, value) in table.values)
            {
                made.paths[at] = path;
                made.kinds[at] = value is double ? 0 : value is bool ? 1 : 2;
                made.numbers[at] = value is double number ? number : value is true ? 1 : 0;
                made.texts[at++] = value is double or bool ? "" : (string)value;
            }
            tables.AddOrUpdate(made, table);
            return table.fused = made;
        }

        internal static Table? Of(FusedTable? fused)
        {
            if (fused == null) return null;
            if (!tables.TryGetValue(fused, out Table? table)) tables.Add(fused, table = new Table());
            table.values.Clear();
            for (int at = 0; at < fused.Size; at++)
                table.values[fused.paths![at]] = fused.kinds![at] == 0 ? fused.numbers![at] : fused.kinds[at] == 1 ? fused.numbers![at] != 0 : (object)fused.texts![at];
            table.fused = fused;
            table.version = fused.Version;
            return table;
        }

        /// Every path that holds a value, in order.
        public IEnumerable<string> Paths => values.Keys;

        /// Whether a path holds a value.
        public bool Has(string path) => values.ContainsKey(path);

        /// The number at a path, or `otherwise` when it holds none.
        public double GetNumber(string path, double otherwise = 0) => values.TryGetValue(path, out object? found) && found is double number ? number : otherwise;
        /// The text at a path, or `otherwise`.
        public string GetString(string path, string otherwise = "") => values.TryGetValue(path, out object? found) && found is string text ? text : otherwise;
        /// True or false at a path, or `otherwise`.
        public bool GetBool(string path, bool otherwise = false) => values.TryGetValue(path, out object? found) && found is bool on ? on : otherwise;

        /// `GetNumber`'s name before: it still works, and says the new one (W0314).
        [System.Obsolete("W0314: Table.Number is now Table.GetNumber")]
        public double Number(string path, double otherwise = 0, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0) { Calls.Said("Table.Number", "Table.GetNumber", line); return GetNumber(path, otherwise); }

        /// `GetString`'s name before (W0314).
        [System.Obsolete("W0314: Table.Text is now Table.GetString")]
        public string Text(string path, string otherwise = "", [System.Runtime.CompilerServices.CallerLineNumber] int line = 0) { Calls.Said("Table.Text", "Table.GetString", line); return GetString(path, otherwise); }

        /// `GetBool`'s name before (W0314).
        [System.Obsolete("W0314: Table.Truth is now Table.GetBool")]
        public bool Truth(string path, bool otherwise = false, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0) { Calls.Said("Table.Truth", "Table.GetBool", line); return GetBool(path, otherwise); }


        /// How many of a list's entries there are under a path, counted from 1 with no gap:
        /// `Count("waves")` for `waves.1`, `waves.2` and so on; `Count("")` for the top.
        public int Count(string path)
        {
            string under = path == "" ? "" : path + ".";
            int count = 0;
            while (true)
            {
                string next = under + (count + 1).ToString(CultureInfo.InvariantCulture);
                bool there = false;
                foreach (string key in values.Keys)
                    if (key == next || key.StartsWith(next + ".", System.StringComparison.Ordinal)) { there = true; break; }
                if (!there) return count;
                count++;
            }
        }

        /// Writes a number at a path: `new Table().Set("best", 120)`.
        public Table Set(string path, double value) { values[path] = value; fused = null; version++; return this; }

        /// Writes text at a path.
        public Table Set(string path, string value) { values[path] = value; fused = null; version++; return this; }

        /// Writes true or false at a path.
        public Table Set(string path, bool value) { values[path] = value; fused = null; version++; return this; }

        /// Takes a path's value away.
        public Table Remove(string path) { values.Remove(path); fused = null; version++; return this; }

        internal string Write()
        {
            var text = new StringBuilder();
            foreach (var (path, value) in values)
            {
                if (text.Length > 0) text.Append('\u001e');
                string kind = value is double ? "n" : value is bool ? "b" : "t";
                string written = value is double number ? number.ToString("R", CultureInfo.InvariantCulture) : value is bool on ? (on ? "1" : "0") : (string)value;
                text.Append(path).Append('\u001f').Append(kind).Append('\u001f').Append(written);
            }
            return text.ToString();
        }

        internal static Table Read(string text)
        {
            var table = new Table();
            foreach (string entry in text.Split('\u001e'))
            {
                string[] parts = entry.Split('\u001f', 3);
                if (parts.Length < 3) continue;
                if (parts[1] == "n") table.values[parts[0]] = double.Parse(parts[2], CultureInfo.InvariantCulture);
                else if (parts[1] == "b") table.values[parts[0]] = parts[2] == "1";
                else table.values[parts[0]] = parts[2];
            }
            return table;
        }
    }
}
