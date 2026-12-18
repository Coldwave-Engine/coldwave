// The world, as a C# script asks it while its step runs: Luau's `find`, `has`, `get`,
// `set`, `spawn`, `despawn`, `send`, `tween`, `place`, `placed`, `math.random` and `print`.
//
// A step's columns are the world's own memory, so nothing changes the world's shape while
// a step runs. What a call here writes (a field, a new thing, one removed, an event sent)
// is done when the script's `Step` returns, in the order it was asked, before the next
// script steps: the same changes in the same order as the same Luau calls, so the same
// world. Until then a read sees the world as it was, and a thing made in the step is a
// thing to come: `Set`, `Despawn`, `Tween` and `Send` take it, the struct a script keeps
// holds it as the thing it became, and a column's `Row` has no row for it yet.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script.
namespace Coldwave
{
    using System.Runtime.CompilerServices;

    /// The world a script plays in.
    public static unsafe class World
    {
        /// The last completed world checksum as 16 lowercase hex digits: step N-1
        /// while step N runs; at step 0, the loaded world before any step. Reads change nothing.
        public static string Checksum()
        {
            double* n = stackalloc double[Calls.Room];
            return Calls.Ask(Calls.Checksum, n, 0, true)!;
        }

        /// The thing with that name, from the scene or from `Spawn`, or `Thing.None` (Luau's `find`).
        public static Thing Find(string name)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.Find, n, 0, false, name);
            return Calls.Take(n, 0);
        }

        /// Whether a thing has a component: false for one that is gone (Luau's `has`).
        public static bool Has(Thing thing, string component)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            Calls.Ask(Calls.Has, n, 0, false, component);
            return n[0] != 0.0;
        }

        /// A number field of any component, or a true-or-false one as 1 or 0 (Luau's `get`).
        /// The world as it was when the step began, with what the step's columns wrote.
        public static double Get(Thing thing, string component, string field)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            Calls.Ask(Calls.Get, n, 0, false, component, field);
            return n[0];
        }

        /// A true-or-false field (Luau's `get`).
        public static bool GetBool(Thing thing, string component, string field) => Get(thing, component, field) != 0.0;

        /// A text field: a `Text`'s `text`, a `Sprite`'s `image` (Luau's `get`).
        public static string GetString(Thing thing, string component, string field)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            return Calls.Ask(Calls.Get, n, 0, true, component, field)!;
        }

        /// `GetString`'s name before: it still works, and says the new one (W0314).
        [System.Obsolete("W0314: World.GetText is now World.GetString")]
        public static string GetText(Thing thing, string component, string field, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            Calls.Said("World.GetText", "World.GetString", line);
            return GetString(thing, component, field);
        }

        internal static void Write(Thing thing, string component, string field, int kind, double number, string text, int line)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            (n[2], n[3]) = (kind, number);
            Calls.Ask(Calls.Set, n, line, false, component, field, text);
        }

        /// Writes a number field, when the step returns (Luau's `set`). A whole-number field
        /// refuses a number with a fraction.
        public static void Set(Thing thing, string component, string field, double value, [CallerLineNumber] int line = 0)
            => Write(thing, component, field, 0, value, "", line);

        /// Writes a true-or-false field, when the step returns.
        public static void Set(Thing thing, string component, string field, bool value, [CallerLineNumber] int line = 0)
            => Write(thing, component, field, 1, value ? 1.0 : 0.0, "", line);

        /// Writes a text field, when the step returns: `World.Set(score, "Text", "text", "SCORE 10")`.
        public static void Set(Thing thing, string component, string field, string value, [CallerLineNumber] int line = 0)
            => Write(thing, component, field, 2, 0.0, value, line);

        /// Makes a thing with the named components at their defaults, and the name when one
        /// is given, when the step returns (Luau's `spawn`). What it gives is the thing to come:
        /// `Set` its fields, keep it in the struct the script keeps.
        public static Thing Spawn(string a, string? b = null, string? c = null, string? d = null, string? e = null,
            string? f = null, string? g = null, string? h = null, string? name = null, [CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            System.Span<string> given = new string[] { name ?? "", a, b ?? "", c ?? "", d ?? "", e ?? "", f ?? "", g ?? "", h ?? "" };
            int count = 2;
            while (count < given.Length && given[count] != "") count++;
            Calls.Ask(Calls.Spawn, n, line, false, given.Slice(0, count));
            return Calls.Take(n, 0);
        }

        /// Removes a thing and what is under it, when the step returns. False when it was
        /// already gone, or already asked to go this step (Luau's `despawn`).
        public static bool Despawn(Thing thing, [CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            Calls.Ask(Calls.Despawn, n, line, false);
            return n[0] != 0.0;
        }

        static void Sent(string name, Thing thing, int kind, double number, string text, int line)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            (n[2], n[3]) = (kind, number);
            Calls.Ask(Calls.Send, n, line, false, name, text);
        }

        /// Queues a world event, when the step returns (Luau's `send`); `Events` reads them.
        public static void Send(string name, Thing thing = default, [CallerLineNumber] int line = 0) => Sent(name, thing, -1, 0.0, "", line);

        /// The same with a number, sent as a 32-bit float.
        public static void Send(string name, Thing thing, double value, [CallerLineNumber] int line = 0) => Sent(name, thing, 0, value, "", line);

        /// The same with true or false.
        public static void Send(string name, Thing thing, bool value, [CallerLineNumber] int line = 0) => Sent(name, thing, 1, value ? 1.0 : 0.0, "", line);

        /// The same with text.
        public static void Send(string name, Thing thing, string value, [CallerLineNumber] int line = 0) => Sent(name, thing, 2, 0.0, value, line);

        /// From 0 up to but not 1, from the game's seeded source (Luau's `math.random()`).
        public static double Random()
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = 0;
            Calls.Ask(Calls.Random, n, 0, false);
            return n[0];
        }

        /// A whole number from 1 to `most` (Luau's `math.random(n)`).
        public static int Random(int most)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1]) = (1, most);
            Calls.Ask(Calls.Random, n, 0, false);
            return (int)n[0];
        }

        /// A whole number from `least` to `most` (Luau's `math.random(m, n)`).
        public static int Random(int least, int most)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2]) = (2, least, most);
            Calls.Ask(Calls.Random, n, 0, false);
            return (int)n[0];
        }

        /// Lets `count` of a thing's specks go, as its `Emitter` says they look: one `Burst`,
        /// made when the step returns (Luau's `emit`).
        public static Thing Emit(Thing thing, int count, [CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            n[2] = count;
            Calls.Ask(Calls.Emit, n, line, false);
            return Calls.Take(n, 0);
        }

        /// Takes one number field from what it is to `to` over `seconds`, a little each step
        /// (Luau's `tween`). `ease` is one of the nine easings, `loop` "restart" or
        /// "pingpong", `done` an event sent when it ends; `from` a start other than now. The
        /// tween is a thing (to come): `Despawn` it to stop it.
        public static Thing Tween(Thing thing, string component, string field, double to, double seconds,
            string ease = "linear", string loop = "", string done = "", double? from = null, [CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            (n[2], n[3], n[5], n[6]) = (to, seconds, from.HasValue ? 1 : 0, from ?? 0);
            Calls.Ask(Calls.Tween, n, line, false, component, field, ease, loop, done);
            return Calls.Take(n, 0);
        }

        /// Sends the event `name` once `seconds` have passed, about `thing` when one is
        /// given, and again each `seconds` with `loop` (Luau's `timer`). `Events` reads it,
        /// a step after it rings. The timer is a thing (to come): `Despawn` it to stop it.
        public static Thing Timer(double seconds, string name, Thing thing = default, bool loop = false, [CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            (n[2], n[3]) = (seconds, loop ? 1 : 0);
            Calls.Ask(Calls.Timer, n, line, false, name);
            return Calls.Take(n, 0);
        }

        /// Plays a clip on a thing (Luau's `play`): a 2D thing's `Clip` from its first frame,
        /// a 3D thing's `Pose`, eased in over `fade` seconds when one is given. Nothing
        /// when it plays that clip already, so it may be called every step.
        public static void Play(Thing thing, string clip, double? fade = null, [CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            (n[2], n[3]) = (fade.HasValue ? 1 : 0, fade ?? 0);
            Calls.Ask(Calls.Play, n, line, false, clip);
        }

        /// The things whose `Tags` list holds `tag`, in slot order (Luau's `tagged`).
        public static Thing[] Tagged(string tag)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.Tagged, n, 0, false, tag);
            var found = new Thing[(int)n[0]];
            for (int at = 0; at < found.Length; at++)
            {
                n[0] = at;
                Calls.Ask(Calls.PhysicsListed, n, 0, false);
                found[at] = Calls.Take(n, 0);
            }
            return found;
        }

        /// Writes where a thing is and how it is turned in a 3D game, when the step returns (Luau's `place`).
        public static void Place(Thing thing, double x, double y, double z, double qx, double qy, double qz, double qw, [CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            (n[2], n[3], n[4], n[5], n[6], n[7], n[8]) = (x, y, z, qx, qy, qz, qw);
            Calls.Ask(Calls.Place, n, line, false);
        }

        /// Where a thing is in the world, its parents' places composed (Luau's `placed`):
        /// `X`, `Y`, `Z` and the turn, and `Angle` in degrees for a 2D game.
        public static Placement Placed(Thing thing)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            Calls.Ask(Calls.Placed, n, 0, false);
            return new Placement { X = n[0], Y = n[1], Z = n[2], Qx = n[3], Qy = n[4], Qz = n[5], Qw = n[6], Angle = n[7] };
        }

        /// A named joint's world pose, including writes queued earlier this step (Luau's bone).
        public static Placement Bone(Thing thing, string joint)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            Calls.Ask(Calls.Bone, n, 0, false, joint);
            return new Placement { X=n[0], Y=n[1], Z=n[2], Qx=n[3], Qy=n[4], Qz=n[5], Qw=n[6] };
        }

        /// Writes a line to standard error, as Luau's `print`: for the author, never the game.
        public static void Print(string line, [CallerFilePath] string file = "", [CallerLineNumber] int at = 0)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.Print, n, at, false, line, file);
        }
    }

    /// Where a thing is in the world: `World.Placed`.
    public struct Placement
    {
        public double X, Y, Z, Qx, Qy, Qz, Qw;
        /// The turn as one angle in degrees, for a 2D game.
        public double Angle;
    }
    /// Pointer coordinates are -1 to 1, with y down.
    public static unsafe class Screen
    {
        /// A world point as pointer x/y and signed forward depth, without clipping.
        public static (double X, double Y, double Depth) Project(Thing camera, double x, double y, double z)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, camera);
            (n[2], n[3], n[4]) = (x, y, z);
            Calls.Ask(Calls.ScreenProject, n, 0, false);
            return (n[0], n[1], n[2]);
        }
        /// The camera's world origin, followed by the unit direction through pointer x/y.
        public static (double X, double Y, double Z, double Dx, double Dy, double Dz) Ray(Thing camera, double x, double y)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, camera);
            (n[2], n[3]) = (x, y);
            Calls.Ask(Calls.ScreenRay, n, 0, false);
            return (n[0], n[1], n[2], n[3], n[4], n[5]);
        }
    }
}
