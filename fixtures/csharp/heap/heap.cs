using System;
using System.Collections.Generic;
using Coldwave;

// Everything this step makes, it makes again each step: under Fusion all of it comes from
// the step's arena, which the next step starts empty (docs/fusion-native.md, "The step's arena").
[State] public struct Kept
{
    public int Steps;
    public double Spread;
    public int Picked;
    public int Busiest;
    public float Mean;
    public int Words;
}

// A running total whose method changes it.
[FusionCompile] public struct Tally
{
    public float Sum;
    public int Count;
    public void Add(float value) { Sum += value; Count++; }
    public readonly float Mean() => Count == 0 ? 0f : Sum / Count;
}

// A grid of counts, made in the step.
[FusionCompile] public sealed class Grid
{
    public readonly int Size;
    readonly int[] counts;
    public int Busiest { get; private set; }

    public Grid(int size)
    {
        Size = size;
        counts = new int[size * size];
    }

    public void Mark(float x, float y)
    {
        int cx = Maths.Clamp((int)(x / 4f), 0, Size - 1), cy = Maths.Clamp((int)(y / 4f), 0, Size - 1);
        ref int count = ref counts[cy * Size + cx];
        count++;
        if (count > Busiest) Busiest = count;
    }

    public int At(float x, float y) => counts[Maths.Clamp((int)(y / 4f), 0, Size - 1) * Size + Maths.Clamp((int)(x / 4f), 0, Size - 1)];
}

[FusionCompile] public static class Main
{
    public static void Step(float dt, ref Kept kept, SwarmColumns swarm, TransformColumns transform)
    {
        kept.Steps++;
        int n = swarm.Rows;
        // Every speed, sorted: an array.
        float[] speeds = new float[n];
        for (int i = 0; i < n; i++) speeds[i] = swarm.Vx[i] * swarm.Vx[i] + swarm.Vy[i] * swarm.Vy[i];
        Sort(speeds);
        float middle = n == 0 ? 0f : speeds[n / 2];
        // The rows faster than the middle one: a list, less its first.
        var fast = new List<int>();
        for (int i = 0; i < n; i++)
            if (swarm.Vx[i] * swarm.Vx[i] + swarm.Vy[i] * swarm.Vy[i] > middle) fast.Add(i);
        if (fast.Count > 3) fast.RemoveAt(0);
        var grid = new Grid(5);
        Tally tally = default;
        foreach (int i in fast)
        {
            int row = transform.Row(swarm.Thing(i));
            grid.Mark(transform.X[row], transform.Y[row]);
            tally.Add(MathF.Sqrt(speeds[i]));
        }
        // How many of each rank: a span on the stack.
        Span<int> ranks = stackalloc int[4];
        for (int i = 0; i < n; i++) ranks[swarm.Rank[i] & 3]++;
        var dice = new Random(kept.Steps * 7 + 1);
        kept.Picked = dice.Next(0, Math.Max(1, n));
        for (int i = 0; i < n; i++)
        {
            int row = transform.Row(swarm.Thing(i));
            float x = transform.X[row] + swarm.Vx[i] * dt, y = transform.Y[row] + swarm.Vy[i] * dt;
            if (x < 0f || x > 20f) swarm.Vx[i] = -swarm.Vx[i];
            if (y < 0f || y > 20f) swarm.Vy[i] = -swarm.Vy[i];
            transform.X[row] = x;
            transform.Y[row] = y;
            swarm.Rank[i] = ranks[swarm.Rank[i] & 3] + grid.At(x, y) + (i == kept.Picked ? 1 : 0);
        }
        kept.Busiest = grid.Busiest;
        kept.Mean = tally.Mean();
        kept.Spread = n == 0 ? 0.0 : (double)speeds[n - 1] - speeds[0];
        // Text, as .NET writes it: numbers in a label, read back a character at a time.
        string label = $"{kept.Steps}:{kept.Mean:F2}:{(float)kept.Spread}:{kept.Spread:0.000}:" + n.ToString("D3");
        int sum = 0;
        for (int i = 0; i < label.Length; i++) sum = sum * 31 + label[i];
        kept.Words = sum ^ (label.Contains(":0.") ? 1 : 0) ^ (label.Substring(label.Length - 3) == "014" ? 2 : 0);
    }

    static void Sort(float[] xs)
    {
        for (int i = 1; i < xs.Length; i++)
        {
            float x = xs[i];
            int j = i - 1;
            while (j >= 0 && xs[j] > x)
            {
                xs[j + 1] = xs[j];
                j--;
            }
            xs[j + 1] = x;
        }
    }
}
