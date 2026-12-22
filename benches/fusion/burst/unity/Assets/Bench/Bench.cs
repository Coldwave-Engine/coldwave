// Times each kernel as Coldwave's ceiling does: fresh rows, STEPS steps; the time is the
// median step after the first WARM; the instructions are those the system says the
// process retired (proc_pid_rusage, as tests/fusion_oracle/replay.c reads them) over steps
// FROM..STEPS, a step, with what reading the count costs taken off. ROUNDS times over, the
// routes taken in turn, and the median of the rounds. After the first round every route's
// outputs are hashed (FNV-1a, 64 bits, the bytes of each array), to be held against C's.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using Unity.Burst;
using Unity.Collections;
using Unity.Collections.LowLevel.Unsafe;
using Unity.Jobs;
using UnityEngine;

[BurstCompile]
public static class Direct
{
    [BurstCompile(OptimizeFor = OptimizeFor.Performance)]
    public static void Nothing(ref int n) { n++; }
}

public static unsafe class Bench
{
    public const int Rows = 100000, Steps = 400, Warm = 30, From = 100, Rounds = 7;
    const float Dt = 1f / 60f;

    [DllImport("/usr/lib/libSystem.dylib")] static extern int proc_pid_rusage(int pid, int flavor, byte* buffer);
    [DllImport("/usr/lib/libSystem.dylib")] static extern int getpid();
    static byte* usage; static int pid;
    // rusage_info_v4: ri_instructions is the 64 bits at byte 248 (`cref offset` prints it).
    static ulong Retired() { return proc_pid_rusage(pid, 4, usage) == 0 ? *(ulong*)(usage + 248) : 0; }

    static NativeArray<float> X, Y, Vx, Vy, Heat, Left, Right, Sum, Added, Total;
    static NativeArray<int> Hp, Cell, Crowd, Written, Filled, Items, None;
    static NativeArray<double> Swing;
    static NativeList<float> Scaled;
    static Bag bag;

    static void Allocate()
    {
        var p = Allocator.Persistent;
        X = new NativeArray<float>(Rows, p); Y = new NativeArray<float>(Rows, p);
        Vx = new NativeArray<float>(Rows, p); Vy = new NativeArray<float>(Rows, p);
        Heat = new NativeArray<float>(Rows, p);
        Hp = new NativeArray<int>(Rows, p); Cell = new NativeArray<int>(Rows, p);
        Left = new NativeArray<float>(16384, p); Right = new NativeArray<float>(16384, p);
        Sum = new NativeArray<float>(16384, p); Added = new NativeArray<float>(1, p); Total = new NativeArray<float>(1, p);
        Crowd = new NativeArray<int>(1, p); Written = new NativeArray<int>(2, p); Filled = new NativeArray<int>(2, p);
        None = new NativeArray<int>(1, p);
        Swing = new NativeArray<double>(1, p);
        Items = new NativeArray<int>(32768, p);
        Scaled = new NativeList<float>(p);
        bag = new Bag { Items = Items, Count = 32768 };
    }

    // The rows benches/fusion/setup.luau lays out, and everything else as a new game has it.
    static void LayOut()
    {
        for (int i = 0; i < Rows; i++)
        {
            X[i] = i % 320; Y[i] = (i * 7) % 240;
            Vx[i] = ((i % 7) - 3) * 20; Vy[i] = ((i % 11) - 5) * 12;
            Heat[i] = (float)((double)(i % 97) / 97.0); Hp[i] = 50 + i % 50; Cell[i] = 0;
        }
        for (int i = 0; i < 16384; i++) { Left[i] = 0f; Right[i] = 0f; Sum[i] = 0f; }
        for (int i = 0; i < 32768; i++) Items[i] = 0;
        Crowd[0] = 0; Written[0] = 0; Written[1] = 0; Filled[0] = 0; Filled[1] = 0;
        Added[0] = 0f; Total[0] = 0f; Swing[0] = 0.0;
        Scaled.Clear();
    }

    static ulong Fnv(void* at, long bytes)
    {
        ulong h = 14695981039346656037UL;
        byte* b = (byte*)at;
        for (long i = 0; i < bytes; i++) { h ^= b[i]; h *= 1099511628211UL; }
        return h;
    }
    static string H<T>(string name, NativeArray<T> a) where T : unmanaged
    {
        return name + "=" + Fnv(a.GetUnsafePtr(), (long)a.Length * sizeof(T)).ToString("x16");
    }

    // The same names, arrays and order as cref.c prints for the C.
    static string Hashes()
    {
        var scaled = Scaled.AsArray();
        return string.Join(" ", new[] {
            H("X", X), H("Y", Y), H("VX", Vx), H("VY", Vy), H("HEAT", Heat), H("HP", Hp), H("CELL", Cell),
            H("crowd", Crowd), H("written", Written), H("swing", Swing), H("filled", Filled), H("items", Items),
            H("left", Left), H("right", Right), H("summed", Sum), "scaled=" + Fnv(scaled.GetUnsafePtr(), (long)scaled.Length * 4).ToString("x16"),
            H("added", Added), H("total", Total) });
    }

    struct Route { public string Kernel, Name; public Action Step; }

    static List<Route> Routes()
    {
        var r = new List<Route>();
        void Add(string kernel, string name, Action step) { r.Add(new Route { Kernel = kernel, Name = name, Step = step }); }

        { var a = new EmptyJob { State = None }; var b = new EmptyStrict { State = None };
          Add("empty", "burst", () => a.Run()); Add("empty", "burst_strict", () => b.Run());
          Add("empty", "managed", () => K.Empty(None));
          // What one call from managed code into Burst's costs: a thousand a step, three ways.
          Add("call_x1000", "job_run", () => { for (int i = 0; i < 1000; i++) a.Run(); });
          Add("call_x1000", "job_schedule_complete", () => { for (int i = 0; i < 1000; i++) a.Schedule().Complete(); });
          Add("call_x1000", "direct_call", () => { int n = 0; for (int i = 0; i < 1000; i++) Direct.Nothing(ref n); }); }
        { var a = new IntegrateJob { X = X, Y = Y, Vx = Vx, Vy = Vy, Dt = Dt }; var b = new IntegrateStrict { X = X, Y = Y, Vx = Vx, Vy = Vy, Dt = Dt }; var c = new IntegrateFast { X = X, Y = Y, Vx = Vx, Vy = Vy, Dt = Dt };
          Add("integrate", "burst", () => a.Run()); Add("integrate", "burst_strict", () => b.Run()); Add("integrate", "burst_fast", () => c.Run());
          Add("integrate", "managed", () => K.Integrate(X, Y, Vx, Vy, Dt)); }
        { var a = new BoundsJob { X = X, Y = Y, Vx = Vx, Vy = Vy }; var b = new BoundsStrict { X = X, Y = Y, Vx = Vx, Vy = Vy }; var c = new BoundsFast { X = X, Y = Y, Vx = Vx, Vy = Vy };
          Add("bounds", "burst", () => a.Run()); Add("bounds", "burst_strict", () => b.Run()); Add("bounds", "burst_fast", () => c.Run());
          Add("bounds", "managed", () => K.Bounds(X, Y, Vx, Vy)); }
        { var a = new BranchyJob { X = X, Heat = Heat, Hp = Hp, Dt = Dt }; var b = new BranchyStrict { X = X, Heat = Heat, Hp = Hp, Dt = Dt }; var c = new BranchyFast { X = X, Heat = Heat, Hp = Hp, Dt = Dt };
          Add("branchy", "burst", () => a.Run()); Add("branchy", "burst_strict", () => b.Run()); Add("branchy", "burst_fast", () => c.Run());
          Add("branchy", "managed", () => K.Branchy(X, Heat, Hp, Dt)); }
        { var a = new NestedJob { X = X, Y = Y, Cell = Cell }; var b = new NestedStrict { X = X, Y = Y, Cell = Cell }; var c = new NestedFast { X = X, Y = Y, Cell = Cell };
          Add("nested", "burst", () => a.Run()); Add("nested", "burst_strict", () => b.Run()); Add("nested", "burst_fast", () => c.Run());
          Add("nested", "managed", () => K.Nested(X, Y, Cell)); }
        { var a = new TableJob { X = X, Y = Y, Crowd = Crowd }; var b = new TableStrict { X = X, Y = Y, Crowd = Crowd }; var c = new TableFast { X = X, Y = Y, Crowd = Crowd };
          Add("table", "burst", () => a.Run()); Add("table", "burst_strict", () => b.Run()); Add("table", "burst_fast", () => c.Run());
          Add("table", "managed", () => K.Table(X, Y, Crowd)); }
        { var a = new TextJob { Hp = Hp, Written = Written }; var b = new TextStrict { Hp = Hp, Written = Written }; var c = new TextFast { Hp = Hp, Written = Written };
          Add("text", "burst", () => a.Run()); Add("text", "burst_strict", () => b.Run()); Add("text", "burst_fast", () => c.Run());
          Add("text", "managed", () => K.TextGrowing(Hp, Written)); }
        { var a = new TextFixedJob { Hp = Hp, Written = Written };
          Add("text_fixed", "burst", () => a.Run()); }
        { var a = new MathsJob { X = X, Heat = Heat, Swing = Swing }; var b = new MathsStrict { X = X, Heat = Heat, Swing = Swing }; var c = new MathsFast { X = X, Heat = Heat, Swing = Swing };
          Add("maths", "burst", () => a.Run()); Add("maths", "burst_strict", () => b.Run()); Add("maths", "burst_fast", () => c.Run());
          Add("maths", "managed", () => K.Maths(X, Heat, Swing)); }
        { var a = new FillJob { Bag = bag, Filled = Filled }; var b = new FillStrict { Bag = bag, Filled = Filled }; var c = new FillFast { Bag = bag, Filled = Filled };
          Add("fill", "burst", () => a.Run()); Add("fill", "burst_strict", () => b.Run()); Add("fill", "burst_fast", () => c.Run());
          Add("fill", "managed", () => K.Fill(ref bag, Filled)); }
        { var a = new FillKeepJob { Bag = bag, Filled = Filled }; var b = new FillKeepStrict { Bag = bag, Filled = Filled };
          Add("fill_keep", "burst", () => a.Run()); Add("fill_keep", "burst_strict", () => b.Run());
          Add("fill_keep", "managed", () => K.FillKeep(ref bag, Filled)); }
        { var a = new ArraysJob { Left = Left, Right = Right, Sum = Sum, Added = Added, Scaled = Scaled, Dt = Dt }; var b = new ArraysStrict { Left = Left, Right = Right, Sum = Sum, Added = Added, Scaled = Scaled, Dt = Dt }; var c = new ArraysFast { Left = Left, Right = Right, Sum = Sum, Added = Added, Scaled = Scaled, Dt = Dt };
          Add("arrays", "burst", () => a.Run()); Add("arrays", "burst_strict", () => b.Run()); Add("arrays", "burst_fast", () => c.Run());
          Add("arrays", "managed", () => K.Arrays(Left, Right, Sum, Scaled, Added, Dt)); }
        { var a = new VectorsJob { X = X, Y = Y, Vx = Vx, Vy = Vy }; var b = new VectorsStrict { X = X, Y = Y, Vx = Vx, Vy = Vy }; var c = new VectorsFast { X = X, Y = Y, Vx = Vx, Vy = Vy };
          Add("vectors", "burst", () => a.Run()); Add("vectors", "burst_strict", () => b.Run()); Add("vectors", "burst_fast", () => c.Run());
          Add("vectors", "managed", () => K.Vectors(X, Y, Vx, Vy)); }
        { var a = new SumsJob { X = X, Vx = Vx, Total = Total, Dt = Dt }; var b = new SumsStrict { X = X, Vx = Vx, Total = Total, Dt = Dt }; var c = new SumsFast { X = X, Vx = Vx, Total = Total, Dt = Dt };
          Add("sums", "burst", () => a.Run()); Add("sums", "burst_strict", () => b.Run()); Add("sums", "burst_fast", () => c.Run());
          Add("sums", "managed", () => K.Sums(X, Vx, Total, Dt)); }
        // Each kernel once more in FloatMode.Deterministic.
        { var d = new IntegrateDet { X = X, Y = Y, Vx = Vx, Vy = Vy, Dt = Dt }; Add("integrate", "burst_deterministic", () => d.Run()); }
        { var d = new BoundsDet { X = X, Y = Y, Vx = Vx, Vy = Vy }; Add("bounds", "burst_deterministic", () => d.Run()); }
        { var d = new BranchyDet { X = X, Heat = Heat, Hp = Hp, Dt = Dt }; Add("branchy", "burst_deterministic", () => d.Run()); }
        { var d = new NestedDet { X = X, Y = Y, Cell = Cell }; Add("nested", "burst_deterministic", () => d.Run()); }
        { var d = new TableDet { X = X, Y = Y, Crowd = Crowd }; Add("table", "burst_deterministic", () => d.Run()); }
        { var d = new TextDet { Hp = Hp, Written = Written }; Add("text", "burst_deterministic", () => d.Run()); }
        { var d = new MathsDet { X = X, Heat = Heat, Swing = Swing }; Add("maths", "burst_deterministic", () => d.Run()); }
        { var d = new FillDet { Bag = bag, Filled = Filled }; Add("fill", "burst_deterministic", () => d.Run()); }
        { var d = new ArraysDet { Left = Left, Right = Right, Sum = Sum, Added = Added, Scaled = Scaled, Dt = Dt }; Add("arrays", "burst_deterministic", () => d.Run()); }
        { var d = new VectorsDet { X = X, Y = Y, Vx = Vx, Vy = Vy }; Add("vectors", "burst_deterministic", () => d.Run()); }
        { var d = new SumsDet { X = X, Vx = Vx, Total = Total, Dt = Dt }; Add("sums", "burst_deterministic", () => d.Run()); }
        return r;
    }

    static double Median(List<double> v) { v.Sort(); return v[v.Count / 2]; }
    static string N(double v) { return v.ToString("R", CultureInfo.InvariantCulture); }

    /// One run of every kernel on every route, as a JSON object.
    public static string Run(string label)
    {
        usage = (byte*)Marshal.AllocHGlobal(1024); pid = getpid();
        Allocate();
        var routes = Routes();
        // What two reads of the count cost, the least of many: taken off every step's count.
        ulong read = ulong.MaxValue;
        for (int i = 0; i < 2000; i++) { ulong a = Retired(), b = Retired(); if (b - a < read) read = b - a; }

        var times = new List<double>[routes.Count];
        var means = new List<double>[routes.Count];
        var leasts = new List<double>[routes.Count];
        var firsts = new List<double>[routes.Count];
        var hashes = new string[routes.Count];
        long[] took = new long[Steps];
        ulong[] did = new ulong[Steps];
        var loads = new List<double>();
        for (int round = 0; round < Rounds; round++)
        {
            for (int at = 0; at < routes.Count; at++)
            {
                LayOut();
                var step = routes[at].Step;
                for (int s = 0; s < Steps; s++)
                {
                    ulong i0 = Retired();
                    long a = Stopwatch.GetTimestamp();
                    step();
                    took[s] = Stopwatch.GetTimestamp() - a;
                    did[s] = Retired() - i0;
                }
                var kept = new List<double>();
                for (int s = Warm; s < Steps; s++) kept.Add(took[s] * 1e9 / Stopwatch.Frequency);
                double mean = 0, first = 0, least = double.MaxValue;
                for (int s = From; s < Steps; s++) { double d = (double)did[s] - read; mean += d; if (d < least) least = d; }
                for (int s = 1; s < 12; s++) first += (double)did[s] - read;
                if (times[at] == null) { times[at] = new List<double>(); means[at] = new List<double>(); leasts[at] = new List<double>(); firsts[at] = new List<double>(); }
                times[at].Add(Median(kept)); means[at].Add(mean / (Steps - From)); leasts[at].Add(least); firsts[at].Add(first / 11);
                if (round == 0) hashes[at] = Hashes();
            }
        }

        var json = new StringBuilder();
        json.Append("{\"label\":\"").Append(label).Append("\",\"unity\":\"").Append(Application.unityVersion)
            .Append("\",\"il2cpp\":").Append(Il2Cpp() ? "true" : "false")
            .Append(",\"burst_enabled\":").Append(BurstCompiler.IsEnabled ? "true" : "false")
            .Append(",\"rows\":").Append(Rows).Append(",\"steps\":").Append(Steps).Append(",\"warm\":").Append(Warm)
            .Append(",\"instructions_from_step\":").Append(From)
            .Append(",\"rounds\":").Append(Rounds).Append(",\"count_read_cost\":").Append(read)
            .Append(",\"routes\":[");
        for (int at = 0; at < routes.Count; at++)
        {
            if (at > 0) json.Append(",\n");
            json.Append("{\"kernel\":\"").Append(routes[at].Kernel).Append("\",\"route\":\"").Append(routes[at].Name).Append("\",\"ns\":[");
            for (int k = 0; k < Rounds; k++) json.Append(k > 0 ? "," : "").Append(N(times[at][k]));
            json.Append("],\"instructions\":[");
            for (int k = 0; k < Rounds; k++) json.Append(k > 0 ? "," : "").Append(N(means[at][k]));
            json.Append("],\"instructions_least\":[");
            for (int k = 0; k < Rounds; k++) json.Append(k > 0 ? "," : "").Append(N(leasts[at][k]));
            json.Append("],\"instructions_steps_1_to_11\":[");
            for (int k = 0; k < Rounds; k++) json.Append(k > 0 ? "," : "").Append(N(firsts[at][k]));
            json.Append("],\"ns_median\":").Append(N(Median(new List<double>(times[at]))))
                .Append(",\"instructions_median\":").Append(N(Median(new List<double>(means[at]))))
                .Append(",\"hashes\":\"").Append(hashes[at]).Append("\"}");
        }
        json.Append("]}");
        return json.ToString();
    }

    static bool Il2Cpp()
    {
#if ENABLE_IL2CPP
        return true;
#else
        return false;
#endif
    }

    public static string Argument(string name)
    {
        var args = Environment.GetCommandLineArgs();
        for (int i = 0; i + 1 < args.Length; i++)
            if (args[i] == name) return args[i + 1];
        return null;
    }

    // The player: run once, write the JSON where -benchOut says, and leave.
    [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
    static void Player()
    {
        if (Application.isEditor) return;
        string to = Argument("-benchOut");
        if (to == null) return;
        try
        {
            File.WriteAllText(to, Run(Argument("-benchLabel") ?? "player") + "\n");
            Application.Quit(0);
        }
        catch (Exception e)
        {
            File.WriteAllText(to + ".error", e.ToString());
            Application.Quit(1);
        }
    }
}
