using System.Collections;
using Coldwave;

// Coroutines started as the scene starts, before the first pass, each waiting otherwise
// (the next step, steps, seconds, seconds that are no step at all), one of them starting
// another as it goes: a world kept then has every coroutine unsettled.
[FusionCompile]
public static class OnSceneStarted
{
    static int steps;
    static float woke, at;

    public static void OnScene(string scene)
    {
        Coroutine.Start(Ticks(1));
        Coroutine.Start(Ticks(2));
        Coroutine.Start(Ticks(3));
        Coroutine.Start(Ticks(4));
        Coroutine.Start(Ticks(5));
        Coroutine.Start(Ticks(6));
        Coroutine.Start(Starts());
    }

    public static void Step(float dt, MoteColumns mote)
    {
        steps++;
        mote.Woke[0] = woke;
        mote.At[0] = at;
    }

    static IEnumerator Ticks(int k)
    {
        for (int i = 0; i < 6; i++)
        {
            if (k == 1) yield return Wait.Steps(1);
            else if (k == 2) yield return null;
            else if (k == 3) yield return Wait.Steps(3);
            else if (k == 4) yield return Wait.Seconds(0.05f);
            else if (k == 5) yield return Wait.Seconds(0f);
            else if (k == 6) yield return Wait.Seconds(0.2f);
            else yield return Wait.Seconds(0.03f);
            woke += k * steps;
            at = at * 3 + k;
        }
    }

    static IEnumerator Starts()
    {
        yield return Wait.Steps(2);
        Coroutine.Start(Ticks(7));
        yield return null;
        woke += 1000 * steps;
    }
}
