// Fusion refuses: line 9: this in a bundle's constructor (it gives each part it is given a field of its own, by name and always, works out the values, and declares nothing of its own) is not in Fusion, the part of C# that runs with no .NET under it: `float half = dt / 2f;`
// A bundle's constructor is written out where it is called, so that which part each field is is known.
using System;
using System.Collections.Generic;
using Coldwave;
public ref struct Tick
{
    public BodyColumns Body; public float Dt;
    public Tick(BodyColumns body, float dt) { float half = dt / 2f; Body = body; Dt = half; }
}
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var f = new Tick(body, dt);
        body.X[0] = f.Dt;
    }
}
