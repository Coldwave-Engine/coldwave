// The sun goes down: an hour of the game's day every two seconds. The Sky is a
// component like any other, so a recording, a checksum and a seek all see the time.
// The lit-room example's dusk.luau, call for call.
using Coldwave;

public static class Dusk
{
    const double HOURS_A_SECOND = 0.5;

    public static void Step(float dt)
    {
        Thing sky = World.Find("sky");
        World.Set(sky, "Sky", "time", World.Get(sky, "Sky", "time") + HOURS_A_SECOND * dt);
    }
}
