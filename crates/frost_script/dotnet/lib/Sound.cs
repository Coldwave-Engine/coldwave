// What a script asks to be heard, as Luau's `sound.play`, `sound.volume`, `sound.effects`
// and `sound.mono`, and to be felt, as its `haptic.play`: output only, in no world,
// checksum or snapshot.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// Effects played once or looped.
    public static unsafe class Sound
    {
        /// Plays a sound the project lists under `sounds`, once. `volume` 0 to 1, `pitch` 0.25
        /// to 4, `vary` draws the pitch within that much of it from the game's random source;
        /// `at` a thing or `x` a world x puts it left or right against the camera; in a 3D
        /// game a thing is heard from where it is, whole within `near` metres of the camera
        /// and nothing past `far` (the project's `[sound]` when left out), as Luau's. A
        /// `player` hears it alone; -1, when left out, is everyone.
        public static void Play(string name, double volume = 1, double pitch = 1, double vary = 0, Thing at = default, double? x = null, double? near = null, double? far = null, int player = -1)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2]) = (volume, pitch, vary);
            Calls.Put(n, 3, at);
            (n[5], n[6]) = (x.HasValue ? 1 : 0, x ?? 0);
            (n[7], n[8]) = (near.HasValue ? 1 : 0, near ?? 0);
            (n[9], n[10], n[11]) = (far.HasValue ? 1 : 0, far ?? 0, player + 1);
            Calls.Ask(Calls.SoundPlay, n, 0, false, name);
        }

        /// Starts a scene-owned effect loop. Keep its handle in the state struct. With
        /// `times` it is heard that many times and ends: `times: 1` is a sound heard once
        /// that can be changed and stopped, as Luau's `sound.loop(name, { times = 1 })`. With
        /// `cutoff` it is heard through a low-pass that cuts off there, in Hz. A `player`
        /// hears it alone; -1, when left out, is everyone.
        public static SoundLoop Loop(string name, double volume = 1, double pitch = 1, double? pan = null, Thing at = default, int? times = null, double? cutoff = null, int player = -1)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[8]) = (volume, pitch, pan ?? 0, player + 1);
            n[7] = 3 + (pan.HasValue ? 4 : 0) + (times.HasValue ? 8 : 0) + (cutoff.HasValue ? 16 : 0);
            Calls.Put(n, 3, at);
            (n[5], n[6]) = (times ?? 0, cutoff ?? 0);
            Calls.Ask(Calls.SoundLoop, n, 0, false, name);
            return new SoundLoop { Id = n[0] };
        }

        /// The gain of everything heard, 0 to 1.
        public static void Volume(double level)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = level;
            Calls.Ask(Calls.SoundVolume, n, 0, false);
        }

        /// The gain of all effects, including loops, 0 to 1.
        public static void Effects(double level)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = level;
            Calls.Ask(Calls.SoundEffects, n, 0, false);
        }

        /// Sums everything heard to one channel (true), the same in both ears, or leaves
        /// left and right as they are mixed (false, as a game starts).
        public static void Mono(bool on)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = on ? 1 : 0;
            Calls.Ask(Calls.SoundMono, n, 0, false);
        }
    }

    /// A buzz in the player's hand: felt on a phone, nothing elsewhere.
    public static unsafe class Haptic
    {
        /// Asks for one buzz of a kind: "light", "medium", "heavy", "success", "warning" or
        /// "error". In an app the phone says how strong and how long it is, and nothing is
        /// felt where the player turned haptics off there; on a page it is a short vibration.
        /// Of several in one step the strongest is felt, the last of these. A `player` feels
        /// it alone; -1, when left out, is everyone.
        public static void Play(string kind, int player = -1)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = player + 1;
            Calls.Ask(Calls.HapticPlay, n, 0, false, kind);
        }

        /// Whether the game's haptics are on, as a game starts.
        public static bool On()
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = n[1] = 0;
            Calls.Ask(Calls.HapticOn, n, 0, false);
            return n[0] != 0;
        }

        /// Turns the game's haptics on or off, for a settings screen: while they are off,
        /// `Play` asks for nothing.
        public static bool On(bool on)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1]) = (on ? 1 : 0, 1);
            Calls.Ask(Calls.HapticOn, n, 0, false);
            return n[0] != 0;
        }
    }

    /// A loop identity, stored with script state; it says nothing about what was heard.
    public unsafe struct SoundLoop
    {
        public double Id;
        public static implicit operator SoundLoop(double id) => new SoundLoop { Id = id };
        public static implicit operator double(SoundLoop loop) => loop.Id;
        /// Changes only supplied settings. `at` is evaluated when this is called. `cutoff`
        /// moves its low-pass, in Hz; 0 takes the filter away.
        public void Set(double? volume = null, double? pitch = null, double? pan = null, Thing at = default, double? cutoff = null)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[6]) = (Id, volume ?? 0, pitch ?? 0, pan ?? 0, cutoff ?? 0);
            n[7] = (volume.HasValue ? 1 : 0) + (pitch.HasValue ? 2 : 0) + (pan.HasValue ? 4 : 0) + (cutoff.HasValue ? 16 : 0);
            Calls.Put(n, 4, at);
            Calls.Ask(Calls.SoundLoopSet, n, 0, false);
        }
        /// Stops this loop. Repeated stops and changes after stopping do nothing.
        public void Stop()
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = Id;
            Calls.Ask(Calls.SoundLoopStop, n, 0, false);
        }
    }
}
