using Coldwave;

[State] public struct Shoal { public int Steps; public int Wave; public float Heard; }

public struct Heading { public float Dx; public float Dy; }

// A shoal whose fish each swim on a job, led by one more that waits for the first of them
// to end, then for all of them, and starts a straggler as it goes: they wait for steps and
// for seconds and for each other, keep numbers, a struct and a thing across their waits,
// and are all stopped every 97 steps and started again. Where the fish are is kept in
// static fields, which the step lays on the columns: the game asks the engine nothing, so
// a tape plays it on another processor too.
[FusionCompile]
public static class Jobs
{
    static readonly float[] xs = new float[8], ys = new float[8];
    static Thing lastSwum;
    static Job leader;

    public static void Step(float dt, TransformColumns transform, ref Shoal shoal)
    {
        shoal.Steps++;
        if (shoal.Steps == 1)
            for (int row = 0; row < transform.Rows; row++)
            {
                xs[row] = transform.X[row];
                ys[row] = transform.Y[row];
            }
        if (shoal.Steps % 97 == 0) Job.StopAll();
        if (leader.Done)
        {
            shoal.Wave++;
            Job first = Swim(transform.Thing(0), 0, shoal.Wave);
            Job second = Swim(transform.Thing(1), 1, shoal.Wave);
            Job rest = Job.All(Swim(transform.Thing(2), 2, shoal.Wave), Swim(transform.Thing(3), 3, shoal.Wave), Swim(transform.Thing(4), 4, shoal.Wave));
            leader = Lead(first, second, rest, shoal.Wave);
        }
        for (int row = 0; row < transform.Rows; row++)
        {
            transform.X[row] = xs[row];
            transform.Y[row] = ys[row];
        }
        shoal.Heard = transform.X[0] + transform.Y[transform.Rows - 1] + (lastSwum.Is(transform.Thing(0)) ? 1f : 0f);
    }

    static async Job Swim(Thing fish, int row, int wave)
    {
        Heading way = new Heading { Dx = 0.25f * (row + 1), Dy = 0.125f * wave };
        int laps = 2 + (row + wave) % 3;
        for (int lap = 0; lap < laps; lap++)
        {
            for (int stroke = 0; stroke < 4; stroke++)
            {
                xs[row] += way.Dx;
                ys[row] -= way.Dy * stroke;
                lastSwum = fish;
                if (stroke == 2) await Wait.Seconds(0.05f * (row + 1));
                else await Wait.Steps(1 + (stroke + lap) % 2);
            }
            way.Dx = -way.Dx;
            if (lap == 1 && row == 4) return;
        }
        ys[row] += wave;
    }

    static async Job Lead(Job first, Job second, Job rest, int wave)
    {
        await Job.Any(first, second);
        xs[5] += first.Done ? 1f : 2f;
        Job straggler = Swim(lastSwum, 6, wave);
        await Job.All(first, second);
        int waited = 0;
        while (!rest.Done)
        {
            waited++;
            await Wait.Steps(3);
        }
        ys[5] += waited;
        await straggler;
        await Wait.Seconds(0.25f);
        xs[6] = ys[6] = 0f;
    }
}
