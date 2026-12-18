// The moves of main.luau in C#, a column at a time: under .NET with `frost run` and
// `frost bench`, as Fusion's machine code in a desktop export (`measure.py --csharp`).
// main.luau still makes the critters (`csharp.toml` sets `still`, so it moves none); the
// kick off the floor is worked out from the critter's place, since Fusion's code does not
// call the engine's random source.
using Coldwave;
[FusionCompile] public static class Motion
{
    static double Abs(double v) => v < 0.0 ? -v : v;
    public static void Step(float delta, CritterColumns critter, TransformColumns transform)
    {
        double dt = delta;
        for (int i = 0; i < critter.Rows; i++)
        {
            int row = transform.Row(critter.Slot(i));
            double vx = critter.Vx[i], vy = critter.Vy[i] - 980.0 * dt;
            double x = transform.X[row] + vx * dt;
            double y = transform.Y[row] + vy * dt;
            if (x < 16.0) { x = 16.0; vx = Abs(vx); }
            if (x > 944.0) { x = 944.0; vx = -Abs(vx); }
            if (y < 16.0)
            {
                y = 16.0;
                vy = Abs(vy) * 0.85;
                int kick = (i * 7919 + (int)(x * 8.0)) % 1000;
                if (kick >= 500) vy += kick * 0.36;
            }
            if (y > 524.0) { y = 524.0; vy = -Abs(vy); }
            transform.X[row] = (float)x;
            transform.Y[row] = (float)y;
            critter.Vx[i] = (float)vx;
            critter.Vy[i] = (float)vy;
        }
    }
}
