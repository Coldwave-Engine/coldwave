using System.Collections;
using Coldwave;

[State] public struct Hive { public int Steps; public int Heard; public int Beat; public float Sum; }

// Two bees, each on a coroutine and a job, a job stopped by `StopAll` every 53 steps, and the
// library's beat: they read what the ants say, and say what they do to the ants.
[FusionCompile]
public static class Bees
{
    static readonly float[] xs = new float[2], ys = new float[2];
    static Job leader;

    public static void Step(float dt, TransformColumns transform, ref Hive hive)
    {
        hive.Steps++;
        if (hive.Steps == 1)
            for (int row = 0; row < 2; row++)
            {
                xs[row] = transform.X[3 + row];
                ys[row] = transform.Y[3 + row];
            }
        int count = Events.Count("ants");
        for (int at = 0; at < count; at++)
        {
            Event heard = Events.At("ants", at);
            hive.Heard++;
            hive.Sum += (float)heard.Number;
        }
        if (hive.Steps % 53 == 0) Job.StopAll();
        if (hive.Steps % 29 == 1)
            for (int row = 0; row < 2; row++) Coroutine.Start(Hover(row, hive.Heard));
        if (leader.Done) leader = Lead(Fly(0, hive.Steps), Fly(1, hive.Steps + 1));
        if (!Coroutine.Running(hive.Beat)) hive.Beat = Beat.Begin("bees", 2 + hive.Steps % 3, 3);
        for (int row = 0; row < 2; row++)
        {
            transform.X[3 + row] = xs[row];
            transform.Y[3 + row] = ys[row] + hive.Sum * 0.01f;
        }
    }

    static IEnumerator Hover(int row, int heard)
    {
        for (int beat = 0; beat < 4 + heard % 3; beat++)
        {
            ys[row] += beat % 2 == 0 ? 0.5f : -0.375f;
            if (beat == 2) yield return Wait.Seconds(0.075f);
            else yield return null;
        }
    }

    static async Job Fly(int row, int seed)
    {
        for (int lap = 0; lap < 3 + seed % 3; lap++)
        {
            xs[row] -= 0.25f * (lap + 1);
            await Wait.Steps(1 + (lap + row) % 3);
        }
        World.Send("bees", Thing.None, (double)(row + 1));
    }

    static async Job Lead(Job first, Job second)
    {
        await first;
        xs[1] += 0.5f;
        await Job.Any(second, Fly(0, 7));
        await Wait.Seconds(0.05f);
    }
}
