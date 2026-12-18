// .NET's own vectors read from and written to arrays and spans of the step's arena, against
// .NET (`RunSimdHeap.cs`; `simd.rs`): every method takes and gives whole numbers, and stops
// on the line where .NET throws when fewer than four elements are left.
using System;
using System.Runtime.Intrinsics;
using Coldwave;

[FusionCompile]
public static class SimdHeap
{
    public static int Arrays(int n)
    {
        float[] a = new float[n];
        int[] c = new int[n + 1];
        for (int i = 0; i < n; i++) a[i] = i * 0.75f - 3f;
        for (int i = 0; i + 4 <= n; i += 4)
        {
            var v = Vector128.Create(a, i);
            (v * v - Vector128.Create(1f)).CopyTo(a, i);
            Vector128.ConvertToInt32(v * 10f).CopyTo(c.AsSpan(i + 1));
        }
        int h = 17;
        for (int i = 0; i < n; i++) h = h * 31 + (int)(a[i] * 100f) + c[i];
        return h;
    }

    public static int Spans(int n)
    {
        Span<uint> s = stackalloc uint[n];
        for (int i = 0; i < n; i++) s[i] = (uint)(i * 2654435761u);
        var sum = Vector128<uint>.Zero;
        for (int i = 0; i + 4 <= n; i += 4)
        {
            var v = Vector128.Create((ReadOnlySpan<uint>)s.Slice(i));
            sum += v >> 3;
            (v ^ sum).CopyTo(s.Slice(i));
        }
        return (int)(Vector128.Sum(sum) + s[n - 1]);
    }

    public static int Past(int at)
    {
        int[] a = { 1, 2, 3, 4, 5, 6, 7, 8 };
        return Vector128.Sum(Vector128.Create(a, at));
    }

    public static int PastSpan(int at)
    {
        int[] a = { 1, 2, 3, 4, 5, 6, 7, 8 };
        Vector128.Create(at).CopyTo(a.AsSpan(at));
        return a[7];
    }
}
