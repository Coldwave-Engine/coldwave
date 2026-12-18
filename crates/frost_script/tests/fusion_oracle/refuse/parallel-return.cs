// Fusion refuses: line 12: a `return` inside a loop of a `Parallel` loop's body (end the inner loop with `break`, then `return`) is not in Fusion, the part of C# that runs with no .NET under it: `return;`
// A `return` in a `Parallel` loop's body ends that row; inside a loop of the body it would end only that loop.
using Coldwave;
[FusionCompile]
public static class Walls
{
    public static void Step(float dt, BodyColumns body)
    {
        Parallel.For(0, body.Rows, body, (i, b) =>
        {
            for (int k = 0; k < 3; k++)
                if (b.X[i] > k) return;
            b.X[i] = 0;
        });
    }
}
