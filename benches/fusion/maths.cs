// Maths-heavy: a sine, a cosine and a square root a row.
using Coldwave;
[State] public struct Swing { public double Sum; }
[FusionCompile]
public static class Swung
{
    public static void Step(float dt, ref Swing swing, BodyColumns body)
    {
        int some = body.Rows < 20000 ? body.Rows : 20000;
        double sum = 0.0;
        for (int i = 0; i < some; i++)
        {
            double a = body.X[i] * 0.01;
            double s = Maths.Sin(a), c = Maths.Cos(a);
            sum += System.Math.Sqrt(s * s + c * c * (double)body.Heat[i]);
        }
        swing.Sum = sum;
    }
}
