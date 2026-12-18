// .NET's side of `collect.cs`: each call as node's `collect.mjs` writes it.
using System;
public static class RunAll
{
    static int turn;

    static void Say(string call, Func<int> work)
    {
        try { Console.WriteLine($"{call} = {work()}"); }
        catch (Exception) { Console.WriteLine($"{call} stop"); }
    }

    // The review's three methods, one after another `many` times, each answer folded in.
    static int Loop(int many)
    {
        int sum = 0;
        for (int i = 0; i < many; i++)
        {
            turn++;
            sum = unchecked(sum * 31 + Lk.Rename(turn));
            sum = unchecked(sum * 31 + Lk.Hud());
            sum = unchecked(sum * 31 + Lk.Mode());
        }
        return sum;
    }

    static void Rounds(int from, int to)
    {
        for (int round = from; round <= to; round++)
        {
            Say($"held_share,{round}", () => Held.Share(round));
            Say($"held_shared,{round}", () => Held.Shared(round));
            Say($"held_ring,{round}", () => Held.Ring(round));
            Say($"held_round,{round}", () => Held.Round(round));
            Say($"held_pairs,{round}", () => Held.Pairs(round));
            Say($"held_rows,{round}", () => Held.Rows(round));
            Say($"held_shelve,{round}", () => Held.Shelve(round));
            Say($"held_grow,{round}", () => Held.Grow(round));
            Say($"held_round,{round + 3}", () => Held.Round(round + 3));
            Say($"held_shared,{round + 1}", () => Held.Shared(round + 1));
            Say($"held_same,{round}", () => Held.Same(round));
        }
    }

    public static int Main()
    {
        Rounds(1, 24);
        Say("lk_loop,2000", () => Loop(2000));
        Rounds(25, 30);
        // A million calls of each, where the heap was full at call 32,792 of one.
        Say("lk_loop,1000000", () => Loop(1000000));
        Rounds(31, 40);
        return 0;
    }
}
