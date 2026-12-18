// Loops whose iterations run on the engine's threads, with .NET's own call shape:
// `Parallel.For(0, n, i => heat[i] = Cool(heat[i], dt));`. Every script is held, as it
// compiles, to each iteration writing only its own row or slot (`Scripts.Threads.cs`,
// `Threads`, CW111), so which thread runs which iteration cannot change a bit.
//
// The range is cut into chunks from the range alone (`Chunked`), whatever the number of
// threads; each chunk runs its iterations in order. The chunks run on the engine's one pool
// of workers and the calling thread, through the engine's routine `Chunks` (`csharp/threads.rs`),
// never on .NET's scheduler. Where the engine gives no routine (a page's .NET, which has no
// threads, and is compiled with `FROST_WEB`) the chunks run in order on the calling thread: the
// same result.
//
// A chunk that throws stops there; every other chunk still runs to its end or its own
// first exception, at any number of threads. Then the exception of the lowest iteration
// that threw is thrown again, with its own stack, so the step stops on its line. So the line
// and what every chunk wrote are the same on any number of threads.
//
// Fusion does not compile this class: it writes each call as the counted loop it is, the
// lambda's body in place (`Fusion.Parallel.cs`).
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    using System;
    using System.Runtime.CompilerServices;
    using System.Runtime.ExceptionServices;
    using System.Runtime.InteropServices;

    /// The body of `Parallel.For` handed something a lambda cannot hold, such as a part's
    /// columns: `Parallel.For(0, body.Rows, body, (i, b) => b.X[i] += b.Vx[i] * dt);`.
    public delegate void Rows<T>(int i, T with) where T : allows ref struct;

    /// The body of `Parallel.ForEach`: each element by `ref`, `(ref Particle p) => p.Move(dt)`.
    public delegate void Each<T>(ref T item);

    /// Loops whose iterations run on the engine's threads, the same bits on any number of
    /// them. Each iteration may write only its own row or slot (CW111 says what else to write).
    public static unsafe class Parallel
    {
        /// The most chunks a loop's range is cut into, whatever the number of threads.
        public const int MostChunks = 256;

        /// Runs `body(i)` once for each `i` from `from` up to, not including, `to`.
        public static void For(int from, int to, Action<int> body)
        {
            if (body == null) throw new ArgumentNullException(nameof(body));
            Run(new Plain(from, to, body));
        }

        /// Runs `body(i, with)` once for each `i` from `from` up to, not including, `to`:
        /// `with` is what the body may not hold itself, as a part's columns.
        public static void For<T>(int from, int to, T with, Rows<T> body) where T : allows ref struct
        {
            if (body == null) throw new ArgumentNullException(nameof(body));
            // `with` stays where it is, on this thread's stack, until every chunk has run.
            Run(new Handed<T>(from, to, Unsafe.AsPointer(ref with), body));
        }

        /// Runs `body(ref item)` once for each element of `items` (a column, an array, a span).
        public static void ForEach<T>(Span<T> items, Each<T> body)
        {
            if (body == null) throw new ArgumentNullException(nameof(body));
            // An array cannot move while its elements are handed out by address.
            fixed (byte* first = &Unsafe.As<T, byte>(ref MemoryMarshal.GetReference(items)))
                Run(new Elements<T>(items.Length, first, body));
        }

        /// A loop's range and how one iteration of it runs.
        abstract class Loop
        {
            readonly int from, to;
            public readonly int Size, Count;
            public Exception?[] Thrown = Array.Empty<Exception?>();

            protected Loop(int from, int to)
            {
                (this.from, this.to) = (from, to);
                (Size, Count) = Chunked(from, to);
            }

            public abstract void One(int i);

            /// Runs chunk `k`'s iterations in order, up to its first exception.
            public void Chunk(int k)
            {
                long first = from + (long)k * Size, end = Math.Min(first + Size, to);
                try
                {
                    for (long i = first; i < end; i++) One((int)i);
                }
                catch (Exception e)
                {
                    Thrown[k] = e;
                }
            }
        }

        /// How a range is cut: chunks of one size (the last may be shorter), at most
        /// `MostChunks` of them. From the range alone, so the same on any number of threads.
        internal static (int Size, int Count) Chunked(int from, int to)
        {
            long length = (long)to - from;
            if (length <= 0) return (0, 0);
            long size = (length + MostChunks - 1) / MostChunks;
            return ((int)size, (int)((length + size - 1) / size));
        }

        sealed class Plain : Loop
        {
            readonly Action<int> body;
            public Plain(int from, int to, Action<int> body) : base(from, to) => this.body = body;
            public override void One(int i) => body(i);
        }

        sealed class Handed<T> : Loop where T : allows ref struct
        {
            readonly void* with;
            readonly Rows<T> body;
            public Handed(int from, int to, void* with, Rows<T> body) : base(from, to)
            {
                this.with = with;
                this.body = body;
            }

            public override void One(int i) => body(i, Unsafe.AsRef<T>(with));
        }

        sealed class Elements<T> : Loop
        {
            readonly byte* first;
            readonly Each<T> body;
            public Elements(int count, byte* first, Each<T> body) : base(0, count)
            {
                this.first = first;
                this.body = body;
            }

            public override void One(int i) => body(ref Unsafe.Add(ref Unsafe.AsRef<T>(first), i));
        }

        static void Run(Loop loop)
        {
            if (loop.Count == 0) return;
            loop.Thrown = new Exception?[loop.Count];
#if !FROST_WEB
            if (EngineRoutines.Chunks != null && loop.Count > 1)
            {
                GCHandle held = GCHandle.Alloc(loop);
                try
                {
                    EngineRoutines.Chunks((uint)loop.Count, &Chunk, (void*)GCHandle.ToIntPtr(held));
                }
                finally
                {
                    held.Free();
                }
            }
            else
#endif
            for (int k = 0; k < loop.Count; k++) loop.Chunk(k);
            // The lowest iteration that threw is in the lowest chunk that threw.
            foreach (Exception? thrown in loop.Thrown)
                if (thrown != null) ExceptionDispatchInfo.Capture(thrown).Throw();
        }

#if !FROST_WEB
        /// What the engine's threads call: chunk `k` of the loop `job` holds.
        [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
        static void Chunk(void* job, uint k)
        {
            // Nothing is thrown out of here: a chunk keeps what it threw.
            if (GCHandle.FromIntPtr((IntPtr)job).Target is Loop loop) loop.Chunk((int)k);
        }
#endif
    }
}
