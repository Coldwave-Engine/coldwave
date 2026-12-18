// A float sum written by hand in four lanes: lane k adds rows 4t + k, and the lanes
// are added (0 + 1) + (2 + 3), as written. The order is the code's, so every route gives
// the same bits; a plain `total += ...` loop keeps the rows' order and is untouched.
using System.Runtime.Intrinsics;
using Coldwave;
[State] public struct Summed { public float Total; }
[FusionCompile]
public static class Sums
{
    public static void Step(float dt, ref Summed summed, BodyColumns body)
    {
        var sum = Vector128<float>.Zero;
        int i = 0;
        for (; i + 4 <= body.Rows; i += 4) sum += Vector128.Create(body.X.Slice(i)) * Vector128.Create(body.Vx.Slice(i));
        float total = (sum[0] + sum[1]) + (sum[2] + sum[3]);
        for (int j = i; j < body.Rows; j++) total += body.X[j] * body.Vx[j];
        summed.Total = total * dt;
    }
}
