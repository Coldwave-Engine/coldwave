// Scenes, as Luau's `scene.load` and `scene.name`: a scene starts when the step that
// asked is over, and a script's `OnScene(string scene)` is called with its things in place.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// The scene the game is in.
    public static unsafe class Scene
    {
        /// Starts a scene the project names, once this step is over; the one the game is in starts it again.
        public static void Load(string name, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.SceneLoad, n, line, false, name);
        }

        /// Whether a world position's cell is resident (x/z in 3D, x/y in 2D).
        public static bool Loaded(double x, double z)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = x; n[1] = z;
            Calls.Ask(Calls.StreamLoaded, n, 0, false);
            return n[0] != 0;
        }

        /// Holds or releases a cell at the next step boundary.
        public static void Hold(double x, double z, bool on = true,
            [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = x; n[1] = z; n[2] = on ? 1 : 0;
            Calls.Ask(Calls.StreamHold, n, line, false);
        }

        /// The scene the game is in, as the project file names it.
        public static string Name()
        {
            double* n = stackalloc double[Calls.Room];
            return Calls.Ask(Calls.SceneName, n, 0, true)!;
        }
    }
}
