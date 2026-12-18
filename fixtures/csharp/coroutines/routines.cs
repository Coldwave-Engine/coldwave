using System.Collections;
using Coldwave;

[State] public struct Flock { public int Steps; public int Wave; public int Leader; public float Heard; }

// A shoal whose fish each swim on a coroutine, led by one more that starts a third kind as
// it goes: they wait for the next step, for steps and for seconds, keep numbers, a struct
// and a thing across their waits, and are all stopped every 97 steps and started again.
// Where the fish are is kept in static fields, which the step lays on the columns: the
// game asks the engine nothing, so a tape plays it on another processor too.
[FusionCompile]
public static class Routines
{
    static readonly float[] xs = new float[8], ys = new float[8];
    static Thing lastSwum;

    public static void Step(float dt, TransformColumns transform, ref Flock flock)
    {
        flock.Steps++;
        if (flock.Steps == 1)
            for (int row = 0; row < transform.Rows; row++)
            {
                xs[row] = transform.X[row];
                ys[row] = transform.Y[row];
            }
        if (flock.Steps % 97 == 0) Coroutine.StopAll();
        if (!Coroutine.Running(flock.Leader))
        {
            flock.Wave++;
            for (int row = 0; row < transform.Rows; row++)
                Coroutine.Start(Swim(transform.Thing(row), row, flock.Wave));
            flock.Leader = Coroutine.Start(Lead(flock.Wave));
        }
        for (int row = 0; row < transform.Rows; row++)
        {
            transform.X[row] = xs[row];
            transform.Y[row] = ys[row];
        }
        flock.Heard = transform.X[0] + transform.Y[transform.Rows - 1] + (lastSwum.Is(transform.Thing(0)) ? 1f : 0f);
    }

    static IEnumerator Swim(Thing fish, int rank, int wave)
    {
        float x = xs[rank];
        float y = ys[rank];
        yield return Wait.Steps(rank + 1);
        for (int lap = 0; lap < 3 + wave % 3; lap++)
        {
            float dx = (lap % 2 == 0 ? 1.5f : -1.25f) * (rank + 1);
            for (int i = 0; i < 6; i++)
            {
                x += dx * 0.5f;
                y += (i - 2.5f) * 0.2f;
                xs[rank] = x;
                ys[rank] = y;
                yield return null;
            }
            yield return Wait.Seconds(0.05f * (rank + 1));
        }
        lastSwum = fish;
    }

    static IEnumerator Lead(int wave)
    {
        int beats = 0;
        int pulse = Coroutine.Start(Pulse(wave));
        while (beats < 8 + wave % 4)
        {
            beats++;
            if (beats % 3 == 0) yield return Wait.Steps(4);
            else yield return null;
            if (!Coroutine.Running(pulse)) pulse = Coroutine.Start(Pulse(wave + beats));
        }
        Coroutine.Stop(pulse);
    }

    static IEnumerator Pulse(int beat)
    {
        Spot at;
        at.X = xs[0];
        at.Y = beat;
        for (int n = 0; n < 3; n++)
        {
            yield return Wait.Seconds(0.1f);
            at.X -= n;
            xs[0] = at.X + at.Y * 0.01f;
        }
    }
}

public struct Spot { public float X; public float Y; }
