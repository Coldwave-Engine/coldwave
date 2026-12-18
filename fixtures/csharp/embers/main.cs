// Embers, in C#: turn and walk the hero round the arena, gather the eight embers, and keep
// clear of the two wardens, who come faster with every ember gathered. Caught three
// times, the game is lost. In play the camera follows behind the hero by itself: its
// `Follow` in arena.toml. On the title and the end the script circles it round the arena.
//
// The same game as main.luau, call for call where C# has the call.
using System;
using Coldwave;

[State]
public struct Game
{
    // 0 before the game is loaded; then one of the modes below.
    public int Mode;
    public double Yaw, Safe, Time, T;
    public int Gathered, Lives;
}

public static class Main
{
    const double WALK = 5, TURN = 160, JUMP = 5.5, GRAVITY = 14;
    const double CHASE = 2.2, HASTE = 0.25;
    const double START_X = 0, START_Z = 6, START_YAW = 180;
    const int EMBERS = 8;
    const int TITLE = 1, PLAY = 2, WON = 3, LOST = 4;

    static void Reset(ref Game g, int mode)
    {
        g.Mode = mode;
        g.Yaw = START_YAW;
        g.Gathered = 0;
        g.Lives = 3;
        g.Safe = 0;
        g.Time = 0;
        g.T = 0;
    }

    static void Words(string name, string text) => World.Set(World.Find(name), "Text", "text", text);

    static void ShowPanel(string title, string line, string button)
    {
        Words("panel_title", title);
        Words("panel_line", line);
        Words("panel_go", button);
        World.Set(World.Find("panel"), "Node", "shown", true);
    }

    static void Hud(ref Game g)
    {
        Words("count", "EMBERS " + g.Gathered + "/" + EMBERS);
        Words("lives", "LIVES " + g.Lives);
    }

    // The count and the lives are hidden on the title, and shown from the start of play.
    static void ShowHud(bool shown)
    {
        World.Set(World.Find("count"), "Node", "shown", shown);
        World.Set(World.Find("lives"), "Node", "shown", shown);
    }

    static double Fall(Thing mover, double dt)
    {
        if (World.GetBool(mover, "Mover", "grounded")) return 0;
        return Math.Max(World.Get(mover, "Mover", "vy") - GRAVITY * dt, -20);
    }

    // Puts a mover at a place on the ground, facing along a yaw in degrees.
    static void Put(Thing mover, double x, double z, double yaw)
    {
        var q = Quat.Turn(yaw, 0, 0);
        World.Place(mover, x, 0.8, z, q.X, q.Y, q.Z, q.W);
        World.Set(mover, "Mover", "vx", 0.0);
        World.Set(mover, "Mover", "vy", 0.0);
        World.Set(mover, "Mover", "vz", 0.0);
    }

    public static void OnScene(string scene, ref Game g)
    {
        if (g.Mode == 0) Reset(ref g, TITLE);
        Music.Play("sounds/dusk.wav", 0.5);
        Hud(ref g);
        Put(World.Find("hero"), START_X, START_Z, g.Yaw);
        ShowHud(g.Mode != TITLE);
        if (g.Mode == TITLE) ShowPanel("EMBERS", "GATHER THE EIGHT EMBERS. KEEP CLEAR OF THE WARDENS.", "START");
        else World.Set(World.Find("panel"), "Node", "shown", false);
    }

    // The camera off play (the title, the end): high over the walls, circling the arena
    // slowly, looking at its middle. When play starts, Follow takes it back and eases it
    // down behind the hero.
    static void Orbit(ref Game g)
    {
        Thing camera = World.Find("camera");
        World.Set(camera, "Follow", "of", "");
        double turn = Maths.Radians(g.T * 7);
        double x = Maths.Sin(turn) * 15, z = Maths.Cos(turn) * 15;
        var q = Quat.Look(x, 4.2, z + 3);
        World.Place(camera, x, 5.6, z, q.X, q.Y, q.Z, q.W);
    }

    // A mote of light rises from one ember every tenth of a second, from each in turn: the
    // `motes` thing, moved there, lets one go (its `Emitter` in arena.toml).
    static void Mote(ref Game g, double dt)
    {
        double before = Math.Floor((g.T - dt) * 10), now = Math.Floor(g.T * 10);
        if (now == before) return;
        Thing ember = World.Find("ember_" + ((long)now % EMBERS + 1));
        if (ember.Equals(Thing.None)) return;
        Thing motes = World.Find("motes");
        World.Set(motes, "Transform", "x", World.Get(ember, "Transform", "x"));
        World.Set(motes, "Transform", "y", World.Get(ember, "Transform", "y") + 0.2);
        World.Set(motes, "Transform", "z", World.Get(ember, "Transform", "z"));
        World.Emit(motes, 1);
    }

    // Visual history is a scene component, so reload/restore keeps it without touching Game.
    // At most six specks every 0.14 seconds, living 0.35 seconds: at most 18 alive.
    static void Footsteps(Thing hero, double dt)
    {
        bool grounded = World.GetBool(hero, "Mover", "grounded");
        double wait = Math.Max(0, World.Get(hero, "Footfall", "wait") - dt);
        bool landed = grounded && !World.GetBool(hero, "Footfall", "grounded");
        bool turning = grounded && Math.Abs(Input.Get("turn")) > 0.75 && Math.Abs(Input.Get("walk")) > 0.4;
        if (wait <= 0 && (landed || turning))
        {
            Thing specks = World.Find("foot_specks");
            World.Set(specks, "Transform", "x", World.Get(hero, "Transform", "x"));
            World.Set(specks, "Transform", "y", World.Get(hero, "Transform", "y") - 0.76);
            World.Set(specks, "Transform", "z", World.Get(hero, "Transform", "z"));
            World.Emit(specks, landed ? 6 : 2);
            wait = 0.14;
        }
        World.Set(hero, "Footfall", "grounded", grounded);
        World.Set(hero, "Footfall", "wait", wait);
    }

    static void Steer(Thing hero, ref Game g, double dt)
    {
        double yaw = g.Yaw - Input.Get("turn") * TURN * dt;
        // Luau's `%`: what is left over a floor, never negative here.
        g.Yaw = yaw - Math.Floor(yaw / 360) * 360;
        double turned = Maths.Radians(g.Yaw);
        double walk = Input.Get("walk") * WALK;
        double vy = Fall(hero, dt);
        if (World.GetBool(hero, "Mover", "grounded") && Input.Held("jump"))
        {
            vy = JUMP;
            Sound.Play("sounds/jump.wav", volume: 0.6);
        }
        World.Set(hero, "Mover", "vx", Maths.Sin(turned) * walk);
        World.Set(hero, "Mover", "vz", Maths.Cos(turned) * walk);
        World.Set(hero, "Mover", "vy", vy);
        var q = Quat.Turn(g.Yaw, 0, 0);
        World.Place(hero, World.Get(hero, "Transform", "x"), World.Get(hero, "Transform", "y"), World.Get(hero, "Transform", "z"), q.X, q.Y, q.Z, q.W);
    }

    static bool Chase(Thing hero, WardenColumns warden, ref Game g, double dt)
    {
        double hx = World.Get(hero, "Transform", "x"), hy = World.Get(hero, "Transform", "y"), hz = World.Get(hero, "Transform", "z");
        double speed = CHASE + HASTE * g.Gathered;
        bool caught = false;
        for (int row = 0; row < warden.Rows; row++)
        {
            Thing w = warden.Thing(row);
            double alpha = World.Get(w, "Opacity", "alpha");
            if (alpha < 1) World.Set(w, "Opacity", "alpha", Math.Min(1, alpha + dt * 2));
            double x = World.Get(w, "Transform", "x"), y = World.Get(w, "Transform", "y"), z = World.Get(w, "Transform", "z");
            double dx = hx - x, dz = hz - z;
            double far = Math.Sqrt(dx * dx + dz * dz);
            if (far > 0.01)
            {
                World.Set(w, "Mover", "vx", dx / far * speed);
                World.Set(w, "Mover", "vz", dz / far * speed);
                var q = Quat.Look(dx, 0, dz);
                World.Place(w, x, y, z, q.X, q.Y, q.Z, q.W);
            }
            World.Set(w, "Mover", "vy", Fall(w, dt));
            // It sees the hero when nothing stands between them within 12 metres, and growls,
            // heard from where it is, the moment it first does.
            Hit? hit = far < 12 ? Physics.Linecast(x, y + 0.5, z, hx, hy + 0.5, hz, ignore: w) : null;
            bool sees = hit.HasValue && hit.Value.Thing.Equals(hero);
            if (sees && !World.GetBool(w, "Warden", "sees")) Sound.Play("sounds/growl.wav", at: w, volume: 0.55);
            World.Set(w, "Warden", "sees", sees);
            if (far < 0.9 && Math.Abs(hy - y) < 1.4) caught = true;
        }
        return caught;
    }

    static void Caught(Thing hero, WardenColumns warden, ref Game g)
    {
        g.Lives -= 1;
        g.Safe = 1.5;
        Hud(ref g);
        if (g.Lives <= 0)
        {
            g.Mode = LOST;
            Sound.Play("sounds/lose.wav", volume: 0.8);
            ShowPanel("CAUGHT", "THE WARDENS HAVE YOU. " + g.Gathered + " OF " + EMBERS + " EMBERS GATHERED.", "AGAIN");
            return;
        }
        Sound.Play("sounds/hurt.wav", volume: 0.8);
        g.Yaw = START_YAW;
        Put(hero, START_X, START_Z, START_YAW);
        for (int row = 0; row < warden.Rows; row++)
            Put(warden.Thing(row), warden.HomeX[row], warden.HomeZ[row], 0);
    }

    // A gathered ember bursts into sparks where it was: the `sparks` thing, moved there,
    // lets thirty-two go (its `Emitter` in arena.toml says how they look).
    static void Spark(Thing ember)
    {
        Thing sparks = World.Find("sparks");
        double x = World.Get(ember, "Transform", "x"), y = World.Get(ember, "Transform", "y"), z = World.Get(ember, "Transform", "z");
        World.Set(sparks, "Transform", "x", x);
        World.Set(sparks, "Transform", "y", y);
        World.Set(sparks, "Transform", "z", z);
        World.Emit(sparks, 32);
    }

    static void Gather(Thing hero, ref Game g)
    {
        int count = Events.Count("sensor_enter");
        for (int at = 0; at < count; at++)
        {
            Event touch = Events.At("sensor_enter", at);
            if (touch.Other.Equals(hero) && World.Has(touch.Thing, "Ember"))
            {
                Spark(touch.Thing);
                Sound.Play("sounds/ember.wav", at: touch.Thing, volume: 0.7, vary: 0.05);
                World.Despawn(touch.Thing);
                g.Gathered += 1;
                Hud(ref g);
            }
        }
        if (g.Gathered >= EMBERS)
        {
            g.Mode = WON;
            Sound.Play("sounds/win.wav", volume: 0.8);
            string time = g.Time.ToString("F1", System.Globalization.CultureInfo.InvariantCulture);
            string left = g.Lives == 1 ? "1 LIFE" : g.Lives + " LIVES";
            ShowPanel("ALL EIGHT", "GATHERED IN " + time + " SECONDS WITH " + left + " LEFT.", "AGAIN");
        }
    }

    public static void Step(float dt, WardenColumns warden, GlowColumns glow, MoverColumns mover, ref Game g)
    {
        Thing hero = World.Find("hero");
        g.T += dt;
        if (g.Mode != PLAY) Orbit(ref g);
        Mote(ref g, dt);

        // The embers' stones turn and bob above their sensors.
        for (int row = 0; row < glow.Rows; row++)
        {
            var q = Quat.Turn(g.T * 90, 0, 0);
            World.Place(glow.Thing(row), 0, Maths.Sin(g.T * 3) * 0.1, 0, q.X, q.Y, q.Z, q.W);
        }

        int goes = Events.Count("go");
        for (int at = 0; at < goes; at++)
        {
            if (g.Mode == TITLE)
            {
                g.Mode = PLAY;
                World.Set(World.Find("panel"), "Node", "shown", false);
                World.Set(World.Find("camera"), "Follow", "of", "hero");
                ShowHud(true);
                Sound.Play("sounds/start.wav", volume: 0.7);
            }
            else if (g.Mode == WON || g.Mode == LOST)
            {
                Reset(ref g, PLAY);
                Sound.Play("sounds/start.wav", volume: 0.7);
                Scene.Load("arena.toml");
            }
        }

        if (g.Mode == PLAY)
        {
            g.Time += dt;
            Footsteps(hero, dt);
            Steer(hero, ref g, dt);
            g.Safe = Math.Max(0, g.Safe - dt);
            if (Chase(hero, warden, ref g, dt) && g.Safe <= 0) Caught(hero, warden, ref g);
            if (g.Mode == PLAY) Gather(hero, ref g);
        }
        else
        {
            // Off play, everything stands where it is but still falls.
            for (int row = 0; row < mover.Rows; row++)
            {
                Thing m = mover.Thing(row);
                World.Set(m, "Mover", "vx", 0.0);
                World.Set(m, "Mover", "vz", 0.0);
                World.Set(m, "Mover", "vy", Fall(m, dt));
            }
        }

    }
}
