// Arrays and lists gone over four rows at a time (docs/fusion-native.md, "Four rows at a
// time"), against .NET: each method gives a whole number, or stops where .NET throws, on
// the line marked `// stop: NAME`. `RunRows.cs` is .NET's side. Here are the cases where
// two names might be one memory, which no keyword of the author's settles: an array
// filled through a member whose count is a field beside it, two arrays added into a
// third (and into one of the two), a list's own array, a static field's.
using System;
using System.Collections.Generic;

public sealed class Bag
{
    public int[] Items;
    public int Count;
    public Bag(int room, int count) { Items = room < 0 ? null : new int[room]; Count = count; }
    public void Fill(int value)
    {
        for (int i = 0; i < Count; i++) // four
            Items[i] = value; // stop: fill
    }
    public void Climb(int from)
    {
        for (int i = 0; i < Count; i++) // four
            Items[i] = from + i * 3; // stop: climb
    }
}

public sealed class Wide
{
    public int[] Items;
    public long Count;
    public Wide(int room, long count) { Items = new int[room]; Count = count; }
    public void Fill(int value)
    {
        for (int i = 0; i < Count; i++) // four
            Items[i] = value; // stop: wide
    }
}

public static class Rows
{
    static int[] marks = new int[11];

    static int Of(int[] items)
    {
        int sum = 17;
        if (items == null) return -1;
        for (int i = 0; i < items.Length; i++) sum = sum * 31 + items[i];
        return sum;
    }

    static int Of(float[] items)
    {
        int sum = 17;
        for (int i = 0; i < items.Length; i++) sum = sum * 31 + (int)(items[i] * 16f);
        return sum;
    }

    public static int Fill(int room, int count)
    {
        var bag = new Bag(room, count);
        bag.Fill(7);
        bag.Climb(count);
        return Of(bag.Items) + bag.Count;
    }

    public static int Long(int room, int count)
    {
        var bag = new Wide(room, count);
        bag.Fill(9);
        return Of(bag.Items) + (int)bag.Count;
    }

    static void Add(float[] to, float[] a, float[] b)
    {
        for (int i = 0; i < to.Length; i++) // four
            to[i] = a[i] + b[i]; // stop: add
    }

    static float[] Ramp(int length, float step)
    {
        var made = new float[length];
        for (int i = 0; i < made.Length; i++) // four
            made[i] = i * step - 3f;
        return made;
    }

    public static int Added(int length, int other)
    {
        float[] a = Ramp(length, 0.5f), b = Ramp(other, 1.25f), to = new float[length];
        Add(to, a, b);
        return Of(to);
    }

    // One array under three names: every row reads what it writes, and no other row's.
    public static int Same(int length)
    {
        float[] a = Ramp(length, 0.75f);
        Add(a, a, a);
        Add(a, a, a);
        return Of(a);
    }

    // The row before: one row at a time, as written.
    public static int Before(int length)
    {
        int[] a = new int[length];
        for (int i = 1; i < a.Length; i++) // one: at another place than the loop's counter
            a[i] = a[i - 1] + i;
        return Of(a);
    }

    public static int Listed(int length, int by)
    {
        var list = new List<float>();
        for (int i = 0; i < length; i++) list.Add(i * 0.25f);
        for (int i = 0; i < list.Count; i++) // four
            list[i] = list[i] * by;
        float total = 0f;
        foreach (float x in list) total += x;
        return (int)(total * 4f);
    }

    // A list written while it is gone over: .NET throws at the next turn.
    public static int Changed(int length, int at)
    {
        var list = new List<int>();
        for (int i = 0; i < length; i++) list.Add(i);
        int total = 0;
        foreach (int x in list) // stop: changed
        {
            total += x;
            if (x == at)
                for (int i = 0; i < list.Count; i++) // four
                    list[i] = list[i] + 100;
        }
        return total;
    }

    public static int Mixed(int length, int edge)
    {
        int[] whole = new int[length];
        float[] part = Ramp(length, 1.5f);
        int sum = 0;
        for (int i = 0; i < whole.Length; i++) // four
            whole[i] = i * 7 - edge;
        for (int i = 0; i < whole.Length; i++) // four
        {
            if (whole[i] > edge) part[i] = whole[i] * 0.5f;
            else whole[i] = -whole[i];
            sum += whole[i];
        }
        return sum * 3 + Of(whole) + Of(part);
    }

    public static int Marked(int by)
    {
        for (int i = 0; i < marks.Length; i++) // four
            marks[i] = marks[i] * 2 + by + i;
        return Of(marks);
    }

    // An array shorter than the loop: it stops at the first row the array has not.
    public static int Short(int length, int more)
    {
        int[] a = new int[length], b = new int[length + more];
        for (int i = 0; i < b.Length; i++) // four
        {
            b[i] = i + 1;
            a[i] = b[i] * 2; // stop: short
        }
        return Of(a) + Of(b) * 3;
    }

    // A bound that is a field the loop's body cannot write, compared as a `long`.
    public static int Bound(int length, int count)
    {
        var bag = new Wide(length, count);
        float[] part = Ramp(length, 0.5f);
        float sum = 0f;
        for (int i = 0; i < bag.Count; i++) // four
        {
            bag.Items[i] = i * 3; // stop: bound
            sum += part[i];
        }
        return Of(bag.Items) + (int)(sum * 2f);
    }
}
