// .NET's side of `virt.cs`: each call as node's `heap.mjs` writes it, `stop` where .NET throws.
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
        foreach (int n in new[] { 0, 1, 5, 9 }) Say($"virt_areas,{n}", () => Virt.Areas(n));
        foreach (int n in new[] { 1, 6 }) Say($"virt_scores,{n},3", () => Virt.Scores(n, 3));
        for (int which = 0; which < 4; which++) Say($"virt_made,{which},2", () => Virt.Made(which, 2));
        Say("virt_codes,9", () => Virt.Codes(9));
        for (int which = 0; which < 4; which++) Say($"virt_tests,{which}", () => Virt.Tests(which));
        for (int which = 0; which < 4; which++) Say($"virt_switched,{which}", () => Virt.Switched(which));
        for (int which = 0; which < 4; which++) Say($"virt_cast,{which}", () => Virt.Cast(which));
        Say("virt_castnull,4", () => Virt.CastNull(4));
        Say("virt_nothing,5", () => Virt.Nothing(5));
        Say("virt_nothing,105", () => Virt.Nothing(105));
        foreach (int n in new[] { 4, 7 }) Say($"virt_counted,{n}", () => Virt.Counted(n));
        Say("virt_lone,8", () => Virt.Lone(8));
        foreach (int n in new[] { 2, 4, 6 }) Say($"virt_guarded,{n}", () => Virt.Guarded(n));
        foreach (int n in new[] { 1, 2, 3, 4 }) Say($"virt_weighed,{n}", () => Virt.Weighed(n));
        foreach (int n in new[] { 2, 3 }) Say($"virt_handed,{n}", () => Virt.Handed(n));
        return 0;
    }
}
