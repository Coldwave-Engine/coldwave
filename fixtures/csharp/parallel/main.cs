using System;
using Coldwave;

[State]
public struct Kept
{
    public int Steps;
    public float Total;
}

[FusionCompile]
public static class Main
{
    static float Swing(float x, float v)
    {
        for (int k = 0; k < 16; k++) x = (float)Math.Sqrt(x * x + 1f) * 0.5f + v * 0.001f;
        return x;
    }

    public static void Step(float dt, ref Kept state, BodyColumns body)
    {
        // Each row works out its own heat and speed from its own row and a neighbour's place.
        Parallel.For(0, body.Rows, body, (i, b) =>
        {
            float swung = Swing(b.X[i], b.Vx[i]);
            b.Heat[i] = b.Heat[i] * 0.9f + swung;
            b.Vx[i] = b.Vx[i] * 0.99f - b.X[(i + 1) % b.Rows] * dt * 0.1f;
        });
        // A sum over the rows, written out: each row's part in its own slot, added in order.
        var parts = new float[body.Rows];
        Parallel.For(0, body.Rows, body, (i, b) => parts[i] = b.Vx[i] * dt);
        Parallel.For(0, body.Rows, body, (i, b) => b.X[i] += parts[i]);
        float total = 0;
        for (int i = 0; i < parts.Length; i++) total += parts[i];
        state.Total = total;
        state.Steps++;
    }
}
