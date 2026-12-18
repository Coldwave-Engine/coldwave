// A system on a dictionary: how many rows stand in each square of the field, counted
// anew every step, and each row told how crowded its square is.
using System.Collections.Generic;
using Coldwave;
[State] public struct Crowd { public int Most; }
[FusionCompile]
public static class Squares
{
    public static void Step(float dt, ref Crowd crowd, BodyColumns body)
    {
        var squares = new Dictionary<int, int>();
        int some = body.Rows < 20000 ? body.Rows : 20000;
        for (int i = 0; i < some; i++)
        {
            int key = (int)(body.X[i] * 0.125f) * 64 + (int)(body.Y[i] * 0.125f);
            squares.TryGetValue(key, out int had);
            squares[key] = had + 1;
        }
        int most = 0;
        for (int i = 0; i < some; i++)
        {
            int key = (int)(body.X[i] * 0.125f) * 64 + (int)(body.Y[i] * 0.125f);
            int here = squares[key];
            if (here > most) most = here;
        }
        crowd.Most = most;
    }
}
