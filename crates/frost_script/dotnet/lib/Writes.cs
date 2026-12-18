// ABI v2's per-invocation write arena. Entry owns its lifetime, including a thrown step.
// Calls still answered by Rust share Order and Coming with these records.
namespace Coldwave
{
    using System;
    using System.Runtime.InteropServices;

    [StructLayout(LayoutKind.Sequential)]
    internal struct WriteRecord
    {
        public ushort Op, Kind;
        public uint Handle;
        public double Place, Uses, A, B, C;
        public uint Text, Line;
        public uint Order, Column;
        // Place needs seven values. Other operations leave these zero.
        public double D, E, F, G;
    }

    internal static unsafe class Writes
    {
        static WriteRecord[] records = new WriteRecord[256];
        static char[] texts = new char[1024];
        static int count, used;
        // The thread the engine runs this script on, by its number in .NET, while it runs
        // it; 0 between. A plain field and not a `[ThreadStatic]` one, as nothing of a
        // script's assembly may be: .NET 11.0.100 loses what a thread keeps for an
        // assembly that can be unloaded when other threads unload theirs, and writes it
        // over other objects, which brought its collector down (`Calls.said` likewise).
        static int running;
        internal static uint Order, Coming;
        static readonly System.Collections.Generic.Dictionary<string, uint> components = new();

        internal static void Begin()
        {
            count = used = 0;
            Order = Coming = 0;
            running = Environment.CurrentManagedThreadId;
        }

        internal static void Check()
        {
            if (running != Environment.CurrentManagedThreadId) throw new EngineError("the engine's calls are answered while the engine runs a script's `Step` or `OnScene`, not from a thread of the script's own or a static constructor");
        }

        internal static void End()
        {
            try { Flush(); }
            finally { running = 0; }
        }

        internal static void Flush()
        {
            if (count == 0) return;
            int failed;
            fixed (WriteRecord* data = records)
            fixed (char* arena = texts)
                failed = EngineRoutines.Writes(data, count, arena, used);
            int oldCount = count;
            count = used = 0;
            if (failed == 0) return;
            if (failed < 0 || failed > oldCount) throw new EngineError("write buffer used outside a running script");
            var record = records[failed - 1];
            var error = new EngineError(Calls.Failure());
            error.Data["Coldwave.Location"] = record.Line + ":" + record.Column;
            throw error;
        }

        static void Word(uint value)
        {
            texts[used++] = (char)value;
            texts[used++] = (char)(value >> 16);
        }

        // A text list is a u32 count, then (u32 UTF-16 length, units) for each text.
        static uint Text(ReadOnlySpan<string> given)
        {
            if (given.Length == 0) return uint.MaxValue;
            int room = used + 2 + given.Length * 2;
            foreach (string text in given) room = checked(room + text.Length);
            if (room > texts.Length) Array.Resize(ref texts, Math.Max(room, texts.Length * 2));
            uint start = (uint)used;
            Word((uint)given.Length);
            foreach (string text in given)
            {
                Word((uint)text.Length);
                text.AsSpan().CopyTo(texts.AsSpan(used));
                used += text.Length;
            }
            return start;
        }

        // A list the script keeps (`[State]`), as the step left it: one record, its numbers in
        // the text arena as 64-bit floats, four units each, low first. Returns how long it is,
        // which is the field's own number. No list is an empty one.
        static void Listed(int field, int length)
        {
            Check();
            int room = checked(used + 4 * length);
            if (room > texts.Length) Array.Resize(ref texts, Math.Max(room, texts.Length * 2));
            Append(new WriteRecord { Op = Calls.KeptList, Handle = (uint)field, A = length, Text = (uint)used, Order = Order++ });
        }
        static void Number(double number)
        {
            ulong bits = BitConverter.DoubleToUInt64Bits(number);
            for (int unit = 0; unit < 4; unit++) texts[used++] = (char)(bits >> (16 * unit));
        }
        internal static double Kept(int field, System.Collections.Generic.List<bool>? list)
        {
            int length = list?.Count ?? 0;
            Listed(field, length);
            for (int at = 0; at < length; at++) Number(list![at] ? 1.0 : 0.0);
            return length;
        }
        internal static double Kept(int field, System.Collections.Generic.List<int>? list)
        {
            int length = list?.Count ?? 0;
            Listed(field, length);
            for (int at = 0; at < length; at++) Number(list![at]);
            return length;
        }
        internal static double Kept(int field, System.Collections.Generic.List<uint>? list)
        {
            int length = list?.Count ?? 0;
            Listed(field, length);
            for (int at = 0; at < length; at++) Number(list![at]);
            return length;
        }
        internal static double Kept(int field, System.Collections.Generic.List<float>? list)
        {
            int length = list?.Count ?? 0;
            Listed(field, length);
            for (int at = 0; at < length; at++) Number(list![at]);
            return length;
        }
        internal static double Kept(int field, System.Collections.Generic.List<double>? list)
        {
            int length = list?.Count ?? 0;
            Listed(field, length);
            for (int at = 0; at < length; at++) Number(list![at]);
            return length;
        }

        // A mesh a script builds (`Mesh.Make`, `Mesh.Rewrite`): one record, its name a text
        // and its lists after it in the text arena, each number as its 32 bits, two units,
        // low first; `Handle` is where the numbers start and `A` to `E` how many of each.
        internal static void Mesh(int op, string name, int line, float[] points, int[]? triangles, float[]? normals, float[]? uvs, int[]? colors)
        {
            Check();
            uint text = Text([name]);
            int count = points.Length + (triangles?.Length ?? 0) + (normals?.Length ?? 0) + (uvs?.Length ?? 0) + (colors?.Length ?? 0);
            int room = checked(used + 2 * count);
            if (room > texts.Length) Array.Resize(ref texts, Math.Max(room, texts.Length * 2));
            var record = new WriteRecord { Op = (ushort)op, Text = text, Handle = (uint)used,
                A = points.Length, B = triangles?.Length ?? 0, C = normals?.Length ?? 0, D = uvs?.Length ?? 0, E = colors?.Length ?? 0,
                Line = (uint)Math.Max(0, line), Order = Order++ };
            foreach (float n in points) Word(BitConverter.SingleToUInt32Bits(n));
            if (triangles != null) foreach (int n in triangles) Word((uint)n);
            if (normals != null) foreach (float n in normals) Word(BitConverter.SingleToUInt32Bits(n));
            if (uvs != null) foreach (float n in uvs) Word(BitConverter.SingleToUInt32Bits(n));
            if (colors != null) foreach (int n in colors) Word((uint)n);
            Append(record);
        }

        internal static void Set(Thing thing, uint key, ushort kind, double number, string text, int line, int column)
        {
            Check();
            var record = new WriteRecord { Op = Calls.Set, Kind = kind, Handle = key,
                Place = thing.Place, Uses = thing.Uses, A = number, Text = uint.MaxValue,
                Line = (uint)Math.Max(0, line), Column = (uint)column, Order = Order++ };
            if (kind == 2) record.Text = Text([text]);
            Append(record);
        }

        static void Append(WriteRecord record)
        {
            if (count == records.Length) Array.Resize(ref records, checked(count * 2));
            records[count++] = record;
        }

        static void Component(string name, int line)
        {
            if (components.ContainsKey(name)) return;
            double* n = stackalloc double[Calls.Room];
            n[0] = 1;
            Calls.Ask(Calls.Resolve, n, line, false, name);
            components.Add(name, (uint)n[0]);
        }

        static bool? spatial;
        static bool Schema(int op, int line)
        {
            try
            {
                if (op == Calls.Timer) Component("Tween", line);
                if (op == Calls.Place && spatial == null)
                {
                    double* n = stackalloc double[Calls.Room];
                    n[0] = 0;
                    Calls.Ask(Calls.Resolve, n, line, false, "Transform", "qw");
                    spatial = true;
                }
                return op != Calls.Place || spatial == true;
            }
            catch (EngineError)
            {
                if (op == Calls.Place) spatial = false;
                // Let the ordinary call give its exact schema-error sentence.
                return false;
            }
        }

        // Returns false for calls that still need a synchronous answer. In particular,
        // Despawn reads the world and earlier despawns; Tween validates its ten values.
        internal static bool Queue(int op, double* n, int line, ReadOnlySpan<string> given)
        {
            if (!(op == Calls.Spawn || op == Calls.Send || op == Calls.SceneLoad || op == Calls.Place
                || op == Calls.UiFocus || op == Calls.Emit || op == Calls.Timer)) return false;
            Check();
            if ((op == Calls.Timer || op == Calls.Place) && !Schema(op, line)) return false;
            if (op == Calls.Spawn)
                foreach (string component in given.Slice(1)) Component(component, line);
            // Schema-only errors must be raised at the call site. The ordinary path
            // supplies the existing sentence for a timer or emitter's invalid arguments.
            if (op == Calls.Timer && (!(double.IsFinite(n[2]) && n[2] > 0) || given[0].Length == 0)) return false;
            if (op == Calls.Emit && (!(n[2] >= 1 && n[2] <= 4096) || n[2] != Math.Truncate(n[2]))) return false;
            var record = new WriteRecord { Op = (ushort)op,
                Text = Text(given), Line = (uint)Math.Max(0, line), Order = Order++, Handle = Coming };
            // Callers initialise only their own arguments in the stack buffer.
            if (op != Calls.Spawn && op != Calls.SceneLoad) (record.Place, record.Uses) = (n[0], n[1]);
            if (op == Calls.Send || op == Calls.Emit || op == Calls.Timer) record.A = n[2];
            if (op == Calls.Send || op == Calls.Timer) record.B = n[3];
            if (op == Calls.Place)
                (record.A, record.B, record.C, record.D, record.E, record.F, record.G) = (n[2], n[3], n[4], n[5], n[6], n[7], n[8]);
            Append(record);
            if (op == Calls.Spawn || op == Calls.Emit || op == Calls.Timer)
            {
                n[0] = -(++Coming);
                n[1] = 0;
            }
            return true;
        }
    }
}
