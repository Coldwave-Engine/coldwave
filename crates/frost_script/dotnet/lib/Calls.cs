// How the engine's script API is called from C#: one function of the engine's (`calls.rs`
// answers it), a number for each question, numbers in a buffer both ways and text beside
// them. Every class of the API (`World`, `Input`, `Sound`, ...) asks through `Ask` here.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote, so a script's line, not a line of this file, is
// what an error names.
namespace Coldwave
{
    /// What the engine's calls throw when what was asked cannot be done: the engine's own
    /// sentence, which says what to change.
    public sealed class EngineError : System.Exception
    {
        public EngineError(string message) : base(message) { }
    }

    /// The numbers of the engine's calls, as `calls.rs` lists them (a test holds the two lists
    /// to each other), and the one way to ask them.
    internal static unsafe class Calls
    {
        internal const int Why = 0, Find = 1, Has = 2, Get = 3, Set = 4, Spawn = 5, Despawn = 6, Send = 7,
            Events = 8, Event = 9, Random = 10, InputGet = 11, InputHeld = 12, SoundPlay = 13, SoundVolume = 14,
            SoundEffects = 15, MusicPlay = 16, MusicStop = 17, MusicPause = 18, MusicResume = 19, MusicVolume = 20,
            SceneLoad = 21, SceneName = 22, Tween = 23, FrameSize = 24, Tuning = 25, Placed = 26, Print = 27,
            QuatTurn = 28, QuatLook = 29, QuatMul = 30, QuatSlerp = 31, QuatRotate = 32, Place = 33, UiFocus = 34,
            PhysicsRay = 35, PhysicsCast = 36, PhysicsOverlap = 37, PhysicsListed = 38, PhysicsGround = 39, PhysicsMass = 40,
            PhysicsWheel = 41, PhysicsImpulse = 42, PhysicsForce = 43, PhysicsPause = 44, PhysicsPaused = 45,
            SaveGet = 46, SaveSet = 47, SaveDelete = 48, SaveSlots = 49, DataGet = 50,
            GroundAt = 51, Emit = 52, NetHost = 53, NetJoin = 54, NetCancel = 55, NetState = 56, NetPlayer = 57, Bone = 58, ScreenProject = 59, ScreenRay = 60, StreamLoaded = 61, StreamHold = 62, UiMeasure = 63, InputKeys = 64, InputCapture = 65, InputCaptured = 66,
            InputPressed = 67, InputReleased = 68, Timer = 69, Play = 70, Tagged = 71, Renamed = 72, FrameSafe = 73, FrameBackground = 74, Checksum = 75, Resolve = 76, SoundLoop = 77, SoundLoopSet = 78, SoundLoopStop = 79, KeptList = 80,
            NavRequest = 81, NavPath = 82, NavCancel = 83, Statics = 84, StaticsBack = 85, FrameFps = 86, FrameScale = 87, MeshMake = 88, MeshRewrite = 89, FrameTier = 90, SoundMono = 91, PhysicsJoint = 92, HapticPlay = 93, HapticOn = 94, InputPerson = 95, NetWindow = 96;

        /// How many numbers a call takes and gives at most: the buffer each one is handed.
        internal const int Room = 16;

        /// Hands the engine a run of numbers as one text of their bits, four units a number
        /// (`dotnet.rs` reads it so for `Statics`): no number is written out as text, and
        /// the run is not copied.
        internal static void Hand(int op, double* numbers, System.ReadOnlySpan<double> run)
        {
            Writes.Check();
            numbers[14] = Writes.Order++;
            numbers[15] = Writes.Coming;
            System.ReadOnlySpan<char> units = System.Runtime.InteropServices.MemoryMarshal.Cast<double, char>(run);
            int length = units.Length;
            fixed (char* given = units)
            {
                int said = EngineRoutines.Call(op, numbers, given, &length, 1, null, 0, 0);
                Writes.Coming = (uint)numbers[15];
                if (said == -1) throw new EngineError(Failure());
                if (said == -2) throw new EngineError("the engine's calls are answered while the engine runs a script's `Step` or `OnScene`, not from a thread of the script's own or a static constructor");
            }
        }

        /// Asks the engine. `numbers` is a buffer of `Room`; `texts` go with it in order.
        /// Returns the text of the answer when `text` is true, and null otherwise.
        internal static string? Ask(int op, double* numbers, int line, bool text, params System.ReadOnlySpan<string> texts)
        {
            Writes.Check();
            if (Writes.Queue(op, numbers, line, texts)) return null;
            // These reads explicitly include writes queued earlier in this invocation.
            if (op == Placed || op == Bone || op == ScreenProject || op == ScreenRay) Writes.Flush();
            numbers[14] = Writes.Order++;
            numbers[15] = Writes.Coming;
            int total = 0;
            foreach (string one in texts) total += one.Length;
            System.Span<int> lengths = texts.Length <= 16 ? stackalloc int[texts.Length] : new int[texts.Length];
            System.Span<char> joined = total <= 512 ? stackalloc char[total] : new char[total];
            int at = 0;
            for (int i = 0; i < texts.Length; i++)
            {
                System.MemoryExtensions.AsSpan(texts[i]).CopyTo(joined.Slice(at));
                lengths[i] = texts[i].Length;
                at += texts[i].Length;
            }
            const int room = 256;
            char* back = stackalloc char[room];
            // What was asked, for asking again: the answer writes over the numbers (an event's
            // things over the place it was asked for).
            double* asked = stackalloc double[Room];
            if (text) new System.Span<double>(numbers, Room).CopyTo(new System.Span<double>(asked, Room));
            fixed (char* given = joined)
            fixed (int* counts = lengths)
            {
                int said = EngineRoutines.Call(op, numbers, given, counts, texts.Length, back, room, line);
                Writes.Coming = (uint)numbers[15];
                if (said == -1) throw new EngineError(Failure());
                if (said == -2) throw new EngineError("the engine's calls are answered while the engine runs a script's `Step` or `OnScene`, not from a thread of the script's own or a static constructor");
                if (!text) return null;
                if (said <= room) return new string(back, 0, said);
                // It did not fit: a question that gives text changes nothing, so ask again with room for it.
                char[] more = new char[said];
                new System.Span<double>(asked, Room).CopyTo(new System.Span<double>(numbers, Room));
                fixed (char* into = more) EngineRoutines.Call(op, numbers, given, counts, texts.Length, into, said, line);
                return new string(more);
            }
        }

        // A list the script keeps (`[State]`), as the engine has it before the step: `count`
        // long, asked for twelve numbers at a time by the field's place among those kept.
        const int Chunk = 12;
        static int Listed(int field, int from, int count, double* numbers)
        {
            (numbers[12], numbers[13]) = (field, from);
            Ask(KeptList, numbers, 0, false);
            return System.Math.Min(Chunk, count - from);
        }
        internal static System.Collections.Generic.List<bool> Bools(int field, double count)
        {
            var list = new System.Collections.Generic.List<bool>((int)count);
            double* n = stackalloc double[Room];
            for (int at = 0; at < (int)count; at += Chunk)
                for (int i = 0, got = Listed(field, at, (int)count, n); i < got; i++) list.Add(n[i] != 0.0);
            return list;
        }
        internal static System.Collections.Generic.List<int> Ints(int field, double count)
        {
            var list = new System.Collections.Generic.List<int>((int)count);
            double* n = stackalloc double[Room];
            for (int at = 0; at < (int)count; at += Chunk)
                for (int i = 0, got = Listed(field, at, (int)count, n); i < got; i++) list.Add((int)n[i]);
            return list;
        }
        internal static System.Collections.Generic.List<uint> Uints(int field, double count)
        {
            var list = new System.Collections.Generic.List<uint>((int)count);
            double* n = stackalloc double[Room];
            for (int at = 0; at < (int)count; at += Chunk)
                for (int i = 0, got = Listed(field, at, (int)count, n); i < got; i++) list.Add((uint)n[i]);
            return list;
        }
        internal static System.Collections.Generic.List<float> Floats(int field, double count)
        {
            var list = new System.Collections.Generic.List<float>((int)count);
            double* n = stackalloc double[Room];
            for (int at = 0; at < (int)count; at += Chunk)
                for (int i = 0, got = Listed(field, at, (int)count, n); i < got; i++) list.Add((float)n[i]);
            return list;
        }
        internal static System.Collections.Generic.List<double> Doubles(int field, double count)
        {
            var list = new System.Collections.Generic.List<double>((int)count);
            double* n = stackalloc double[Room];
            for (int at = 0; at < (int)count; at += Chunk)
                for (int i = 0, got = Listed(field, at, (int)count, n); i < got; i++) list.Add(n[i]);
            return list;
        }

        internal static string Failure()
        {
            double* numbers = stackalloc double[Room];
            const int room = 1024;
            char* back = stackalloc char[room];
            int said = EngineRoutines.Call(Why, numbers, null, null, 0, back, room, 0);
            return new string(back, 0, System.Math.Clamp(said, 0, room));
        }

        // What was said since the scene began. The engine keeps one notice for a name and a
        // line too; asking it again for every call was a quarter of a large game's calls.
        // Not `[ThreadStatic]`: one thread runs a script at a time (`Writes.Check`), and see `Writes.running`.
        static System.Collections.Generic.HashSet<(string Old, int Line)>? said;

        /// A scene begins: another game may be played with this code, and is told its own.
        internal static void Anew() => said?.Clear();
#if FROST_JIT

        /// The script's own `said`, traded with the live one (`lib/ScriptOwn.cs`).
        internal static void Trade(ref System.Collections.Generic.HashSet<(string Old, int Line)>? held) => (said, held) = (held, said);
#endif

        /// Says once, for the script's line, that a name the script used is now another (W0314).
        internal static void Said(string old, string now, int line)
        {
            Writes.Check();
            if (!(said ??= new()).Add((old, line))) return;
            double* numbers = stackalloc double[Room];
            Ask(Renamed, numbers, line, false, old, now);
        }

        /// A thing into two numbers of a buffer, and back.
        internal static void Put(double* numbers, int at, Thing thing)
        {
            numbers[at] = thing.Place;
            numbers[at + 1] = thing.Uses;
        }

        internal static Thing Take(double* numbers, int at) => new Thing { Place = (int)numbers[at], Uses = (int)numbers[at + 1] };
    }
}
