// Fusion refuses: line 18: `List.Sort` of a `Card` whose `CompareTo` may add to or take from a list of the same items (.NET goes on in the array the list had, and what it finds there depends on how much room the list had, which Fusion's lists do not keep as .NET's do) is not in Fusion, the part of C# that runs with no .NET under it: `cards.Sort()`
// A struct's own `CompareTo` that adds to a list of such structs: `Sort()` asks it of the items of the list it is sorting.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile] public struct Card : IComparable<Card>
{
    public int Key;
    public int CompareTo(Card other) { Orders.Seen.Add(this); return Key - other.Key; }
}
[FusionCompile]
public static class Orders
{
    public static List<Card> Seen = new List<Card>();
    public static int Ordered(int n)
    {
        var cards = new List<Card> { new Card { Key = 2 }, new Card { Key = 1 } };
        cards.Sort();
        return cards.Count;
    }
}
