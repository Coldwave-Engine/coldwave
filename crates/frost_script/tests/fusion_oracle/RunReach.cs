// .NET's side of `reach.cs`: each call as node's `reach.mjs` writes it, `stop` where .NET
// throws. The engine's library for C# runs as it is, and asks a stand-in for the engine
// here, which writes down every call it is handed (its number, the script's line and its
// texts) in the order the library says they were asked, and answers text made of what it
// was asked: a thing's text field, an action's keys, an event's words. The questions the
// library asks for itself (what a component's number is) are not the script's and are left out.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Coldwave;

public static unsafe class RunAll
{
    static readonly List<(uint Order, string Said)> asked = new List<(uint, string)>();

    static string Quoted(string text)
    {
        var said = new System.Text.StringBuilder("\"");
        foreach (char unit in text) said.Append(unit is '"' or '\\' ? "\\" + unit : unit < 0x7f && unit >= 0x20 ? unit.ToString() : "\\u" + ((int)unit).ToString("x4"));
        return said.Append('"').ToString();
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
        if (op != Calls.Resolve) asked.Add(((uint)numbers[14], said));
        string? text = null;
        double first = numbers[0];
        switch (op)
        {
            // A thing's text field: as long as its name says for `Long`, else made of what was asked.
            case Calls.Get:
                text = given[0] == "Long" ? string.Concat(Enumerable.Range(0, int.Parse(given[1])).Select(at => (char)('a' + at % 26)))
                    : $"{given[0]}.{given[1]}:{first}é😀\"";
                break;
            // An action's keys by the player asked for: none, one, a few, more than the first room.
            case Calls.InputKeys:
                text = (int)first switch
                {
                    0 => "",
                    1 => "PadA",
                    2 => "Left\nSpace\nPadB",
                    3 => string.Join("\n", Enumerable.Range(0, 70).Select(at => "Key" + at.ToString("00"))),
                    _ => "Escape\n\nQ",
                };
                break;
            case Calls.Events:
                numbers[0] = given[0][given[0].Length - 1] - '0';
                break;
            // An event by its place: things, a kind from nothing to text, a number, and words, the
            // seventh's longer than the first room (asked again for the same event, not another).
            case Calls.Event:
                int which = (int)first;
                (numbers[0], numbers[1], numbers[2], numbers[3], numbers[4], numbers[5]) = (which + 1, 1, which + 2, which * 3, which % 4 - 1, which * 1.5);
                text = which % 4 == 3 ? "said " + given[0] + which + (which == 7 ? new string('-', 300) : "") : "not text";
                break;
            default:
                numbers[0] = op == Calls.Resolve ? 0 : units;
                numbers[1] = 1;
                break;
        }
        if (text == null) return 0;
        for (int at = 0; at < text.Length && at < room; at++) back[at] = text[at];
        return text.Length;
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
                    said += " " + Quoted(new string(at + 2, 0, length));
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
        foreach (int k in new[] { 0, 7 }) Say($"reach_read,{k}", () => Reach.Read(k));
        foreach (int units in new[] { 0, 1, 255, 256, 257, 300, 2000 }) Say($"reach_long,{units}", () => Reach.Long(units));
        foreach (int k in new[] { 1, 0 }) Say($"reach_nulled,{k}", () => Reach.Nulled(k));
        for (int k = 0; k < 5; k++) Say($"reach_keys,{k}", () => Reach.Keys(k));
        for (int k = 0; k < 5; k++) Say($"reach_onpad,{k}", () => Reach.OnPad(k));
        for (int k = 0; k < 5; k++) Say($"reach_chips,{k}", () => Reach.Chips(k));
        foreach (int k in new[] { 0, 1, 9 }) Say($"reach_heard,{k}", () => Reach.Heard(k));
        foreach (int k in new[] { 0, 3 }) Say($"reach_held,{k}", () => Reach.Held(k));
        for (int which = 0; which < 8; which++)
            for (int seed = 0; seed < 4; seed++) Say($"reach_written,{seed},{which}", () => Reach.Written(seed, which));
        for (int from = 0; from < 65536; from += 512) Say($"reach_cased,{from}", () => Reach.Cased(from));
        foreach (int k in new[] { 0, 3 }) Say($"reach_ends,{k}", () => Reach.Ends(k));
        for (int k = 0; k < 4; k++) Say($"reach_laid,{k}", () => Reach.Laid(k));
        foreach (int k in new[] { 0, 5 }) Say($"reach_sized,{k}", () => Reach.Sized(k));
        for (int which = 0; which < 10; which++)
            foreach (int k in new[] { 0, 1, 3, 5 }) Say($"reach_matched,{which},{k}", () => Reach.Matched(which, k));
        for (int k = 0; k < 3; k++) Say($"reach_joined,{k}", () => Reach.Joined(k));
        foreach (int k in new[] { 0, 4 }) Say($"reach_summed,{k}", () => Reach.Summed(k));
        foreach (int k in new[] { 2, 6 }) Say($"reach_cloned,{k}", () => Reach.Cloned(k));
        foreach (int k in new[] { 0, 1, 2, 5, 7, 8 }) Say($"reach_stepped,{k}", () => Reach.Stepped(k));
        foreach (int k in new[] { 0, 1, 2, 3, 5 }) Say($"reach_fromend,{k}", () => Reach.FromEnd(k));
        return 0;
    }
}
