// Jobs against .NET (`lib/Job.cs`, `Fusion.Coroutines.cs`, `fusion/resume.rs`): each scenario
// starts jobs and runs the engine's passes over them, and `Run` gives a hash of what they
// wrote, pass by pass. `RunJobs.cs` is .NET's side, where they are .NET's own async methods.
using System.Collections.Generic;
using Coldwave;

public struct Mark { public float X; public float Y; }

[FusionCompile]
public static class Jobs
{
    // What the jobs wrote this pass, in order.
    static readonly List<int> seen = new List<int>();

    static async Job Walk(int laps, int tag)
    {
        float x = 0;
        for (int lap = 0; lap < laps; lap++)
        {
            int pause = lap + 1;
            for (int i = 0; i < 4; i++)
            {
                x += 1.5f;
                seen.Add(tag * 1000 + (int)(x * 10) + i);
                await Wait.Steps(1);
            }
            await Wait.Steps(pause * 2);
            x -= pause;
        }
        for (int k = 0; k < 3; k++)
        {
            await Wait.Steps(1);
            x += k;
        }
        {
            float y = x * 2;
            await Wait.Seconds(0.1f);
            seen.Add((int)(y * 100));
        }
    }

    static async Job Count(int tag)
    {
        int n = 0;
        while (true)
        {
            n++;
            if (n % 5 == 0)
            {
                seen.Add(tag + n);
                await Wait.Steps(3);
            }
            else await Wait.Steps(1);
            if (n > 12) return;
        }
    }

    static async Job Waits(float seconds, int tag)
    {
        seen.Add(tag);
        await Wait.Seconds(seconds);
        seen.Add(tag + 1);
        await Wait.Steps(0);
        seen.Add(tag + 2);
        await Wait.Steps(-3);
        seen.Add(tag + 3);
        await Wait.Seconds(-1f);
        seen.Add(tag + 4);
    }

    static async Job Nest(int tag)
    {
        Job inner = Count(tag + 1);
        seen.Add(tag);
        await inner;
        seen.Add(tag + 99);
        // Ended: goes on at once, in the same pass.
        await inner;
        seen.Add(tag + 98);
    }

    // Three that wait for one: woken in the pass it ends, lowest number first.
    static async Job After(Job first, int tag)
    {
        await first;
        seen.Add(tag);
        await Wait.Steps(1);
        seen.Add(tag + 1);
    }

    static async Job Gates(int tag)
    {
        Job a = Count(tag);
        Job b = Walk(1, 3);
        await Job.Any(a, b);
        seen.Add(a.Done ? 1 : 2);
        seen.Add(b.Done ? 1 : 2);
        await Job.All(a, b, Count(tag + 50));
        seen.Add(tag + 7);
    }

    static async Job Branchy(int tag)
    {
        for (int i = 0; i < 12; i++)
        {
            if (i % 3 == 0)
            {
                if (i > 7) break;
                continue;
            }
            else if (i == 4)
            {
                seen.Add(-i);
                await Wait.Steps(2);
            }
            seen.Add(i * tag);
            await Wait.Steps(1);
        }
        int left = 3;
        while (left > 0)
        {
            left--;
            if (left == 1) await Wait.Steps(1);
            seen.Add(left);
        }
    }

    static async Job Holder(int tag)
    {
        var list = new List<int>();
        for (int i = 0; i < 4; i++)
        {
            list.Add(i * tag);
            await Wait.Steps(1);
        }
        int sum = 0;
        for (int at = 0; at < list.Count; at++) sum += list[at];
        seen.Add(sum);
    }

    static async Job Drift(int tag)
    {
        Mark p = new Mark { X = 1, Y = 2 };
        for (int i = 0; i < 3; i++)
        {
            p.X += i;
            await Wait.Steps(1);
            p.Y = p.X * 2;
            seen.Add((int)(p.X * 10 + p.Y) + tag);
        }
        Mark r = new Mark();
        await Wait.Steps(1);
        r.X = 1;
        r.Y = 2;
        seen.Add((int)(r.X + r.Y));
    }

    static async Job Stopper(Job other)
    {
        seen.Add(7);
        await Wait.Steps(1);
        other.Stop();
        seen.Add(other.Done ? 1 : 0);
        await Wait.Steps(2);
        Job.StopAll();
        seen.Add(8);
        await Wait.Steps(1);
        seen.Add(9);
    }

    static async Job Thrower(int at)
    {
        int[] two = new int[2];
        await Wait.Steps(1);
        seen.Add(two[at]); // stop: index
    }

    static void Start(int scenario)
    {
        switch (scenario)
        {
            case 0: Walk(3, 1); break;
            case 1: Count(500); Count(600); break;
            case 2: Waits(0.05f, 10); Waits(0f, 20); break;
            case 3:
                Job nest = Nest(40);
                After(nest, 70);
                After(nest, 80);
                break;
            case 4: Branchy(3); Gates(300); break;
            case 5: Holder(5); break;
            case 6: Drift(100); break;
            case 7:
                Job walk = Walk(2, 2);
                Stopper(walk);
                Count(700);
                break;
            case 8: Thrower(1); break;
            default: Thrower(5); break;
        }
    }

    /// Every job stopped and let go, then the scenario's started and `steps` passes run at
    /// sixty a second: a hash of what was written, pass by pass.
    public static int Run(int scenario, int steps)
    {
        Job.StopAll();
        Awaits.Pass(0f);
        seen.Clear();
        Start(scenario);
        int hash = 17 + seen.Count;
        for (int s = 0; s < steps; s++)
        {
            Awaits.Pass(1f / 60f);
            hash = hash * 31 + seen.Count;
            for (int i = 0; i < seen.Count; i++) hash = hash * 31 + seen[i];
            seen.Clear();
        }
        return hash;
    }
}
