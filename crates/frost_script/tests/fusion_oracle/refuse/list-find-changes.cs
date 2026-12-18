// Fusion refuses: line 11: what `List.FindIndex` asks of its items adding to or taking from a list of the same items while it does (.NET goes on in the array the list had, and what it finds there depends on how much room the list had, which Fusion's lists do not keep as .NET's do: change the list after `FindIndex` has given its answer) is not in Fusion, the part of C# that runs with no .NET under it: `xs.Clear()`
// A method `FindIndex` asks of each item that empties the list: .NET goes on to the count the list had, in the array it had, and finds what `Clear` left there.
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Finds
{
    public static int Found(int n)
    {
        var xs = new List<int> { 1, 2 };
        return xs.FindIndex(x => { if (x == 1) xs.Clear(); return x == 2; });
    }
}
