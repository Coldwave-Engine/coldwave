// .NET's side of `parallel.cs`: each call as node's `statics.mjs` writes it, and where .NET
// throws, `stop` and the line of `parallel.cs` it threw on. Each is run with the engine's
// `Parallel` on 1, 2, 4 and 8 threads of its own, taking the chunks from the last, and
// must say the same on each.
using System;
using System.Diagnostics;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Threading;
using Coldwave;

public static unsafe class RunAll
{
    static int threads = 1;

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    static void Chunks(uint count, delegate* unmanaged[Cdecl]<void*, uint, void> run, void* job)
    {
        int next = (int)count;
        nint at = (nint)job;
        void take()
        {
            for (int k; (k = Interlocked.Decrement(ref next)) >= 0;) run((void*)at, (uint)k);
        }
        var others = new Thread[threads - 1];
        for (int t = 0; t < others.Length; t++) (others[t] = new Thread(take)).Start();
        take();
        foreach (Thread other in others) other.Join();
    }

    static string Say(string call, Func<long> work)
    {
        try { return $"{call} = {work()}"; }
        catch (Exception e)
        {
            int line = 0;
            foreach (StackFrame frame in new StackTrace(e, true).GetFrames())
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("parallel.cs")) { line = frame.GetFileLineNumber(); break; }
            return $"{call} stop {line}";
        }
    }

    public static int Main()
    {
        EngineRoutines.Chunks = &Chunks;
        for (int scenario = 0; scenario < 8; scenario++)
            foreach (int n in new[] { 0, 1, 2, 5, 11, 17, 256, 257, 1000, 3001 })
            {
                string? first = null;
                foreach (int each in new[] { 1, 2, 4, 8 })
                {
                    threads = each;
                    string said = Say($"par_run,{scenario},{n}", () => Par.Run(scenario, n));
                    if (first != null && said != first) said += $" differs on {each} threads from {first}";
                    first ??= said;
                    if (each == 8) Console.WriteLine(said);
                }
            }
        return 0;
    }
}
