// .NET's side of `sound2.cs`: each call as node's `flow.mjs` writes it, `stop` where .NET throws.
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
        var by = new (string Name, Func<int, int> Method)[]
        {
            ("refs", Held.Refs), ("outs", Held.Outs), ("pairs", Held.Pairs), ("deeps", Held.Deeps), ("chained", Held.Chained), ("lasts", Held.Lasts),
            ("both2", Held.Both2), ("bumped", Held.Bumped), ("twiced", Held.Twiced), ("made", Held.Made), ("rowed", Held.Rowed), ("swapped", Held.Swapped),
            ("filled", Held.Filled), ("element", Held.Element), ("fielded", Held.Fielded), ("fresh", Held.Fresh), ("dropped", Held.Dropped),
            ("looped", Held.Looped), ("below", Held.Below), ("shared", Held.Shared), ("passed", Held.Passed), ("relayed", Held.Relayed), ("keyed", Held.Keyed),
            ("loose", Held.Loose), ("past", Held.Past),
        };
        foreach (var (name, method) in by)
            foreach (int k in new[] { 0, 1, 2, 9 }) Say($"held_{name},{k}", () => method(k));
        for (int which = 0; which < 26; which++) Say($"held_placed,{which}", () => Held.Placed(which));
        for (int which = 0; which < 12; which++) Say($"held_apart,{which}", () => Held.Apart(which));
        foreach (int which in new[] { 0, 1, 2, 10, 11, 12, 13 }) Say($"held_equal,{which}", () => Held.Equal(which));
        for (int which = 0; which < 9; which++) Say($"held_asked,{which}", () => Held.Asked(which));
        for (int which = 0; which < 3; which++) Say($"held_gone,{which}", () => Held.Gone(which));
        return 0;
    }
}
