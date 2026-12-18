// A column loop: every row moved by its own speed.
using Coldwave;
[FusionCompile]
public static class Integrate
{
    public static void Step(float dt, BodyColumns body)
    {
        for (int i = 0; i < body.Rows; i++)
        {
            body.X[i] += body.Vx[i] * dt;
            body.Y[i] += body.Vy[i] * dt;
        }
    }
}
