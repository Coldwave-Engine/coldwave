// Fusion refuses: line 9: this in a bundle's constructor (it gives each part it is given a field of its own, by name and always, works out the values, and declares nothing of its own) is not in Fusion, the part of C# that runs with no .NET under it: `if (dt > 0f) Body = body;`
// A part given to a field under an `if` might not be the one the field is then read as.
using System;
using System.Collections.Generic;
using Coldwave;
public ref struct Tick
{
    public BodyColumns Body; public float Dt;
    public Tick(BodyColumns body, float dt) { Dt = dt; if (dt > 0f) Body = body; }
}
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var f = new Tick(body, dt);
        body.X[0] = f.Body.X[1];
    }
}
