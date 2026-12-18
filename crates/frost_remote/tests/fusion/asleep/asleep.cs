using System.Collections;
using System.Collections.Generic;
using Coldwave;

// Coroutines and jobs that sleep for good, so that most steps change nothing the world
// keeps but the two counters of passes: the steps whose static fields are handed over
// without a walk. Every seventh step a static field changes, every thirtieth a list is
// made anew (garbage for the collector), and every forty-third step throws after writing
// one: each of those is handed over whole, and the test puts the game back between them.
[FusionCompile]
public static class Asleep
{
    static int sevens, woke;
    static List<int> made = new List<int>();

    // The steps are counted in a column, which a step that throws leaves written as both
    // routes do, so the step after it is the next one.
    public static void Step(float dt, MoteColumns mote)
    {
        int steps = (int)mote.Seen[0] + 1;
        mote.Seen[0] = steps;
        if (steps == 1)
        {
            for (int i = 0; i < 50; i++) Coroutine.Start(Nap(i));
            for (int i = 0; i < 50; i++) Sleep(i);
        }
        if (steps % 7 == 0) sevens++;
        if (steps % 30 == 0)
        {
            made = new List<int>();
            for (int i = 0; i < steps; i++) made.Add(i);
        }
        if (sevens + made.Count + woke < 0) mote.Seen[0] = -1;
        if (steps % 43 == 0)
        {
            sevens += 100;
            throw new System.InvalidOperationException("the forty-third step");
        }
    }

    static IEnumerator Nap(int i)
    {
        yield return Wait.Steps(100000 + i);
        woke++;
    }

    static async Job Sleep(int i)
    {
        await Wait.Steps(100000 + i);
        woke++;
    }
}
