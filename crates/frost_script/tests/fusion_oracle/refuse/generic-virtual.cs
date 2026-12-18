// Fusion refuses: line 5: a `[FusionCompile]` class with type parameters that is abstract, has something virtual, a class above it or one of the script's interfaces (the classes a call may run are counted from the script's declarations, and a generic class is another class for each list of types): `Crate` is not in Fusion, the part of C# that runs with no .NET under it
// Which method a call runs is chosen from the classes the script declares: an instance of a generic is not among them.
using Coldwave;
[FusionCompile]
public class Crate<T>
{
    public T Held = default!;
    public virtual int Weight() => 1;
}
[FusionCompile]
public static class Dock
{
    public static void Step(float dt, BodyColumns body) { body.X[0] = new Crate<int>().Weight(); }
}
