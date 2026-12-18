// A column loop of picks: every row kept inside the field, turned round at its edges.
using Coldwave;
[FusionCompile]
public static class Bounds
{
    public static void Step(float dt, BodyColumns body)
    {
        for (int i = 0; i < body.Rows; i++)
        {
            float x = body.X[i], y = body.Y[i], vx = body.Vx[i], vy = body.Vy[i];
            body.Vx[i] = x < 0f ? System.MathF.Abs(vx) : x > 320f ? -System.MathF.Abs(vx) : vx;
            body.Vy[i] = y < 0f ? System.MathF.Abs(vy) : y > 240f ? -System.MathF.Abs(vy) : vy;
            body.X[i] = Maths.Clamp(x, 0f, 320f);
            body.Y[i] = Maths.Clamp(y, 0f, 240f);
        }
    }
}
