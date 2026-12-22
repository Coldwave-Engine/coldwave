// What a step asks of the engine, each call of the engine's library once and some in
// each of their forms: `calls.ir` is this file as the walk writes it, and `calls.mjs`
// runs its module with a stand-in for the engine that writes every call down.
using Coldwave;
[State]
public struct Game { public int Turns; public Thing Hero; public double Drawn; }
[FusionCompile]
public static class Asks
{
    const string Hit = "sounds/hit.wav";

    static int Kind(int turn)
    {
        switch (turn % 4)
        {
            case 0: return 10;
            case 1:
            case 2:
                {
                    int twice = turn * 2;
                    return twice;
                }
            default: break;
        }
        return -1;
    }

    public static void Step(float dt, ref Game game, BodyColumns body)
    {
        game.Turns++;
        Thing hero = World.Find("hero");
        if (hero != game.Hero) game.Hero = hero;
        if (World.Has(hero, "Body")) World.Set(hero, "Body", "x", World.Get(hero, "Body", "x") + Maths.Sin(game.Turns) * dt);
        bool on = World.GetBool(hero, "Flag", "on");
        World.Set(hero, "Flag", "on", !on);
        World.Set(hero, "Text", "text", "SCORE");
        Thing made = World.Spawn("Body", "Flag", name: "shot");
        Thing bare = World.Spawn("Body");
        World.Send("fired", made);
        World.Send("scored", hero, 2.5);
        World.Send("armed", Thing.None, true);
        World.Send("said", made, "hello");
        if (!World.Despawn(bare)) World.Print("gone already");
        game.Drawn += World.Random() + World.Random(6) + World.Random(2, 4);
        Thing burst = World.Emit(hero, 3);
        Thing tween = World.Tween(hero, "Body", "x", 4, 0.5, done: "landed", from: 1.5);
        World.Tween(hero, "Body", "vx", 2, 1);
        Thing timer = World.Timer(2, "ring", loop: true);
        World.Play(hero, "run");
        World.Play(hero, "walk", 0.25);
        World.Place(made, 1, 2, 3, 0, 0, 0, 1);
        Placement at = World.Placed(hero);
        Placement joint = World.Bone(hero, "hand");
        float move = Input.Get("move_x") + Input.Get("move_x", 1);
        if (Input.Held("fire") || Input.JustPressed("jump") || Input.JustReleased("jump", 1)) Input.Capture(0);
        if (Input.Captured(0)) Input.Capture(0, false);
        double jump = Tuning.Get("jump");
        Sound.Play(Hit);
        Sound.Play(Hit, 0.5, 1.5, 0.1, hero, near: 2);
        Sound.Play(Hit, x: at.X);
        Sound.Volume(0.75);
        Sound.Effects(0.5); Sound.Mono(true);
        Music.Play("music/theme.ogg", crossfade: 2);
        Music.Volume(0.5, 1);
        Music.Pause();
        Music.Resume();
        Music.Stop(0.5);
        if (Scene.Loaded(at.X, at.Z)) Scene.Hold(1, 2, false);
        var (width, height) = Frame.Size();
        var safe = Frame.Safe();
        Frame.Background(0x102030);
        var seen = Screen.Project(hero, at.X, at.Y, joint.Z);
        var ray = Screen.Ray(hero, seen.X, seen.Y);
        Hit? flat = Physics.Linecast(0, 0, move, jump);
        Hit? deep = Physics.Linecast(0, 0, 0, ray.Dx, ray.Dy, ray.Dz, 3, hero);
        if (flat is { } met && deep.HasValue) World.Set(met.Thing, "Body", "x", met.Fraction + deep.Value.Nx + width + height + safe.Left);
        double turned = Maths.Atan2(move, jump) + Maths.Pow(2, dt) + Maths.Cbrt(8) + Maths.Log10(100);
        for (int i = 0; i < body.Rows; i++) body.X[i] += body.Vx[i] * dt + (float)turned;
        if (Kind(game.Turns) == 10 && burst != tween && timer != Thing.None) Scene.Load("next.toml");
        Haptic.Play("heavy");
        Haptic.On(!Haptic.On());
    }
}
