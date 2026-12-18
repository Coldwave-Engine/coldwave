// Coroutines against .NET (`Fusion.Coroutines.cs`, `fusion/resume.rs`): each scenario starts
// coroutines and runs the engine's passes over them, and `Run` gives a hash of what they
// wrote, pass by pass. `RunCoroutines.cs` is .NET's side, where they are .NET's iterators.
using System.Collections;
using System.Collections.Generic;
using Coldwave;

public struct Spot { public float X; public float Y; }

[FusionCompile]
public static class Routines
{
    // What the coroutines wrote this pass, in order.
    static readonly List<int> seen = new List<int>();

    static IEnumerator Walk(int laps, int tag)
    {
        float x = 0;
        for (int lap = 0; lap < laps; lap++)
        {
            int pause = lap + 1;
            for (int i = 0; i < 4; i++)
            {
                x += 1.5f;
                seen.Add(tag * 1000 + (int)(x * 10) + i);
                yield return null;
            }
            yield return Wait.Steps(pause * 2);
            x -= pause;
        }
        for (int k = 0; k < 3; k++)
        {
            yield return null;
            x += k;
        }
        {
            float y = x * 2;
            yield return Wait.Seconds(0.1f);
            seen.Add((int)(y * 100));
        }
    }

    static IEnumerator Count(int tag)
    {
        int n = 0;
        while (true)
        {
            n++;
            if (n % 5 == 0)
            {
                seen.Add(tag + n);
                yield return Wait.Steps(3);
            }
            else yield return null;
            if (n > 12) yield break;
        }
    }

    static IEnumerator Waits(float seconds, int tag)
    {
        seen.Add(tag);
        yield return Wait.Seconds(seconds);
        seen.Add(tag + 1);
        yield return Wait.Steps(0);
        seen.Add(tag + 2);
        yield return Wait.Steps(-3);
        seen.Add(tag + 3);
        yield return Wait.Seconds(-1f);
        seen.Add(tag + 4);
    }

    static IEnumerator Nest(int tag)
    {
        int inner = Coroutine.Start(Count(tag + 1));
        while (Coroutine.Running(inner))
        {
            seen.Add(tag);
            yield return null;
        }
        seen.Add(tag + 99);
    }

    static IEnumerator Branchy(int tag)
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
                yield return Wait.Steps(2);
            }
            seen.Add(i * tag);
            yield return null;
        }
        int left = 3;
        while (left > 0)
        {
            left--;
            if (left == 1) yield return null;
            seen.Add(left);
        }
    }

    static IEnumerator Holder(int tag)
    {
        var list = new List<int>();
        for (int i = 0; i < 4; i++)
        {
            list.Add(i * tag);
            yield return null;
        }
        int sum = 0;
        for (int at = 0; at < list.Count; at++) sum += list[at];
        seen.Add(sum);
    }

    static IEnumerator Drift(int tag)
    {
        Spot p = new Spot { X = 1, Y = 2 };
        for (int i = 0; i < 3; i++)
        {
            p.X += i;
            yield return null;
            p.Y = p.X * 2;
            seen.Add((int)(p.X * 10 + p.Y) + tag);
        }
        Spot q;
        q.X = 5;
        q.Y = 6;
        Spot r = new Spot();
        yield return null;
        r.X = 1;
        r.Y = 2;
        seen.Add((int)(q.X + q.Y + r.X + r.Y));
    }

    static IEnumerator Stopper(int other)
    {
        seen.Add(7);
        yield return null;
        Coroutine.Stop(other);
        seen.Add(Coroutine.Running(other) ? 1 : 0);
        yield return Wait.Steps(2);
        Coroutine.StopAll();
        seen.Add(8);
        yield return null;
        seen.Add(9);
    }

    static IEnumerator Thrower(int at)
    {
        int[] two = new int[2];
        yield return null;
        seen.Add(two[at]); // stop: index
    }

    static void Start(int scenario)
    {
        switch (scenario)
        {
            case 0: Coroutine.Start(Walk(3, 1)); break;
            case 1: Coroutine.Start(Count(500)); Coroutine.Start(Count(600)); break;
            case 2: Coroutine.Start(Waits(0.05f, 10)); Coroutine.Start(Waits(0f, 20)); break;
            case 3: Coroutine.Start(Nest(40)); break;
            case 4: Coroutine.Start(Branchy(3)); break;
            case 5: Coroutine.Start(Holder(5)); break;
            case 6: Coroutine.Start(Drift(100)); break;
            case 7:
                int walk = Coroutine.Start(Walk(2, 2));
                Coroutine.Start(Stopper(walk));
                Coroutine.Start(Count(700));
                break;
            case 8: Coroutine.Start(Thrower(1)); break;
            default: Coroutine.Start(Thrower(5)); break;
        }
    }

    // Passes run by `Wrapped`, and the waits that did not end when asked.
    static int pass, wrong, woke;

    // Wakes every `k` passes, counted from the first pass that sees it.
    static IEnumerator Ticker(int k)
    {
        int last = pass + 1;
        while (true)
        {
            yield return Wait.Steps(k);
            if (pass - last != k) wrong++;
            last = pass;
            woke++;
        }
    }

    // Wakes every six passes at sixty a second: seconds are counted by the pass after they
    // are asked, from the pass before it.
    static IEnumerator Tenths()
    {
        int last = pass + 1;
        while (true)
        {
            yield return Wait.Seconds(0.1f);
            if (pass - last != 6) wrong++;
            last = pass;
            woke++;
        }
    }

    /// `steps` passes over coroutines that wake every pass, every 7, every 1000 and every six
    /// for a tenth of a second: how many woke, or less than 0 when one did not wake when it
    /// asked. Past 2^22 passes in all the count of passes begins again from 0 (`Coroutine`).
    public static int Wrapped(int steps)
    {
        Coroutine.StopAll();
        Coroutine.Pass(0f);
        pass = 0;
        wrong = 0;
        woke = 0;
        Coroutine.Start(Ticker(1));
        Coroutine.Start(Ticker(7));
        Coroutine.Start(Ticker(1000));
        Coroutine.Start(Tenths());
        for (int s = 0; s < steps; s++)
        {
            pass++;
            Coroutine.Pass(1f / 60f);
        }
        return wrong > 0 ? -wrong : woke;
    }

    /// Every coroutine stopped and let go, then the scenario's started and `steps` passes
    /// run at sixty a second: a hash of what was written, pass by pass.
    public static int Run(int scenario, int steps)
    {
        Coroutine.StopAll();
        Coroutine.Pass(0f);
        seen.Clear();
        Start(scenario);
        int hash = 17 + seen.Count;
        for (int s = 0; s < steps; s++)
        {
            Coroutine.Pass(1f / 60f);
            hash = hash * 31 + seen.Count;
            for (int i = 0; i < seen.Count; i++) hash = hash * 31 + seen[i];
            seen.Clear();
        }
        return hash;
    }
}
