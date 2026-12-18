// Nested loops with a branch: each of the first rows looks at those after it and counts
// the ones nearby into its cell.
using Coldwave;
[FusionCompile]
public static class Nested
{
    public static void Step(float dt, BodyColumns body)
    {
        int some = body.Rows < 768 ? body.Rows : 768;
        for (int i = 0; i < some; i++)
        {
            float x = body.X[i], y = body.Y[i];
            int near = 0;
            for (int j = 0; j < some; j++)
            {
                float dx = body.X[j] - x, dy = body.Y[j] - y;
                if (dx * dx + dy * dy < 400f) near++;
            }
            body.Cell[i] = near;
        }
    }
}
