// .NET's side of `statics.cs`: each call as node's `statics.mjs` writes it, `stop` where .NET throws.
using System;
public static class RunAll
{
    static void Say(string call, Func<long> work)
    {
        try { Console.WriteLine($"{call} = {unchecked((ulong)work())}"); }
        catch (Exception) { Console.WriteLine($"{call} stop"); }
    }

    static void Say(string call, Func<int> work)
    {
        try { Console.WriteLine($"{call} = {work()}"); }
        catch (Exception) { Console.WriteLine($"{call} stop"); }
    }

    public static int Main()
    {
        for (int round = 1; round <= 3; round++)
        {
            Say($"statics_bump,{round}", () => Statics.Bump(round));
            Say("statics_sums", () => Statics.Sums());
            Say($"statics_wide,{round * 7}", () => Statics.Wide(round * 7));
            Say($"statics_letters,{round}", () => Statics.Letters(round));
            Say("statics_turn", () => Statics.Turn());
            Say("statics_turn", () => Statics.Turn());
            Say($"statics_moved,{round}", () => Statics.Moved(round));
            Say($"statics_over,{round - 1}", () => Statics.Over(round - 1));
            Say("statics_count", () => Statics.Count());
            Say("base_next", () => Base.Next());
            Say($"shelf_see,{round * 5}", () => Shelf.See(round * 5));
            Say($"shelf_see,{round + 8}", () => Shelf.See(round + 8));
            Say($"shelf_fill,{round}", () => Shelf.Fill(round));
            Say($"shelf_label,{round}", () => Shelf.Label(round));
            Say($"shelf_corners,{round}", () => Shelf.Corners(round));
            Say($"shelf_passing,{round + 2}", () => Shelf.Passing(round + 2));
            Say($"shelf_again,{round + 4}", () => Shelf.Again(round + 4));
        }
        Say("kb_put,4", () => Kb.Put(4));
        Say("kb_churn,64", () => Kb.Churn(64));
        Say("kb_read", () => Kb.Read());
        Say("kc_put,4", () => Kc.Put(4));
        Say("kb_churn,64", () => Kb.Churn(64));
        Say("kc_read", () => Kc.Read());
        Say("order_early", () => Order.Early());
        Say("order_first", () => Order.First());
        Say("order_built", () => Order.Built());
        Say("sized_measured", () => Sized.Measured());
        Say("sized_measured", () => Sized.Measured());
        return 0;
    }
}
