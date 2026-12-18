// Fusion refuses: line 10: this (TypeParameterObjectCreation) is not in Fusion, the part of C# that runs with no .NET under it: `new T()`
// `new T()` of a type parameter: which constructor runs is found while the program runs under .NET.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Refused
{
    static T Made<T>() where T : new() => new T();
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = Made<int>();
    }
}
