// Drives the car by the step: what a player's keys would write into `Vehicle`. The same
// as fixtures/wheels/drive.luau, call for call.
using System;
using Coldwave;

public static class Drive
{
    // From which step on the driver does what: forward, right, brake, handbrake. It pulls
    // away, weaves four times, goes straight at the ramp, and brakes once it has landed.
    static readonly double[][] Plan =
    {
        new double[] { 30, 0.6, 0, 0, 0 },
        new double[] { 150, 0.3, 0.5, 0, 0 },
        new double[] { 180, 0.3, -0.5, 0, 0 },
        new double[] { 240, 0.3, 0.5, 0, 0 },
        new double[] { 300, 0.3, -0.5, 0, 0 },
        new double[] { 330, 0.8, 0, 0, 0 },
        new double[] { 470, 0, 0, 1, 0 },
    };

    public static void Step(float dt)
    {
        Thing car = World.Find("car"), tally = World.Find("tally");
        double at = World.Get(tally, "Tally", "step");
        World.Set(tally, "Tally", "step", at + 1);
        foreach (double[] leg in Plan)
        {
            if (at != leg[0]) continue;
            World.Set(car, "Vehicle", "forward", leg[1]);
            World.Set(car, "Vehicle", "right", leg[2]);
            World.Set(car, "Vehicle", "brake", leg[3]);
            World.Set(car, "Vehicle", "handbrake", leg[4]);
        }
        // Counted once it stands on its springs: it is put down a little above the floor.
        double touching = at > 30 ? World.Get(car, "Vehicle", "touching") : 4;
        World.Set(tally, "Tally", "least", Math.Min(World.Get(tally, "Tally", "least"), touching));
        if (touching == 0) World.Set(tally, "Tally", "flown", World.Get(tally, "Tally", "flown") + 1);
        double heights = 0;
        foreach (Wheel wheel in Physics.Wheels(car)!) heights += wheel.Y;
        World.Set(tally, "Tally", "heights", World.Get(tally, "Tally", "heights") + heights);
    }
}
