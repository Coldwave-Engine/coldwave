// Fusion refuses: line 12: this (AnonymousObjectCreation) is not in Fusion, the part of C# that runs with no .NET under it: `new { A = body.Rows }`
// An object of a class with no name: its class is one the compiler makes, with no name a script can write.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var pair = new { A = body.Rows };
        body.X[0] = pair.A;
    }
}
