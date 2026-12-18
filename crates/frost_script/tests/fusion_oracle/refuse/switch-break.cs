// Fusion refuses: line 15: a `continue` inside a `switch` a `break` leaves from inside one of its statements is not in Fusion, the part of C# that runs with no .NET under it: `continue;`
// Such a `switch` is one pass of a loop, which a `continue` would go round instead of the loop around it.
using Coldwave;
[State] public struct Game { public int Turns; }
[FusionCompile]
public static class Sim
{
    public static void Step(float dt, ref Game game, BodyColumns body)
    {
        for (int i = 0; i < 3; i++)
            switch (game.Turns)
            {
                case 1:
                    if (dt > 0) break;
                    continue;
                default:
                    game.Turns++;
                    break;
            }
    }
}
