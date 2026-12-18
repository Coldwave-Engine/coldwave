// .NET's side of `sound.cs`: each call as node's `heap.mjs` writes it, `stop` where .NET throws.
using System;
public static class RunAll
{
    static void Say(string call, Func<int> work)
    {
        try { Console.WriteLine($"{call} = {work()}"); }
        catch (Exception) { Console.WriteLine($"{call} stop"); }
    }

    public static int Main()
    {
        Say("same_bound,1", () => Same.Bound(1));
        Say("same_cased,1", () => Same.Cased(1));
        foreach (int n in new[] { 0, 1 }) Say($"same_boxed,{n}", () => Same.Boxed(n));
        Say("same_spaced,1", () => Same.Spaced(1));
        foreach (int n in new[] { 0, 1 }) Say($"same_noded,{n}", () => Same.Noded(n));
        for (int which = 0; which < 12; which++)
            foreach (int x in new[] { 255, 0, 16 }) Say($"same_bytes,{which},{x}", () => Same.Bytes(which, x));
        Say("same_named,1", () => Same.Named(1));
        foreach (int which in new[] { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14, 15, 16, 17 }) Say($"same_nulled,{which}", () => Same.Nulled(which));
        Say("same_structs,4", () => Same.Structs(4));
        foreach (int x in new[] { -1, 0, 1, 5 }) Say($"same_switched,{x}", () => Same.Switched(x));
        foreach (int x in new[] { -1, 0, 3, 4, 5 }) Say($"same_middle,{x}", () => Same.Middle(x));
        foreach (int k in new[] { 0, 1, 2 }) Say($"same_nans,{k}", () => Same.Nans(k));
        Say("same_above,1", () => Same.Above(1));
        Say("same_tried,1", () => Same.Tried(1));
        Say("same_fields,1", () => Same.Fields(1));
        Say("same_refs,1", () => Same.Refs(1));
        Say("same_outs,1", () => Same.Outs(1));
        Say("same_filled,3", () => Same.Filled(3));
        for (int which = 0; which < 5; which++) Say($"same_counted,{which}", () => Same.Counted(which));
        return 0;
    }
}
