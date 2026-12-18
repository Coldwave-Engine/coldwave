using System.Collections;
using Coldwave;

// A library both scripts call: `Begin` starts a coroutine in whichever script calls it,
// which counts down and says each beat as an event the other script reads.
[FusionCompile]
public static class Beat
{
    public static int Begin(string said, int beats, int every) => Coroutine.Start(Count(said, beats, every));

    static IEnumerator Count(string said, int beats, int every)
    {
        for (int beat = beats; beat > 0; beat--)
        {
            World.Send(said, Thing.None, (double)beat);
            yield return Wait.Steps(every);
        }
    }
}
