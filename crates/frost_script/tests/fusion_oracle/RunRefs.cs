// .NET's side of `refs.cs`: the step on the numbers `refs.mjs` gives the module, and
// after each step one hash over every column and what is kept, or `stop` where .NET throws.
using System;
using Coldwave;

public static unsafe class RunAll
{
    const int Most = 1001;
    static uint h1, h2;
    static void Word(uint w) { h1 = unchecked((h1 ^ w) * 16777619u); h2 = unchecked((h2 ^ w) * 2246822519u + 374761393u); }
    static void Single(float f) => Word(float.IsNaN(f) ? 0x7fc00000u : BitConverter.SingleToUInt32Bits(f));

    public static int Main()
    {
        float[] x = new float[Most], vx = new float[Most], w = new float[Most], h = new float[Most];
        int[] color = new int[Most], layer = new int[Most];
        (int Bodies, int Rects)[] runs = { (0, 0), (1, 1), (5, 3), (6, 2), (64, 64), (Most, 700) };
        fixed (float* px = x, pvx = vx, pw = w, ph = h)
        fixed (int* pcolor = color, player = layer)
        {
            void** ofBody = stackalloc void*[5];
            void** ofRect = stackalloc void*[7];
            for (int i = 0; i < 5; i++) ofBody[i] = null;
            for (int i = 0; i < 7; i++) ofRect[i] = null;
            ofBody[0] = px; ofBody[1] = pvx;
            ofRect[0] = pw; ofRect[1] = ph; ofRect[2] = pcolor; ofRect[3] = player;
            int* bodies = stackalloc int[2];
            int* rects = stackalloc int[2];
            foreach (var run in runs)
            {
                for (int i = 0; i < Most; i++)
                {
                    (x[i], vx[i]) = (i * 37 % 640 * 0.5f, (i % 13 - 6) * 30f);
                    (w[i], h[i], color[i], layer[i]) = (i, 2 * i, i * 7, i);
                }
                var kept = new Kept();
                (bodies[0], bodies[1], rects[0], rects[1]) = (run.Bodies, 0, run.Rects, 0);
                var body = new BodyColumns(ofBody, bodies, 0);
                var rect = new RectColumns(ofRect, rects, 0);
                for (int step = 0; step < 8; step++)
                {
                    bool stopped = false; int line = 0;
                    try { Bundle.Step(1f / 60f, ref kept, body, rect); }
                    catch (Exception e) { stopped = true; foreach (System.Diagnostics.StackFrame frame in new System.Diagnostics.StackTrace(e, true).GetFrames()) if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("refs.cs", StringComparison.Ordinal)) { line = frame.GetFileLineNumber(); break; } }
                    (h1, h2) = (2166136261u, 0u);
                    for (int i = 0; i < Most; i++) { Single(x[i]); Single(vx[i]); Single(w[i]); Single(h[i]); Word((uint)color[i]); Word((uint)layer[i]); }
                    Word((uint)kept.Steps);
                    Single(kept.Sum);
                    Console.WriteLine($"bundle {run.Bodies} {run.Rects} step {step}: {h1:x8}{h2:x8}{(stopped ? " stop " + line : "")}");
                }
            }
        }
        return 0;
    }
}
