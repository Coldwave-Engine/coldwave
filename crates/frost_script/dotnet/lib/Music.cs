// The one music track, as Luau's `music.play`, `stop`, `pause`, `resume` and `volume`.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// The music track.
    public static unsafe class Music
    {
        static void Ask(int op, double a = 0, double b = 0, string name = "")
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1]) = (a, b);
            Calls.Ask(op, n, 0, false, name);
        }

        /// Loops a sound as the music, in place of the track before.
        public static void Play(string name, double volume = 1, double crossfade = 0) => Ask(Calls.MusicPlay, volume, crossfade, name);

        /// Stops the music, fading out evenly over `seconds` (0: at once).
        public static void Stop(double seconds = 0) => Ask(Calls.MusicStop, seconds);

        /// Holds the music where it is. Sounds play on.
        public static void Pause() => Ask(Calls.MusicPause);

        /// Lets held music go on.
        public static void Resume() => Ask(Calls.MusicResume);

        /// Moves the music's own volume to `level`, 0 to 1, evenly over `seconds`.
        public static void Volume(double level, double seconds = 0) => Ask(Calls.MusicVolume, level, seconds);
    }
}
