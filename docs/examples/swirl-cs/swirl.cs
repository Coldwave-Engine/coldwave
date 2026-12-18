// Every mote turns about the middle, faster near it than far out (as a galaxy's arms
// wind), with plain arithmetic: a step of the turn is x -= w*y, then y += w*x, which keeps
// each orbit closed. The orbit is squashed into the frame's shape by working in a
// circle (y / 0.62) and squashing back.
using Coldwave;
[FusionCompile] public static class Swirl
{
    public static void Step(float delta, MoteColumns mote, TransformColumns transform)
    {
        double dt = delta;
        for (int i = 0; i < mote.Rows; i++)
        {
            int row = transform.Row(mote.Slot(i));
            double x = transform.X[row] - 480.0;
            double y = (transform.Y[row] - 270.0) / 0.62;
            double w = mote.Spin[i] * 1.4 * dt / (1.0 + (x * x + y * y) / 9000.0);
            x -= w * y;
            y += w * x;
            transform.X[row] = (float)(480.0 + x);
            transform.Y[row] = (float)(270.0 + y * 0.62);
        }
    }
}
