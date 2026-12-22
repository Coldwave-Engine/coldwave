// A ball crosses the frame and back. Each bounce plays the blip at the ball's place
// (left or right of the camera) with its pitch varied by up to a tenth; the varied pitch
// comes from the game's seeded random, so a recording sounds the same every time. On a
// phone the hand feels it too. The sounds example's bounce.luau, call for call.
using System;
using Coldwave;

[State]
public struct Ball
{
    public double Vx;
}

public static class Bounce
{
    public static void OnScene(string name, ref Ball b)
    {
        if (b.Vx == 0) b.Vx = 120;
        Music.Play("sounds/hum.wav", volume: 0.4);
    }

    public static void Step(float dt, ref Ball b)
    {
        Thing ball = World.Find("ball");
        double x = World.Get(ball, "Transform", "x") + b.Vx * dt;
        if (x < 8 || x > 312)
        {
            b.Vx = -b.Vx;
            x = Math.Clamp(x, 8, 312);
            Sound.Play("sounds/blip.wav", volume: 0.8, vary: 0.1, at: ball);
            Haptic.Play("light");
        }
        World.Set(ball, "Transform", "x", x);
    }
}
