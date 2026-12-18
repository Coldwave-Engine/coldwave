using Coldwave;

[State]
public struct Kept
{
    public int Steps;
    // Which of the SDK's symbols the script was compiled with, one bit each.
    public int Defined;
}

// Code under `#if` on what the .NET SDK defines: `frost` compiles the script with
// the same symbols as every export, so each counts the same on every route.
[FusionCompile]
public static class Main
{
    public static void Step(float dt, ref Kept kept, TallyColumns tally)
    {
        int defined = 0;
#if NET5_0_OR_GREATER
        defined |= 1;
        for (int row = 0; row < tally.Rows; row++) tally.Count[row] += tally.Step[row];
#endif
#if NET
        defined |= 2;
#endif
#if NETCOREAPP
        defined |= 4;
#endif
#if NETCOREAPP3_1_OR_GREATER
        defined |= 8;
#endif
#if RELEASE
        defined |= 16;
#endif
#if TRACE
        defined |= 32;
#endif
#if DEBUG
        defined |= 64;
#endif
        kept.Defined = defined;
        kept.Steps++;
    }
}
