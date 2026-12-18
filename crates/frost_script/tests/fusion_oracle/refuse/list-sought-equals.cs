// Fusion refuses: line 16: `List.IndexOf` of these (a list in Fusion has `Add`, `AddRange` of a list or an array, `Insert`, `Clear`, `RemoveAt`, `RemoveRange`, `RemoveAll`, `IndexOf`, `LastIndexOf`, `Contains`, `Find`, `FindAll`, `FindIndex`, `FindLastIndex`, `Exists`, `BinarySearch`, `Sort`, `Reverse`, `ToArray`, `Count`, its elements and `foreach`; `IndexOf` and `Contains` are of whole numbers, strings and objects of the script's classes) is not in Fusion, the part of C# that runs with no .NET under it: `cells.IndexOf(new Cell { N = 1 })`
// .NET's comparer asks a class that says what equal is: the method chosen while the step runs.
using System.Collections.Generic;
using Coldwave;
[FusionCompile] public sealed class Cell
{
    public int N;
    public override bool Equals(object? other) => other is Cell cell && cell.N == N;
    public override int GetHashCode() => N;
}
[FusionCompile]
public static class Sought
{
    public static void Step(float dt, BodyColumns body)
    {
        var cells = new List<Cell> { new Cell { N = 1 } }; body.X[0] = cells.IndexOf(new Cell { N = 1 });
    }
}
