// Two arrays added into a third, and a list scaled in place: three names that could be
// one memory, and a list's own array behind its count. 16,384 floats each, four times.
using System.Collections.Generic;
using Coldwave;
[State] public struct Added { public float Last; }
[FusionCompile]
public static class Arrays
{
    static readonly float[] left = new float[16384], right = new float[16384], sum = new float[16384];
    static readonly List<float> scaled = new List<float>();

    static void Add(float[] to, float[] a, float[] b)
    {
        for (int i = 0; i < to.Length; i++) to[i] = a[i] + b[i];
    }

    static void Scale(List<float> list, float by)
    {
        for (int i = 0; i < list.Count; i++) list[i] = list[i] * by;
    }

    public static void Step(float dt, ref Added added, BodyColumns body)
    {
        if (scaled.Count == 0)
            for (int i = 0; i < 8192; i++) scaled.Add(1f + i * 0.001f);
        for (int i = 0; i < left.Length; i++)
        {
            left[i] = i * 0.5f + dt;
            right[i] = 100f - i * 0.25f;
        }
        for (int round = 0; round < 4; round++)
        {
            Add(sum, left, right);
            Add(left, sum, right);
            Scale(scaled, round % 2 == 0 ? 1.5f : 1f / 1.5f);
        }
        added.Last = sum[777] + left[4096] + scaled[100];
    }
}
