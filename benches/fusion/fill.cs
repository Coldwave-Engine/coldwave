// An array filled through a member whose count is a field beside it: the loop a C
// compiler leaves one element at a time unless its author promises the store cannot
// reach the count. Sixteen fills of 32,768 a step.
using Coldwave;
[State] public struct Filled { public int Turn; public int Last; }
[FusionCompile]
public class Bag
{
    public int[] Items;
    public int Count;
    public Bag(int room) { Items = new int[room]; Count = room; }
    public void Fill(int value)
    {
        for (int i = 0; i < Count; i++) Items[i] = value;
    }
}
[FusionCompile]
public static class Fill
{
    static readonly Bag bag = new Bag(32768);
    public static void Step(float dt, ref Filled filled, BodyColumns body)
    {
        filled.Turn++;
        for (int round = 0; round < 16; round++) bag.Fill(filled.Turn + round);
        filled.Last = bag.Items[filled.Turn & 32767];
    }
}
