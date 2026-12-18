using Coldwave;

[State] public struct Watch { public int Steps; public int Ticks; }

// Each fish is watched by a job that it owns: when a fish is despawned (one every 15 steps),
// its watcher is stopped in the next pass, and the ticks counted stop with it.
[FusionCompile]
public static class Owned
{
    static int ticks;

    public static void Step(float dt, TransformColumns transform, ref Watch watch)
    {
        watch.Steps++;
        if (watch.Steps == 2)
            for (int row = 0; row < transform.Rows; row++) Tick(row + 1).For(transform.Thing(row));
        if (watch.Steps % 15 == 0 && transform.Rows > 0) World.Despawn(transform.Thing(transform.Rows - 1));
        watch.Ticks = ticks;
    }

    static async Job Tick(int every)
    {
        while (true)
        {
            ticks += every;
            await Wait.Steps(every);
        }
    }
}
