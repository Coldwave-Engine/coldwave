// Fusion refuses: line 7: `Twins.Turn` and `Twins.turn` have one name, `twins_turn`, once written in small letters with `_` between a class and its method, and one of them would run for both (rename one): it is not in Fusion, the part of C# that runs with no .NET under it
// A method is named in the trees by its class and its own name in small letters: two that differ by a capital would be one.
using Coldwave;
[FusionCompile]
public static class Twins
{
    static float Turn(float x) => x + 1;
    static float turn(float x) => x + 2;
    public static void Step(float dt, BodyColumns body) { body.X[0] = Turn(dt) * turn(dt); }
}
