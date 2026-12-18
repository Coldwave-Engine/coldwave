// .NET's side of `more.cs`: each call as node's `more.mjs` writes it, `stop` where .NET
// throws. The engine's library for C# runs as it is, and asks a stand-in for the engine
// here, which writes down every call it is handed (its number, the script's line and its
// texts) in the order the library says they were asked, and answers how many characters
// the texts had together. The questions the library asks for itself (what a component's
// number is) are not the script's and are left out.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Coldwave;

public static unsafe class RunAll
{
    static readonly List<(uint Order, string Said)> asked = new List<(uint, string)>();

    static string Quoted(char* text, int length)
    {
        var said = new System.Text.StringBuilder("\"");
        for (int at = 0; at < length; at++) said.Append(text[at] is '"' or '\\' ? "\\" + text[at] : text[at] < 0x7f && text[at] >= 0x20 ? text[at].ToString() : "\\u" + ((int)text[at]).ToString("x4"));
        return said.Append('"').ToString();
    }

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    static int Call(int op, double* numbers, char* texts, int* lengths, int many, char* back, int room, int line)
    {
        string said = $"{op}:{line}";
        int units = 0;
        for (int at = 0; at < many; at++)
        {
            said += " " + Quoted(texts + units, lengths[at]);
            units += lengths[at];
        }
        // The numbers of a turn or of a ground asked for, and an answer made of them.
        int takes = op switch { Calls.QuatTurn or Calls.QuatLook => 3, Calls.QuatMul => 8, Calls.QuatSlerp => 9, Calls.QuatRotate => 7, Calls.GroundAt => 2, _ => 0 };
        double sum = 0;
        for (int at = 0; at < takes; at++)
        {
            said += " " + numbers[at].ToString(System.Globalization.CultureInfo.InvariantCulture);
            sum += numbers[at];
        }
        if (op != Calls.Resolve) asked.Add(((uint)numbers[14], said));
        if (op == Calls.GroundAt)
        {
            // No ground where x is not above zero; else a thing, a height, a normal and layers.
            bool found = numbers[0] > 0;
            double z = numbers[1];
            for (int at = 0; at < 11; at++) numbers[at] = !found ? 0 : at switch { 0 => 3, 1 => 1, 2 => sum, 3 => 0, 4 => 1, 5 => 0, 6 => Math.Min(4, z), _ => at - 6.5 };
        }
        else if (takes > 0) for (int at = 0; at < 4; at++) numbers[at] = sum * (at + 1) + op;
        else
        {
            numbers[0] = op == Calls.Resolve ? 0 : units;
            numbers[1] = 1;
        }
        return 0;
    }

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    static int Written(void* data, int count, char* arena, int used)
    {
        var records = (WriteRecord*)data;
        for (int n = 0; n < count; n++)
        {
            string said = $"{records[n].Op}:{records[n].Line}";
            if (records[n].Text != uint.MaxValue)
            {
                char* at = arena + records[n].Text;
                uint many = at[0] | (uint)at[1] << 16;
                at += 2;
                for (uint text = 0; text < many; text++)
                {
                    int length = (int)(at[0] | (uint)at[1] << 16);
                    said += " " + Quoted(at + 2, length);
                    at += 2 + length;
                }
            }
            asked.Add((records[n].Order, said));
        }
        return 0;
    }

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
        catch (Exception) { Console.WriteLine($"{call} stop"); }
        try { Writes.End(); } catch (Exception) { }
    }

    public static int Main()
    {
        EngineRoutines.Call = &Call;
        EngineRoutines.Writes = &Written;
        foreach (int k in new[] { 0, 3, -12 }) Say($"more_found,{k}", () => More.Found(k));
        for (int k = 0; k < 3; k++) Say($"more_kinds,{k}", () => More.Kinds(k));
        foreach (int k in new[] { 1, 7 }) Say($"more_printed,{k}", () => More.Printed(k));
        foreach (int k in new[] { 0, 2 }) Say($"more_written,{k}", () => More.Written(k));
        foreach (int k in new[] { 0, 5 }) Say($"more_spawned,{k}", () => More.Spawned(k));
        foreach (int k in new[] { 0, 9 }) Say($"more_sent,{k}", () => More.Sent(k));
        foreach (int k in new[] { 0, 1 }) Say($"more_heard,{k}", () => More.Heard(k));
        Say("more_ordered,1", () => More.Ordered(1));
        for (int which = 0; which < 7; which++) Say($"more_nulled,{which}", () => More.Nulled(which));
        for (int which = 0; which < 14; which++) Say($"more_looked,{which}", () => More.Looked(which));
        for (int which = 0; which < 13; which++)
            foreach (int k in new[] { 0, 2 }) Say($"more_reached,{which},{k}", () => More.Reached(which, k));
        for (int which = 0; which < 6; which++)
            foreach (int k in new[] { 0, 3 }) Say($"more_matched,{which},{k}", () => More.Matched(which, k));
        for (int which = 0; which < 8; which++) Say($"more_assigned,{which}", () => More.Assigned(which));
        for (int which = 0; which < 8; which++)
            foreach (int k in new[] { 0, 1, 2, 6 }) Say($"more_sought,{which},{k}", () => More.Sought(which, k));
        foreach (int k in new[] { 1, 5 }) Say($"more_thrown,{k}", () => More.Thrown(k));
        for (int k = 0; k < 3; k++) Say($"more_nans,{k}", () => More.Nans(k));
        foreach (int seed in new[] { 0, 1, 5 }) Say($"more_remains,{seed}", () => More.Remains(seed));
        foreach (int k in new[] { 0, 42 }) Say($"more_spelled,{k}", () => More.Spelled(k));
        foreach (int k in new[] { 1, 7 }) Say($"more_left,{k}", () => More.Left(k));
        foreach (int k in new[] { 0, 4 }) Say($"more_turned,{k}", () => More.Turned(k));
        foreach (int units in new[] { 8, 9, 383, 384 }) Say($"more_long,{units}", () => More.Long(units));
        for (int which = 0; which < 3; which++) Say($"more_tried,{which}", () => More.Tried(which));
        foreach (int units in new[] { 1, 384 }) Say($"more_longtried,{units}", () => More.LongTried(units));
        foreach (int k in new[] { 1, 9 }) Say($"more_put,{k}", () => More.Put(k));
        for (int k = 0; k < 4; k++) Say($"more_parts,{k}", () => More.Parts(k));
        return 0;
    }
}
