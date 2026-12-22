// Fusion's: it asks the engine while its step runs. It finds a thing by name, reads input
// and a tuning value, moves the hero through its columns and asks the world for what it
// just wrote, makes shots and sets their fields, sends events, removes old shots, draws
// from the game's random source, plays a sound at a thing, buzzes with it where the game's
// haptics are on, and starts a timer and a tween.
using Coldwave;

[State]
public struct Spawner
{
    public int Steps;
    public Thing Last;
    public double Swing;
}

[FusionCompile]
public static class Spawn
{
    const int Old = 40;

    public static void Step(float dt, ref Spawner kept, ShotColumns shot, TransformColumns transform)
    {
        kept.Steps++;
        Thing hero = World.Find("hero");
        int row = transform.Row(hero);
        if (row >= 0) transform.X[row] += Input.Get("move") * (float)Tuning.Get("speed") * dt;
        // What the world says the hero's place is, with what the line above wrote.
        double x = World.Get(hero, "Transform", "x");
        for (int i = 0; i < shot.Rows; i++)
        {
            int at = transform.Row(shot.Thing(i));
            if (at >= 0) transform.X[at] += shot.Vx[i] * dt;
            shot.Age[i]++;
            if (shot.Age[i] == Old)
            {
                shot.Live[i] = false;
                World.Send("gone", shot.Thing(i), (double)shot.Age[i]);
                if (!World.Despawn(shot.Thing(i))) World.Send("twice");
            }
        }
        if (Input.JustPressed("fire") || kept.Steps % 16 == 0)
        {
            Thing made = World.Spawn("Transform", "Shot");
            World.Set(made, "Transform", "x", x);
            World.Set(made, "Transform", "y", 10 + World.Random(5));
            World.Set(made, "Shot", "vx", 30 + 60 * World.Random());
            World.Set(made, "Shot", "live", true);
            World.Send("fired", made, x);
            Sound.Play("sounds/hit.wav", 0.5, vary: 0.2, at: hero);
            if (Haptic.On()) Haptic.Play("light");
            kept.Last = made;
        }
        kept.Swing += Maths.Sin(kept.Steps * 0.1) * Maths.Pow(2, dt);
        switch (kept.Steps % 50)
        {
            case 10:
                World.Timer(0.5, "ring", hero);
                break;
            case 25:
                World.Tween(hero, "Transform", "y", 40, 0.25, loop: "pingpong");
                break;
            default:
                break;
        }
    }
}
