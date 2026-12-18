// .NET's side of `table.cs`: each call as node's `table.mjs` writes it; where .NET throws,
// `stop`, the line of `table.cs` the .NET host would name (the nearest of the script's
// frames) and its words for it. The engine's library for C# runs as it is, and asks a
// stand-in for the engine here, which answers `Data.Get` of a name with that file of
// `tables.txt`, as much of it as the call has room for and how long all of it is, refuses a
// name with no file there, and writes down every call it is handed.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Coldwave;

public static unsafe class RunAll
{
    static readonly List<(uint Order, string Said)> asked = new List<(uint, string)>();
    static readonly Dictionary<string, string> files = new Dictionary<string, string>();

    static string Quoted(string text)
    {
        var said = new System.Text.StringBuilder("\"");
        foreach (char unit in text) said.Append(unit is '"' or '\\' ? "\\" + unit : unit < 0x7f && unit >= 0x20 ? unit.ToString() : "\\u" + ((int)unit).ToString("x4"));
        return said.Append('"').ToString();
    }

    // A field of `tables.txt` as the characters it stands for.
    static string Plain(string field)
    {
        var plain = new System.Text.StringBuilder();
        for (int at = 0; at < field.Length; at++)
        {
            if (field[at] != '\\') { plain.Append(field[at]); continue; }
            char mark = field[++at];
            if (mark == 'u') { plain.Append((char)Convert.ToInt32(field.Substring(at + 1, 4), 16)); at += 4; }
            else if (mark != 'z') plain.Append(mark == 't' ? '\t' : mark == 'n' ? '\n' : mark);
        }
        return plain.ToString();
    }

    static void Read()
    {
        string name = "";
        var entries = new List<string>();
        foreach (string line in File.ReadAllLines("tables.txt").Append("== "))
        {
            if (line.StartsWith("#", StringComparison.Ordinal)) continue;
            if (!line.StartsWith("== ", StringComparison.Ordinal)) { entries.Add(string.Join("\u001f", line.Split('\t').Select(Plain))); continue; }
            if (name != "") files[name] = string.Join("\u001e", entries);
            name = line.Substring(3);
            entries.Clear();
        }
    }

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    static int Call(int op, double* numbers, char* texts, int* lengths, int many, char* back, int room, int line)
    {
        string said = $"{op}:{line}";
        var given = new List<string>();
        int units = 0;
        for (int at = 0; at < many; at++)
        {
            given.Add(new string(texts + units, 0, lengths[at]));
            said += " " + Quoted(given[at]);
            units += lengths[at];
        }
        if (op != Calls.Resolve && op != Calls.Why) asked.Add(((uint)numbers[14], said));
        string? text = null;
        if (op == Calls.Why) text = "the project has no such data file";
        else if (op == Calls.DataGet && !files.TryGetValue(given[0], out text)) return -1;
        if (text == null) return 0;
        for (int at = 0; at < text.Length && at < room; at++) back[at] = text[at];
        return text.Length;
    }

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    static int Written(void* data, int count, char* arena, int used) => 0;

    static void Say(string call, Func<int> work)
    {
        asked.Clear();
        Writes.Begin();
        try
        {
            int gave = work();
            Writes.End();
            Console.WriteLine($"{call} = {gave}{string.Concat(asked.OrderBy(one => one.Order).Select(one => " | " + one.Said))}");
        }
        catch (Exception e)
        {
            int line = 0;
            foreach (StackFrame frame in new StackTrace(e, true).GetFrames())
                if (frame.GetFileLineNumber() > 0 && Path.GetFileName(frame.GetFileName() ?? "") == "table.cs") { line = frame.GetFileLineNumber(); break; }
            Console.WriteLine($"{call} stop {line} {e.GetType().Name}: {e.Message}");
        }
        try { Writes.End(); } catch (Exception) { }
    }

    public static int Main()
    {
        EngineRoutines.Call = &Call;
        EngineRoutines.Writes = &Written;
        Read();
        for (int k = 0; k < 5; k++)
        {
            Say($"loads_has,{k}", () => Loads.Has(k));
            Say($"loads_number,{k}", () => Loads.Number(k));
            Say($"loads_text,{k}", () => Loads.Text(k));
            Say($"loads_truth,{k}", () => Loads.Truth(k));
            Say($"loads_counted,{k}", () => Loads.Counted(k));
            Say($"loads_named,{k}", () => Loads.Named(k));
        }
        for (int k = 0; k < 7; k++) Say($"loads_paths,{k}", () => Loads.Paths(k));
        for (int from = 0; from < 400; from += 40) Say($"loads_numbers,{from}", () => Loads.Numbers(from));
        foreach (int k in new[] { 6, 7, 8, 2, 9 }) Say($"loads_unread,{k}", () => Loads.Unread(k));
        for (int k = 0; k < 9; k++) Say($"loads_nulled,{k}", () => Loads.Nulled(k));
        foreach (int k in new[] { 1, 0 })
        {
            Say($"loads_ordered,{k}", () => Loads.Ordered(k));
            Say("loads_trail", () => Loads.Trail());
        }
        foreach (int k in new[] { 9, 2 }) Say($"loads_missing,{k}", () => Loads.Missing(k));
        // Loads that go well, that find a row wrong part way, a file with no rows and one
        // the project has not; after each, what the class was left keeping.
        Say("loads_kept,0", () => Loads.Kept(0));
        foreach (int k in new[] { 0, 4, 1, 0, 3, 9, 5, 2, 0 })
        {
            Say($"loads_loaded,{k}", () => Loads.Loaded(k));
            Say($"loads_kept,{k}", () => Loads.Kept(k));
        }
        foreach (int k in new[] { 4, 0, 3, 1, 9, 0 })
        {
            Say($"loads_tried,{k}", () => Loads.Tried(k));
            Say($"loads_kept,{k}", () => Loads.Kept(k));
        }
        for (int k = 0; k <= 12; k++) Say($"loads_sorted,{k}", () => Loads.Sorted(k));
        for (int k = 0; k < 5; k++) Say($"loads_stirred,{k}", () => Loads.Stirred(k));
        for (int k = 0; k < 3; k++) Say($"loads_unset,{k}", () => Loads.Unset(k));
        return 0;
    }
}
