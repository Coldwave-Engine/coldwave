// The gate's game for the count (`reach.rs`): shaped like the files of the open world the
// walk's count was last wrong for, with no mark on any class, as that game has none. Every
// method here the walk says it compiled is put through the emitter into one module, and a
// method it refuses says why on its own line (`// refused: WORDS`, words of the refusal).
// What it holds: a result struct of a refused constructor is not written into the trees; a
// struct that holds a list has methods that compile and are never ways in from outside; a
// class whose beginning is refused takes the methods that read its static fields with it;
// and a tuple of `float`s taken apart into `double`s is widened.
using System.Collections.Generic;
using Coldwave;

namespace Camp.Core
{
    public sealed class DataError : System.Exception
    {
        public DataError(string message) : base(message) { }
    }

    /// One table of a data file: `[name]` and its fields.
    public readonly struct Row
    {
        readonly Table table;
        public readonly string File, Name;

        public Row(Table table, string file, string name) { this.table = table; File = file; Name = name; }

        public string Where(string field) => $"{File}: [{Name}] {field}";

        public double Num(string field)
        {
            if (!table.Has(Name + "." + field)) throw new DataError($"{Where(field)} is missing (a number)");
            return table.GetNumber(Name + "." + field, double.NaN);
        }
    }

    public static class Rows
    {
        public static List<Row> Of(string file)
        {
            Table table = Data.Get(file);
            var rows = new List<Row>();
            foreach (string path in table.Paths) rows.Add(new Row(table, file, path));
            return rows;
        }
    }
}

namespace Camp
{
    using Camp.Core;

    [State]
    public struct Kept { public int Steps; public float Sum; }

    /// What a step lends its systems.
    public ref struct Tick
    {
        public float Dt;
        public BodyColumns Body;
        public RectColumns Rect;
        public int Turn;
    }

    public struct Plate
    {
        public double X0, X1;
        public bool Soft;
    }

    /// A struct that holds a list: its methods compile, and none is called from outside.
    public struct Lens
    {
        double focal;
        public double Width, Height;
        public List<Plate> Plates;

        public bool Behind(double x)
        {
            if (Plates == null) return false;
            foreach (Plate p in Plates) if (!p.Soft && x > p.X0 && x < p.X1) return true;
            return false;
        }

        public bool Clip(ref double x0, ref double x1)
        {
            for (int pass = 0; Plates != null && pass < 4; pass++)
                foreach (Plate p in Plates)
                {
                    if (p.Soft || p.X0 >= x1 || p.X1 <= x0) continue;
                    if (p.X0 - x0 > x1 - p.X1) x1 = p.X0; else x0 = p.X1;
                }
            return x1 > x0;
        }

        public double Far(double metres) => metres * focal / System.Math.Max(1.0, Width);

        public static Lens Now(List<Plate> plates = null)
        {
            var lens = new Lens { Plates = plates };
            Thing camera = World.Find("camera");
            if (camera.Is(Thing.None)) return lens;
            lens.focal = 1 / Maths.Tan(Maths.Radians(World.Get(camera, "Camera", "fov") / 2));
            // Two `float`s into two `double`s: each is widened as it is put.
            (lens.Width, lens.Height) = Frame.Size();
            return lens;
        }
    }

    /// A table read from a data file as the game loads.
    public static class Palette
    {
        public const string File = "data/palette.toml";
        static List<(double X, int Ambient)> regions;
        static int convoy = 0xffffff;

        static void Load()
        {
            if (regions != null) return;
            regions = new List<(double, int)>();
            foreach (Row row in Rows.Of(File))
            {
                if (row.Name == "teams") { convoy = (int)row.Num("convoy"); continue; }
                regions.Add((row.Num("x"), (int)row.Num("ambient")));
            }
            if (regions.Count == 0) throw new DataError($"{File}: no [region_*] rows");
        }

        public static int At(double x)
        {
            Load();
            for (int i = 1; i < regions.Count; i++) if (x <= regions[i].X) return regions[i - 1].Ambient;
            return convoy;
        }
    }

    public static class Kinds
    {
        public static readonly string[] Names = { "coin", "blade", "ring" };
        public const int Coin = 0;

        public static int Named(string name) => System.Array.IndexOf(Names, name);
    }

    /// A class that reads what another class's static field holds as it begins (one of its
    /// words; how long the array is may be read): its beginning is refused, and with it
    /// every method that uses its static fields.
    public static class Chimes
    {
        static readonly int[] byKind = new int[Kinds.Names[0].Length + 4];
        static int coin = -1;

        public static void Tune(int kind, int sound) // refused: calls `Chimes..cctor`
        {
            if (kind == Kinds.Coin) coin = sound; else byKind[kind] = sound;
        }

        public static int Heard(int kind) => kind == Kinds.Coin ? coin : byKind[kind]; // refused: calls `Chimes..cctor`

        public static int Louder(int sound) => sound * 2 + Kinds.Coin;
    }

    /// The words of the interface: the engine's keys by name, and one letter's case.
    public static class Labels
    {
        static string Key(string action)
        {
            var keys = Input.Keys(action);
            if (keys.Length == 0) return "?";
            return keys[0] == "Escape" ? "ESC" : keys[0].Length > 1 ? keys[0].ToUpperInvariant() : keys[0];
        }

        public static bool OnPad => Input.Keys("interact") is { Length: > 0 } keys && keys[0].StartsWith("Pad", System.StringComparison.CurrentCulture); // refused: `string.StartsWith` of these

        public static string Chip(int slot) => Key("belt" + slot) switch { "LEFT" => "D-L", "RIGHT" => "D-R", var k => k };

        public static string Of(string name) => name.Length == 0 ? name : char.ToUpperInvariant(name[0]) + name.Substring(1);

        public static string Image(Thing thing) => World.GetString(thing, "Sprite", "image");

        public static int Shown(Thing thing, int slot)
        {
            string words = Of(Chip(slot)) + " " + Image(thing);
            World.Set(thing, "Text", "text", words);
            return words.Length;
        }
    }

    /// Classes above classes whose method takes the step's bundle.
    public abstract class Behaviour
    {
        public abstract void Think(ref Tick f, int row);
    }

    public sealed class Chase : Behaviour
    {
        public override void Think(ref Tick f, int row) { f.Body.Vx[row] += f.Dt; }
    }

    public sealed class Rest : Behaviour
    {
        public override void Think(ref Tick f, int row) { f.Body.Vx[row] = 0; }
    }

    public static class Brains
    {
        public static void Run(ref Tick f)
        {
            Behaviour chase = new Chase(), rest = new Rest();
            for (int row = 0; row < f.Body.Rows; row++) (f.Body.X[row] > 100 ? rest : chase).Think(ref f, row);
        }
    }

    public static class Game
    {
        public static void Step(float dt, ref Kept kept, BodyColumns body, RectColumns rect)
        {
            var f = new Tick { Dt = dt, Body = body, Rect = rect };
            f.Turn = kept.Steps;
            Move(ref f);
            Lens lens = Lens.Now(Plates(ref f));
            Thing hero = World.Find("hero");
            int shown = Labels.Shown(hero, kept.Steps % 4);
            for (int row = 0; row < f.Rect.Rows; row++)
                if (lens.Behind(f.Rect.W[row])) f.Rect.Color[row] = Chimes.Louder(shown);
            if (Events.Count("pause") > 0) Physics.Pause(true);
            kept.Steps++;
            kept.Sum += (float)lens.Far(2);
        }

        static void Move(ref Tick f)
        {
            for (int row = 0; row < f.Body.Rows; row++) f.Body.X[row] += f.Body.Vx[row] * f.Dt;
        }

        static List<Plate> Plates(ref Tick f)
        {
            var plates = new List<Plate>();
            for (int row = 0; row < f.Rect.Rows; row++) plates.Add(new Plate { X0 = f.Rect.W[row], X1 = f.Rect.W[row] + f.Rect.H[row], Soft = f.Rect.Layer[row] > 3 });
            return plates;
        }
    }

    // A class Fusion has not (it keeps a builder), with a function inside a method that
    // holds `this`: the method is refused, and nothing of its function is left in the
    // trees for a reader to stumble on.
    public sealed class Outside
    {
        readonly System.Collections.Generic.LinkedList<int> said = new System.Collections.Generic.LinkedList<int>();
        int count;
        public int Later() // refused: a method of an object
        {
            System.Func<int, int> more = by => by + count + said.Count;
            return more(1);
        }
    }
}
