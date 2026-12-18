// `bounds.cs` written by hand with .NET's vectors: four rows a turn read, picked and written
// with `Vector128<float>`, the rows a four does not cover one at a time. The same world as
// `bounds.cs`, so the ceiling is the same C.
using System.Runtime.Intrinsics;
using Coldwave;
[FusionCompile]
public static class Vectors
{
    public static void Step(float dt, BodyColumns body)
    {
        var zero = Vector128<float>.Zero;
        var (wide, high) = (Vector128.Create(320f), Vector128.Create(240f));
        int i = 0;
        for (; i + 4 <= body.Rows; i += 4)
        {
            var x = Vector128.Create(body.X.Slice(i));
            var y = Vector128.Create(body.Y.Slice(i));
            var vx = Vector128.Create(body.Vx.Slice(i));
            var vy = Vector128.Create(body.Vy.Slice(i));
            var (left, right) = (Vector128.LessThan(x, zero), Vector128.GreaterThan(x, wide));
            var (low, top) = (Vector128.LessThan(y, zero), Vector128.GreaterThan(y, high));
            Vector128.ConditionalSelect(left, Vector128.Abs(vx), Vector128.ConditionalSelect(right, -Vector128.Abs(vx), vx)).CopyTo(body.Vx.Slice(i));
            Vector128.ConditionalSelect(low, Vector128.Abs(vy), Vector128.ConditionalSelect(top, -Vector128.Abs(vy), vy)).CopyTo(body.Vy.Slice(i));
            Vector128.ConditionalSelect(left, zero, Vector128.ConditionalSelect(right, wide, x)).CopyTo(body.X.Slice(i));
            Vector128.ConditionalSelect(low, zero, Vector128.ConditionalSelect(top, high, y)).CopyTo(body.Y.Slice(i));
        }
        for (int j = i; j < body.Rows; j++)
        {
            float x = body.X[j], y = body.Y[j], vx = body.Vx[j], vy = body.Vy[j];
            body.Vx[j] = x < 0f ? System.MathF.Abs(vx) : x > 320f ? -System.MathF.Abs(vx) : vx;
            body.Vy[j] = y < 0f ? System.MathF.Abs(vy) : y > 240f ? -System.MathF.Abs(vy) : vy;
            body.X[j] = Maths.Clamp(x, 0f, 320f);
            body.Y[j] = Maths.Clamp(y, 0f, 240f);
        }
    }
}
