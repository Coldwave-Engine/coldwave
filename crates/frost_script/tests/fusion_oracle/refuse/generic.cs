// Fusion refuses: line 7: a generic that makes ever more types of itself (`Generic.Deep<float[][][][][][][][]>(float[][][][][][][][][], int)`) is not in Fusion, the part of C# that runs with no .NET under it: `Deep(new T[][] { all }, n - 1)`
// One copy for each list of types used: a generic whose every copy asks for a bigger one would never end.
using Coldwave;
[FusionCompile]
public static class Generic
{
    static int Deep<T>(T[] all, int n) => n == 0 ? all.Length : Deep(new T[][] { all }, n - 1);
    public static void Step(float dt, BodyColumns body) { body.X[0] = Deep(new float[] { 1f }, 3); }
}
