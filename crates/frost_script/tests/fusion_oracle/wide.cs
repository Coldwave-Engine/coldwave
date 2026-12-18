// A gate fixture for vector pairs and mixed-width truth masks, independent of the missing sim3.
using Coldwave;
[FusionCompile]
public static class Wide
{
    public static void Step(float dt, BodyColumns body)
    {
        for (int i = 0; i < body.Rows; i++)
        {
            float x = body.X[i], v = body.Vx[i];
            int n = (int)x;
            uint u = (uint)v;
            double d = (double)x + (double)n - (double)u;
            bool a = x > v, b = d <= 30.0;
            bool both = (a ^ b) | (a == b);
            d = both ? -d : System.Math.Sqrt(System.Math.Abs(d));
            n = ~n + (n << 3) - (n >> 7) + (n >>> 9);
            float y = (float)(int)d + (float)(uint)d;
            body.X[i] = a && b ? y : (float)d;
            body.Vx[i] = (float)n * dt + System.MathF.Sqrt(System.MathF.Abs(v));
        }
    }
}
