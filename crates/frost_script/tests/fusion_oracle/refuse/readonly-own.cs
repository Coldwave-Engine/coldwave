// Fusion refuses: line 17: the static field `Items`, a `System.Collections.Generic.IReadOnlyList<int>` (it is given a `Ring` at readonly-own.cs line 19; Fusion has one only where every value given to it, in the whole program, is an array, or every one a `List`, or a `Dictionary`, of its own types), which is a type Fusion has not: it is not in Fusion, the part of C# that runs with no .NET under it
// A class of the script's that is an `IReadOnlyList<int>`: a call through the interface is
// chosen as the program runs.
using System.Collections;
using System.Collections.Generic;
using Coldwave;
public sealed class Ring : IReadOnlyList<int>
{
    public int Count => 3;
    public int this[int at] => at * 2;
    public IEnumerator<int> GetEnumerator() { for (int i = 0; i < 3; i++) yield return i * 2; }
    IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
}
[FusionCompile]
public static class Own
{
    static readonly IReadOnlyList<int> Items = new[] { 1, 2 };
    static int First(IReadOnlyList<int> list) => list[0];
    public static int Read(int k) => First(Items) + First(new Ring()) + k;
}
