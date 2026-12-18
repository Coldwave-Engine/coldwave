// Vigil, in C#: keep the lamp lit through five waves.
//
// The same game as fixtures/arena/main.luau, line for line where it can be: the same calls
// in the same order, so the same world. What Luau keeps in lists in `state` (the foes, the
// sparks, the embers, the specks, the puffs) is here kept in the world, on each thing, in
// its `Mote` component; at the start of a step the lists are read back from it in the
// order they were made, and at the end each is written to it. What else must be
// remembered is in the [State] struct. So a reload or a rollback loses nothing, and the
// static lists below are only this step's work: they are built again every step.
using System;
using System.Collections.Generic;
using Coldwave;

[State]
public struct Vigil
{
    // 0 before the game is loaded; then one of the modes below.
    public int Mode, Wait, T;
    public bool Shine;
    public Thing Hero, Light;
    public double X, Y;
    public int Face, Safe, Cool, Walked;
    public int Wave, Moths, Wasps, Next, Rest, Lives, Score, Shake, Banner, Steps, Prompt;
    // How many things that move were made: each one's place in its list.
    public int Made;
}

/// One thing that moves, as Luau's lists hold one.
sealed class Mote
{
    public Thing E;
    public int Row = -1, Order, Kind, Mode, Hp, Flash, T, Life, Whole;
    public double X, Y, Dx, Dy;
}

public static class Main
{
    const double LEFT = 24, RIGHT = 456, BOTTOM = 24, TOP = 228;
    const string THINGS = "art/things.png", FOES = "art/foes.png", GLOW = "art/glow.png";
    const int WAVES = 5;
    const double WALK = 1.75, SPARK_SPEED = 4.5, DIAGONAL = 0.7071;

    const int TITLE = 1, PLAY = 2, OVER = 3, WIN = 4;
    static readonly string[] Modes = { "", "title", "play", "over", "win" };
    const int MOTH = 1, WASP = 2, SPARK = 3, EMBER = 4, SPECK = 5, PUFF = 6;
    const int SEEK = 1, AIM = 2, DASH = 3, REST = 4;
    static readonly string[] Prompts = { "", "PRESS SPACE", "SPACE to try again", "SPACE to play again" };

    static readonly List<Mote> foes = new(), sparks = new(), embers = new(), bits = new(), puffs = new();

    // Small things --------------------------------------------------------------------

    static double Clamp(double value, double low, double high) => Math.Max(low, Math.Min(high, value));
    static double Round(double value) => Math.Floor(value + 0.5);
    static bool Overlap(double ax, double ay, double ahw, double ahh, double bx, double by, double bhw, double bhh)
        => Math.Abs(ax - bx) < ahw + bhw && Math.Abs(ay - by) < ahh + bhh;

    // A sprite showing the 16 by 16 cell of things.png at (sx, sy), with the components named.
    static Thing Sprite(double x, double y, int sx, int sy, int layer, string? a = null, string? b = null, string? c = null, string? name = null)
    {
        Thing e = World.Spawn("Transform", "Sprite", a, b, c, name: name);
        World.Set(e, "Transform", "x", x);
        World.Set(e, "Transform", "y", y);
        World.Set(e, "Sprite", "image", THINGS);
        World.Set(e, "Sprite", "src_x", sx);
        World.Set(e, "Sprite", "src_y", sy);
        World.Set(e, "Sprite", "src_w", 16);
        World.Set(e, "Sprite", "src_h", 16);
        World.Set(e, "Sprite", "layer", layer);
        return e;
    }

    // A foe, or the puff one leaves: the 24 by 24 cell of foes.png in column `cell`.
    static Thing Big(double x, double y, int cell, int layer, string kind)
    {
        Thing e = World.Spawn(kind, "Transform", "Sprite", "Mote");
        World.Set(e, "Transform", "x", x);
        World.Set(e, "Transform", "y", y);
        World.Set(e, "Sprite", "image", FOES);
        World.Set(e, "Sprite", "src_x", cell * 24);
        World.Set(e, "Sprite", "src_y", 0);
        World.Set(e, "Sprite", "src_w", 24);
        World.Set(e, "Sprite", "src_h", 24);
        World.Set(e, "Sprite", "layer", layer);
        return e;
    }

    static void Place(Thing e, double x, double y)
    {
        World.Set(e, "Transform", "x", x);
        World.Set(e, "Transform", "y", y);
    }

    static void Words(string name, string text) => World.Set(World.Find(name), "Text", "text", text);

    // How far it is from one point to another, and the way there as a step of length 1.
    static (double Far, double Dx, double Dy) Toward(double x, double y, double toX, double toY)
    {
        double dx = toX - x, dy = toY - y;
        double far = Math.Sqrt(dx * dx + dy * dy);
        if (far < 0.001) return (0, 1, 0);
        return (far, dx / far, dy / far);
    }

    static Mote Add(List<Mote> list, ref Vigil v, Thing e, int kind)
    {
        var mote = new Mote { E = e, Kind = kind, Order = v.Made++ };
        list.Add(mote);
        return mote;
    }

    // A speck that flies and fades.
    static void Bit(ref Vigil v, double x, double y, double vx, double vy, int life, int color)
    {
        if (bits.Count >= 40) return;
        Thing e = World.Spawn("Speck", "Opacity", "Transform", "Rect", "Mote");
        World.Set(e, "Transform", "x", x);
        World.Set(e, "Transform", "y", y);
        World.Set(e, "Rect", "w", 3);
        World.Set(e, "Rect", "h", 3);
        World.Set(e, "Rect", "color", color);
        World.Set(e, "Rect", "layer", 6);
        Mote bit = Add(bits, ref v, e, SPECK);
        (bit.X, bit.Y, bit.Dx, bit.Dy, bit.Life, bit.Whole) = (x, y, vx, vy, life, life);
    }

    static void Burst(ref Vigil v, double x, double y, int count, int color)
    {
        for (int i = 0; i < count; i++)
        {
            double vx = (World.Random(41) - 21) / 14.0;
            double vy = (World.Random(41) - 21) / 14.0;
            int life = 14 + World.Random(12);
            Bit(ref v, x, y, vx, vy, life, color);
        }
    }

    // A new game ------------------------------------------------------------------------

    // Fills the struct and spawns the keeper. The scene is as its file has it: at the
    // start, and again after Scene.Load put it back.
    static void Build(ref Vigil v)
    {
        v.Hero = Sprite(240, 120, 0, 0, 5, "Opacity", name: "keeper");
        v.Light = World.Spawn("Transform", "Sprite", "Opacity", name: "lamp");
        Place(v.Light, 240, 120);
        World.Set(v.Light, "Sprite", "image", GLOW);
        World.Set(v.Light, "Sprite", "w", 128);
        World.Set(v.Light, "Sprite", "h", 128);
        World.Set(v.Light, "Sprite", "layer", 1);
        World.Set(v.Light, "Opacity", "alpha", 0.8);
        (v.X, v.Y, v.Face, v.Safe, v.Cool, v.Walked) = (240, 120, 1, 0, 0, 0);
        foes.Clear(); sparks.Clear(); embers.Clear(); bits.Clear(); puffs.Clear();
        (v.Wave, v.Moths, v.Wasps, v.Next, v.Rest) = (0, 0, 0, 0, 50);
        (v.Lives, v.Score, v.Shake, v.Banner, v.Steps) = (3, 0, 0, 0, 0);
    }

    static void Screen(ref Vigil v, bool shade, string banner, int size, string line, int prompt, string help)
    {
        World.Set(World.Find("shade"), "Opacity", "alpha", shade ? 1 : 0);
        World.Set(World.Find("banner"), "Text", "size", size);
        World.Set(World.Find("banner"), "Opacity", "alpha", 1);
        Words("banner", banner);
        Words("line", line);
        Words("help", help);
        v.Prompt = prompt;
    }

    static void Enter(ref Vigil v, int mode)
    {
        (v.Mode, v.Wait) = (mode, 0);
        if (mode == TITLE)
            Screen(ref v, true, "VIGIL", 10, "Moths come for the lamp.\nKeep it lit till dawn.", 1, "WALK: ARROWS OR WASD     SHINE: HOLD SPACE");
        else if (mode == PLAY)
            Screen(ref v, false, "", 4, "", 0, "");
        else if (mode == OVER)
            Screen(ref v, true, "THE LAMP\nWENT OUT", 4, $"SCORE {v.Score}     WAVE {v.Wave}", 2, "");
        else if (mode == WIN)
        {
            v.Score += v.Lives * 200;
            Screen(ref v, true, "DAWN", 10, $"SCORE {v.Score}", 3, "");
        }
    }

    // The waves -------------------------------------------------------------------------

    static void StartWave(ref Vigil v)
    {
        v.Wave += 1;
        (v.Moths, v.Wasps) = (4 + v.Wave * 4, (v.Wave - 1) * 2);
        (v.Next, v.Banner) = (40, 110);
        World.Set(World.Find("banner"), "Text", "size", 4);
        Words("banner", $"WAVE {v.Wave}");
        Sound.Play("sounds/wave.wav");
    }

    // One more comes in over a wall, never right beside the keeper.
    static void Arrive(ref Vigil v)
    {
        int side = World.Random(4);
        double x = World.Random((int)LEFT, (int)RIGHT), y = World.Random((int)BOTTOM, (int)TOP);
        if (side == 1) y = TOP;
        else if (side == 2) y = BOTTOM;
        else if (side == 3) x = LEFT;
        else x = RIGHT;
        if (Math.Abs(x - v.X) < 110 && Math.Abs(y - v.Y) < 110) (x, y) = (LEFT + RIGHT - x, BOTTOM + TOP - y);
        bool wasp = v.Wasps > 0 && (v.Moths == 0 || World.Random(3) == 1);
        if (wasp)
        {
            v.Wasps -= 1;
            Mote foe = Add(foes, ref v, Big(x, y, 2, 4, "Wasp"), WASP);
            (foe.X, foe.Y, foe.Hp, foe.Mode) = (x, y, 2, SEEK);
        }
        else
        {
            v.Moths -= 1;
            Mote foe = Add(foes, ref v, Big(x, y, 0, 4, "Moth"), MOTH);
            (foe.X, foe.Y, foe.Hp, foe.T) = (x, y, 1, World.Random(0, 20));
        }
    }

    static void Hurt(ref Vigil v)
    {
        if (v.Safe > 0) return;
        v.Lives -= 1;
        (v.Safe, v.Shake) = (100, 14);
        Sound.Play("sounds/hurt.wav");
        Burst(ref v, v.X, v.Y, 10, 0xf2364b);
        if (v.Lives == 0)
        {
            Music.Stop();
            Sound.Play("sounds/over.wav");
            Enter(ref v, OVER);
        }
    }

    static void Remove(List<Mote> list, int at)
    {
        World.Despawn(list[at].E);
        list.RemoveAt(at);
    }

    // A step of play --------------------------------------------------------------------

    static void FoesMove(ref Vigil v)
    {
        double pace = 0.55 + v.Wave * 0.07;
        for (int at = foes.Count - 1; at >= 0; at--)
        {
            Mote foe = foes[at];
            foe.T += 1;
            var (far, dx, dy) = Toward(foe.X, foe.Y, v.X, v.Y);
            if (foe.Kind == MOTH)
            {
                foe.X += dx * pace;
                foe.Y += dy * pace;
            }
            else if (foe.Mode == SEEK)
            {
                foe.X += dx * 0.9;
                foe.Y += dy * 0.9;
                if (far < 120)
                {
                    (foe.Mode, foe.T) = (AIM, 0);
                    Sound.Play("sounds/buzz.wav");
                }
            }
            else if (foe.Mode == AIM)
            {
                // It hangs there and reddens: the keeper has this long to step aside.
                if (foe.T >= 42) (foe.Mode, foe.T, foe.Dx, foe.Dy) = (DASH, 0, dx, dy);
            }
            else if (foe.Mode == DASH)
            {
                foe.X += foe.Dx * 3.2;
                foe.Y += foe.Dy * 3.2;
                bool outside = foe.X < LEFT || foe.X > RIGHT || foe.Y < BOTTOM || foe.Y > TOP;
                if (outside || foe.T >= 55)
                {
                    (foe.X, foe.Y) = (Clamp(foe.X, LEFT, RIGHT), Clamp(foe.Y, BOTTOM, TOP));
                    (foe.Mode, foe.T) = (REST, 0);
                }
            }
            else if (foe.T >= 35)
                (foe.Mode, foe.T) = (SEEK, 0);
            if (v.Mode == PLAY && Overlap(foe.X, foe.Y, 5, 5, v.X, v.Y, 4, 5))
            {
                if (v.Safe == 0)
                {
                    Burst(ref v, foe.X, foe.Y, 6, 0xb39ae0);
                    Remove(foes, at);
                }
                Hurt(ref v);
            }
        }
    }

    static void Shine(ref Vigil v, bool held)
    {
        v.Cool = Math.Max(0, v.Cool - 1);
        if (!held || v.Cool > 0 || foes.Count == 0) return;
        double best = 1e9, bestDx = 0, bestDy = 1;
        foreach (Mote foe in foes)
        {
            var (far, dx, dy) = Toward(v.X, v.Y, foe.X, foe.Y);
            if (far < best) (best, bestDx, bestDy) = (far, dx, dy);
        }
        v.Cool = 9;
        Thing e = World.Spawn("Spark", "Transform", "Sprite", "Mote");
        Place(e, v.X, v.Y);
        World.Set(e, "Sprite", "image", THINGS);
        World.Set(e, "Sprite", "src_x", 4);
        World.Set(e, "Sprite", "src_y", 20);
        World.Set(e, "Sprite", "src_w", 8);
        World.Set(e, "Sprite", "src_h", 8);
        World.Set(e, "Sprite", "layer", 6);
        Mote spark = Add(sparks, ref v, e, SPARK);
        (spark.X, spark.Y, spark.Dx, spark.Dy, spark.Life) = (v.X, v.Y, bestDx * SPARK_SPEED, bestDy * SPARK_SPEED, 60);
        Sound.Play("sounds/spark.wav", volume: 0.5);
    }

    static void SparksFly(ref Vigil v)
    {
        for (int at = sparks.Count - 1; at >= 0; at--)
        {
            Mote spark = sparks[at];
            spark.X += spark.Dx;
            spark.Y += spark.Dy;
            spark.Life -= 1;
            bool gone = spark.Life <= 0 || spark.X < LEFT - 8 || spark.X > RIGHT + 8 || spark.Y < BOTTOM - 8 || spark.Y > TOP + 8;
            for (int foeAt = foes.Count - 1; foeAt >= 0; foeAt--)
            {
                Mote foe = foes[foeAt];
                if (gone || !Overlap(spark.X, spark.Y, 3, 3, foe.X, foe.Y, 7, 7)) continue;
                gone = true;
                foe.Hp -= 1;
                foe.Flash = 5;
                Burst(ref v, spark.X, spark.Y, 3, 0xfff2c2);
                if (foe.Hp > 0) continue;
                v.Score += foe.Kind == WASP ? 30 : 10;
                Sound.Play("sounds/pop.wav", volume: 0.7);
                Burst(ref v, foe.X, foe.Y, 8, foe.Kind == WASP ? 0xf2364b : 0xb39ae0);
                if (World.Random(4) == 1)
                {
                    Mote ember = Add(embers, ref v, Sprite(foe.X, foe.Y, 16, 16, 3, "Opacity", "Ember", "Mote"), EMBER);
                    (ember.X, ember.Y, ember.Life) = (foe.X, foe.Y, 420);
                }
                // Where it was, a ring of dust opens and is gone.
                Mote puff = Add(puffs, ref v, Big(Round(foe.X), Round(foe.Y), 4, 5, "Puff"), PUFF);
                puff.Life = 10;
                Remove(foes, foeAt);
            }
            if (gone) Remove(sparks, at);
        }
    }

    static void EmbersWait(ref Vigil v)
    {
        for (int at = embers.Count - 1; at >= 0; at--)
        {
            Mote ember = embers[at];
            ember.Life -= 1;
            if (Overlap(ember.X, ember.Y, 6, 6, v.X, v.Y, 6, 7))
            {
                v.Score += 50;
                Sound.Play("sounds/ember.wav");
                Burst(ref v, ember.X, ember.Y, 6, 0xffd86b);
                Remove(embers, at);
            }
            else if (ember.Life <= 0)
                Remove(embers, at);
        }
    }

    static void Play(ref Vigil v)
    {
        v.Steps += 1;
        double mx = Input.Get("move_x"), my = Input.Get("move_y");
        if (mx != 0 && my != 0) (mx, my) = (mx * DIAGONAL, my * DIAGONAL);
        v.X = Clamp(v.X + mx * WALK, LEFT, RIGHT);
        v.Y = Clamp(v.Y + my * WALK, BOTTOM, TOP);
        if (mx != 0 || my != 0)
        {
            v.Walked += 1;
            v.Face = mx < 0 ? -1 : mx > 0 ? 1 : v.Face;
        }
        v.Safe = Math.Max(0, v.Safe - 1);

        // The wave: one arrives every so often; when all are gone the next is called.
        if (v.Rest > 0)
        {
            v.Rest -= 1;
            if (v.Rest == 0) StartWave(ref v);
        }
        else if (v.Moths + v.Wasps > 0)
        {
            v.Next -= 1;
            if (v.Next <= 0)
            {
                Arrive(ref v);
                v.Next = Math.Max(16, 46 - v.Wave * 6);
            }
        }
        else if (foes.Count == 0)
        {
            v.Score += v.Wave * 100;
            if (v.Wave == WAVES)
            {
                Music.Stop();
                Sound.Play("sounds/dawn.wav");
                Enter(ref v, WIN);
                return;
            }
            v.Rest = 100;
        }

        Shine(ref v, Input.Held("shine"));
        SparksFly(ref v);
        FoesMove(ref v);
        if (v.Mode == PLAY) EmbersWait(ref v);
    }

    // What is seen ----------------------------------------------------------------------

    static void Draw(ref Vigil v)
    {
        int t = v.T;
        // The keeper: two frames of walking, turned the way it goes, flickering when stung.
        Place(v.Hero, Round(v.X), Round(v.Y));
        World.Set(v.Hero, "Sprite", "src_x", v.Walked / 8 % 2 == 1 ? 16 : 0);
        World.Set(v.Hero, "Sprite", "flip_x", v.Face < 0);
        World.Set(v.Hero, "Opacity", "alpha", v.Safe > 0 && t % 6 < 3 ? 0.25 : 1);
        Place(v.Light, Round(v.X), Round(v.Y));
        World.Set(v.Light, "Opacity", "alpha", v.Mode == OVER ? 0 : t % 40 < 20 ? 0.8 : 0.7);

        foreach (Mote foe in foes)
        {
            Place(foe.E, Round(foe.X), Round(foe.Y));
            int flap = foe.Kind == MOTH ? foe.T / 8 % 2 * 24 : 48 + foe.T / 3 % 2 * 24;
            World.Set(foe.E, "Sprite", "src_x", flap);
            // For a moment after a spark lands the foe is its own shape in white.
            foe.Flash = Math.Max(0, foe.Flash - 1);
            World.Set(foe.E, "Sprite", "src_y", foe.Flash > 0 ? 24 : 0);
            if (foe.Kind == WASP)
                World.Set(foe.E, "Sprite", "tint", foe.Mode == AIM && foe.T % 8 < 4 ? 0xff8080 : 0xffffff);
        }
        foreach (Mote spark in sparks) Place(spark.E, Round(spark.X), Round(spark.Y));
        for (int at = puffs.Count - 1; at >= 0; at--)
        {
            Mote puff = puffs[at];
            puff.Life -= 1;
            if (puff.Life <= 0) Remove(puffs, at);
            else if (puff.Life == 5) World.Set(puff.E, "Sprite", "src_x", 120);
        }
        foreach (Mote ember in embers)
        {
            World.Set(ember.E, "Sprite", "src_x", t / 10 % 2 == 0 ? 16 : 32);
            // In its last two seconds an ember blinks: take it now or lose it.
            World.Set(ember.E, "Opacity", "alpha", ember.Life < 120 && t % 10 < 5 ? 0.3 : 1);
        }
        for (int at = bits.Count - 1; at >= 0; at--)
        {
            Mote speck = bits[at];
            speck.X += speck.Dx;
            speck.Y += speck.Dy;
            speck.Life -= 1;
            if (speck.Life <= 0) Remove(bits, at);
            else
            {
                Place(speck.E, Round(speck.X), Round(speck.Y));
                // Fading in quarters keeps the picture the same on every machine.
                World.Set(speck.E, "Opacity", "alpha", Math.Ceiling((double)speck.Life / speck.Whole * 4) / 4);
            }
        }

        // A sting shakes the yard.
        v.Shake = Math.Max(0, v.Shake - 1);
        int by = v.Shake > 0 ? (t % 4 < 2 ? 2 : -2) : 0;
        World.Set(World.Find("camera"), "Transform", "x", 240 + by);

        // The top line of the frame.
        bool playing = v.Mode != TITLE;
        Words("hud_score", playing ? v.Score.ToString("D5") : "");
        Words("hud_wave", playing && v.Wave > 0 ? $"WAVE {v.Wave} OF {WAVES}" : "");
        for (int at = 1; at <= 3; at++)
        {
            Thing heart = World.Find("heart" + at);
            World.Set(heart, "Opacity", "alpha", playing ? 1 : 0);
            World.Set(heart, "Sprite", "src_x", at <= v.Lives ? 48 : 64);
        }
        // "WAVE 2" comes up over the yard and fades away.
        if (v.Mode == PLAY)
        {
            v.Banner = Math.Max(0, v.Banner - 1);
            World.Set(World.Find("banner"), "Opacity", "alpha", Math.Min(4, Math.Ceiling(v.Banner / 8.0)) / 4);
        }
        Words("prompt", v.Prompt != 0 && t % 60 < 40 ? Prompts[v.Prompt] : "");

        Thing game = World.Find("game");
        World.Set(game, "Game", "mode", Modes[v.Mode]);
        World.Set(game, "Game", "wave", v.Wave);
        World.Set(game, "Game", "score", v.Score);
        World.Set(game, "Game", "lives", v.Lives);
        World.Set(game, "Game", "foes", foes.Count);
        World.Set(game, "Game", "steps", v.Steps);
    }

    // The lists, from the world and back -------------------------------------------------

    static double Number(int hi, int lo) => BitConverter.Int64BitsToDouble(((long)hi << 32) | (uint)lo);

    static void Read(MoteColumns mote)
    {
        foes.Clear(); sparks.Clear(); embers.Clear(); bits.Clear(); puffs.Clear();
        var all = new List<Mote>();
        for (int row = 0; row < mote.Rows; row++)
            all.Add(new Mote
            {
                E = mote.Thing(row), Row = row, Order = mote.Order[row], Kind = mote.Kind[row], Mode = mote.Mode[row],
                Hp = mote.Hp[row], Flash = mote.Flash[row], T = mote.T[row], Life = mote.Life[row], Whole = mote.Whole[row],
                X = Number(mote.XHi[row], mote.XLo[row]), Y = Number(mote.YHi[row], mote.YLo[row]),
                Dx = Number(mote.DxHi[row], mote.DxLo[row]), Dy = Number(mote.DyHi[row], mote.DyLo[row]),
            });
        all.Sort((a, b) => a.Order.CompareTo(b.Order));
        foreach (Mote one in all)
            (one.Kind switch { MOTH or WASP => foes, SPARK => sparks, EMBER => embers, SPECK => bits, _ => puffs }).Add(one);
    }

    static void Write(MoteColumns mote, Mote one)
    {
        long x = BitConverter.DoubleToInt64Bits(one.X), y = BitConverter.DoubleToInt64Bits(one.Y);
        long dx = BitConverter.DoubleToInt64Bits(one.Dx), dy = BitConverter.DoubleToInt64Bits(one.Dy);
        int[] numbers = { one.Order, one.Kind, one.Mode, one.Hp, one.Flash, one.T, one.Life, one.Whole,
            (int)(x >> 32), (int)x, (int)(y >> 32), (int)y, (int)(dx >> 32), (int)dx, (int)(dy >> 32), (int)dy };
        int row = one.Row;
        if (row >= 0)
        {
            (mote.Order[row], mote.Kind[row], mote.Mode[row], mote.Hp[row]) = (numbers[0], numbers[1], numbers[2], numbers[3]);
            (mote.Flash[row], mote.T[row], mote.Life[row], mote.Whole[row]) = (numbers[4], numbers[5], numbers[6], numbers[7]);
            (mote.XHi[row], mote.XLo[row], mote.YHi[row], mote.YLo[row]) = (numbers[8], numbers[9], numbers[10], numbers[11]);
            (mote.DxHi[row], mote.DxLo[row], mote.DyHi[row], mote.DyLo[row]) = (numbers[12], numbers[13], numbers[14], numbers[15]);
            return;
        }
        string[] fields = { "order", "kind", "mode", "hp", "flash", "t", "life", "whole",
            "x_hi", "x_lo", "y_hi", "y_lo", "dx_hi", "dx_lo", "dy_hi", "dy_lo" };
        for (int at = 0; at < numbers.Length; at++) World.Set(one.E, "Mote", fields[at], numbers[at]);
    }

    static void WriteAll(MoteColumns mote)
    {
        foreach (var list in new[] { foes, sparks, embers, bits, puffs })
            foreach (Mote one in list) Write(mote, one);
    }

    // The engine's calls ----------------------------------------------------------------

    public static void Step(float dt, MoteColumns mote, ref Vigil v)
    {
        Read(mote);
        v.T += 1;
        v.Wait += 1;
        bool held = Input.Held("shine");
        bool pressed = held && !v.Shine;
        v.Shine = held;
        if (v.Mode == PLAY) Play(ref v);
        else if (v.Mode == TITLE)
        {
            if (pressed) Enter(ref v, PLAY);
        }
        else
        {
            // An end screen: what is left drifts on, and a press, after a moment, starts over.
            FoesMove(ref v);
            if (pressed && v.Wait > 60) Scene.Load("arena.toml");
        }
        Draw(ref v);
        WriteAll(mote);
    }

    // The engine calls this when a scene has just started, before anything is drawn: once
    // when the game is loaded, and then in the step that asked for a new game in the yard
    // as its file has it.
    public static void OnScene(string scene, ref Vigil v)
    {
        if (v.Mode == 0)
        {
            (v.T, v.Shine) = (0, false);
            Build(ref v);
            Enter(ref v, TITLE);
            Music.Play("sounds/theme.wav", 0.4);
            return;
        }
        Build(ref v);
        Enter(ref v, PLAY);
        Music.Play("sounds/theme.wav", 0.4);
        Draw(ref v);
    }
}
