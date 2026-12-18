// The original Bunnymark arithmetic: double intermediates, float columns on write.
// Setup, input, spawning and seeded floor kicks are prepared by setup.luau.
using Coldwave;
[FusionCompile] public static class Motion
{
    static double Abs(double v) => v < 0.0 ? -v : v;
    public static void Step(float delta, BunnyColumns bunny, TransformColumns transform, BunnyControlColumns control)
    {
        if (control.Skip[0]) return;
        double dt = delta;
        for (int i = 0; i < bunny.Rows; i++)
        {
            int row = transform.Row(bunny.Slot(i));
            double vx = bunny.Vx[i], vy = bunny.Vy[i] - 980.0 * dt;
            double x = transform.X[row] + vx * dt;
            double y = transform.Y[row] + vy * dt;
            if (x < 16.0) { x = 16.0; vx = Abs(vx); }
            if (x > 944.0) { x = 944.0; vx = -Abs(vx); }
            if (y < 30.0) { y = 30.0; vy = -vy * 0.85; if (bunny.Kick[i] >= 0.0) vy += bunny.Kick[i]; }
            if (y > 448.0) { y = 448.0; vy = -Abs(vy); }
            transform.X[row] = (float)x;
            transform.Y[row] = (float)y;
            bunny.Vx[i] = (float)vx;
            bunny.Vy[i] = (float)vy;
        }
    }
}
