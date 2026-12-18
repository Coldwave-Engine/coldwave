// The engine's `Parallel` against .NET (`Fusion.Parallel.cs`, `lib/Parallel.cs`): each scenario
// fills arrays, runs a `Parallel.For` over them and gives a hash of what is there after.
// `RunParallel.cs` is .NET's side, run on 1, 2, 4 and 8 threads.
using System;
using System.Collections.Generic;
using Coldwave;

public struct Mote
{
    public float X, V;
    public void Move(float dt) { V -= X * dt; X += V * dt; }
}

[FusionCompile]
public static class Par
{
    static float Swing(float x, int k)
    {
        for (int j = 0; j < k; j++) x = (float)Math.Sqrt(x * x + 1f) * 0.5f;
        return x;
    }

    static uint Mix(uint h, uint w) => unchecked((h ^ w) * 16777619u);

    public static long Run(int scenario, int n)
    {
        var heat = new float[n];
        var motes = new Mote[n];
        var whole = new int[n];
        var d = new double[n];
        for (int i = 0; i < n; i++)
        {
            heat[i] = i * 0.37f - 7;
            motes[i].X = i % 11;
            whole[i] = i * 7;
        }
        switch (scenario)
        {
            case 0:
                Parallel.For(0, n, i => heat[i] = Swing(heat[i], 5));
                break;
            case 1:
                Parallel.For(0, n, i =>
                {
                    ref Mote m = ref motes[i];
                    m.Move(0.016f);
                    m.V *= 0.5f;
                });
                break;
            case 2:
                Parallel.For(0, n, i =>
                {
                    if (i % 3 == 0) return;
                    whole[i] = whole[i] * 31 + i;
                });
                break;
            case 3:
                Parallel.For(0, n, i => heat[i] = whole[(i + 1) % n] * 0.5f + heat[i]);
                break;
            case 4:
                Parallel.For(0, n, i =>
                {
                    var near = new List<int>();
                    for (int k = 0; k < 3; k++) near.Add(whole[(i + k) % n]);
                    d[i] = near[0] + near[1] * 0.5 - near[2];
                });
                break;
            case 5:
                Parallel.For(0, n, i => whole[i] = 100 / (whole[i] - 70)); // stop: divided
                break;
            case 6:
                int start = n / 2;
                Parallel.For(start, n, i => whole[i] = -i);
                start = 0;
                Parallel.For(n, start, i => whole[i] = 99);
                break;
            case 7:
                Parallel.For(0, n, i =>
                {
                    float sum = 0;
                    for (int k = 0; k < 10; k++)
                    {
                        if (k > i % 7) break;
                        sum += k * heat[i];
                    }
                    heat[i] = sum;
                });
                break;
        }
        uint h = 2166136261u;
        for (int i = 0; i < n; i++)
        {
            h = Mix(h, BitConverter.SingleToUInt32Bits(heat[i]));
            h = Mix(h, BitConverter.SingleToUInt32Bits(motes[i].X));
            h = Mix(h, BitConverter.SingleToUInt32Bits(motes[i].V));
            h = Mix(h, (uint)whole[i]);
            h = Mix(h, (uint)BitConverter.DoubleToInt64Bits(d[i]));
        }
        return h;
    }
}
