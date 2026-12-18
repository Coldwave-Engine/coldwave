using Coldwave;
[State] public struct Kept
{
    public int Steps;
    public double Travel;
    public bool Later;
    public Thing First;
}
[FusionCompile] public static class Main
{
    public static void Step(float dt, ref Kept state, MoteColumns mote, TransformColumns transform, DriveColumns drive)
    {
        for (int i = 0; i < mote.Rows; i++)
        {
            int row = transform.Row(mote.Thing(i));
            float x = transform.X[row] + mote.Vx[i] * dt * drive.Speed[0];
            if (x < 0f || x > 20f) { mote.Vx[i] = -mote.Vx[i]; mote.Hits[i]++; }
            transform.X[row] = x;
            mote.Awake[i] = x > 5f;
        }
        state.Steps++;
        state.Travel += (double)dt * 3.0;
        state.Later = state.Steps > 30;
        state.First = mote.Thing(0);
    }
}
