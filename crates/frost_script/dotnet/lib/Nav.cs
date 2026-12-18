// Paths round the colliders that never move, as Luau's `nav.request`, `nav.path` and
// `nav.cancel`: asked in one step and read at a later one, the same step on every machine.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// What `Nav.Path` gives: the points to walk through in order, the first where the path
    /// starts, and whether it ends short of where it was asked to.
    public readonly record struct NavPath((float X, float Y)[] Points, bool Partial)
    {
        /// In a 3D game, each point's z, in the order of `Points`. Empty in a 2D game.
        public float[] Z { get; init; } = System.Array.Empty<float>();
    }

    /// Navigation: a grid baked from the colliders, and paths found on it.
    public static unsafe class Nav
    {
        /// Asks for a path between two points and gives the ask's number.
        public static int Request(float x1, float y1, float x2, float y2, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[6]) = (x1, y1, x2, y2, 0);
            Calls.Ask(Calls.NavRequest, n, line, false);
            return (int)n[0];
        }

        /// The same in a 3D game, where a point has a z.
        public static int Request(float x1, float y1, float z1, float x2, float y2, float z2, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[4], n[5], n[6]) = (x1, y1, z1, x2, y2, z2, 1);
            Calls.Ask(Calls.NavRequest, n, line, false);
            return (int)n[0];
        }

        /// The path asked for, once: null while it is not found yet.
        public static NavPath? Path(int id, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1]) = (id, 0);
            Calls.Ask(Calls.NavPath, n, line, false);
            if (n[0] == 0) return null;
            bool partial = n[1] != 0;
            var points = new (float X, float Y)[(int)n[2]];
            // A 3D game's points come with a third number, three a call; a 2D game's five.
            bool three = n[13] != 0;
            float[] z = three ? new float[points.Length] : System.Array.Empty<float>();
            int sides = three ? 3 : 2, many = three ? 3 : 5;
            for (int at = 0; at < points.Length;)
            {
                // The first came with the answer above.
                if (at > 0)
                {
                    (n[0], n[1]) = (id, at);
                    Calls.Ask(Calls.NavPath, n, line, false);
                }
                for (int i = 0; i < many && at < points.Length; i++, at++)
                {
                    points[at] = ((float)n[3 + i * sides], (float)n[4 + i * sides]);
                    if (three) z[at] = (float)n[5 + i * sides];
                }
            }
            return new NavPath(points, partial) { Z = z };
        }

        /// Forgets an ask, answered or not. False when there is none.
        public static bool Cancel(int id, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = id;
            Calls.Ask(Calls.NavCancel, n, line, false);
            return n[0] != 0;
        }
    }
}
