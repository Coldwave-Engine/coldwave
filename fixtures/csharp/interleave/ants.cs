using System.Collections;
using Coldwave;

[State] public struct Nest { public int Steps; public int Heard; public int Beat; public int Digger; }

// Three ants, each on a coroutine, a digger stopped partway, a job that waits for two others,
// and a beat the library starts: where the bees are is read here and moves the ants; what the
// ants do is said to the bees as events, which they read in the same step. Played beside
// `bees.cs`, whose coroutines and jobs wait and resume in the same steps as these.
[FusionCompile]
public static class Ants
{
    static readonly float[] xs = new float[3], ys = new float[3];
    static float pushed;
    static Job hauler;

    public static void Step(float dt, TransformColumns transform, ref Nest nest)
    {
        nest.Steps++;
        if (nest.Steps == 1)
            for (int row = 0; row < 3; row++)
            {
                xs[row] = transform.X[row];
                ys[row] = transform.Y[row];
            }
        // The bees' events of a step are sent after this script's step and gone by the next,
        // so what the bees did is read from where they are: the world they wrote last step.
        nest.Heard = transform.Rows;
        pushed = (transform.X[3] - 21f + transform.Y[4] - 9.75f) * 0.125f;
        if (nest.Steps % 41 == 1)
        {
            for (int row = 0; row < 3; row++) Coroutine.Start(Crawl(row, nest.Steps));
            nest.Digger = Coroutine.Start(Dig(nest.Steps));
        }
        if (nest.Steps % 41 == 20) Coroutine.Stop(nest.Digger);
        if (hauler.Done)
        {
            Job slow = Carry(0, 6), quick = Carry(1, 2);
            hauler = Haul(slow, quick, nest.Steps);
        }
        if (!Coroutine.Running(nest.Beat)) nest.Beat = Beat.Begin("ants", 3 + nest.Steps % 4, 2);
        for (int row = 0; row < 3; row++)
        {
            transform.X[row] = xs[row] + pushed;
            transform.Y[row] = ys[row];
        }
    }

    static IEnumerator Crawl(int row, int start)
    {
        for (int leg = 0; leg < 5; leg++)
        {
            xs[row] += 0.5f * (row + 1);
            if (leg % 2 == 0) yield return Wait.Steps(1 + row);
            else yield return Wait.Seconds(0.05f * (start % 3 + 1));
        }
        World.Send("ants", Thing.None, (double)(row + 10));
    }

    static IEnumerator Dig(int start)
    {
        while (true)
        {
            ys[2] -= 0.25f;
            yield return Wait.Steps(3 + start % 2);
        }
    }

    static async Job Carry(int row, int steps)
    {
        for (int i = 0; i < steps; i++)
        {
            ys[row] += 0.75f;
            await Wait.Steps(1);
        }
    }

    static async Job Haul(Job slow, Job quick, int start)
    {
        await Job.Any(slow, quick);
        xs[2] += quick.Done ? 1f : 2f;
        await Job.All(slow, quick);
        await Wait.Seconds(0.1f + 0.05f * (start % 2));
        World.Send("ants", Thing.None, (double)start);
    }
}
