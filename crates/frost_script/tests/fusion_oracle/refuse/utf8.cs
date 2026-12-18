// Fusion refuses: line 12: this (Utf8String) is not in Fusion, the part of C# that runs with no .NET under it: `"abc"u8`
// A UTF-8 text, `"abc"u8`: bytes in a span the program does not own.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = "abc"u8.Length;
    }
}
