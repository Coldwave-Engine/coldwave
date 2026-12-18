using Coldwave;
[State]
public struct Game { public int Turns; public double Travelled; }
[FusionCompile]
public static class Sim
{
    public static void Step(float dt, ref Game game, BodyColumns body)
    {
        for (int i = 0; i < body.Rows; i++) body.X[i] += body.Vx[i] * dt;
        game.Turns++;
        game.Travelled += dt;
    }
}
