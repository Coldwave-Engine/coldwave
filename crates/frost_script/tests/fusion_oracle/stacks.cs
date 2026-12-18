// `Stack<T>` against .NET (docs/fusion-native.md, "The library"): each method gives a
// whole number, or stops where .NET throws, on the line marked `// stop: NAME`.
// `RunStacks.cs` is .NET's side. A stack as a pool in an object's field (what a game keeps
// its spare things in), in a static field, handed to a method, and gone over.
using System;
using System.Collections.Generic;

public sealed class Spare
{
    public int Id;
    public float Heat;
    public Spare(int id) { Id = id; }
}

// A pool: spare objects on a stack, taken and given back.
public sealed class Pool
{
    readonly Stack<Spare> spare = new Stack<Spare>();
    public int Made;
    public Spare Take()
    {
        if (spare.Count > 0) return spare.Pop();
        Made++;
        return new Spare(Made);
    }
    public void Give(Spare one) { one.Heat += 1f; spare.Push(one); }
    public int Spare => spare.Count;
    public int Top() => spare.Peek().Id; // stop: top
}

public static class Stacks
{
    static readonly Stack<int> kept = new Stack<int>();

    static Stack<int> Filled(int count)
    {
        var made = new Stack<int>(count < 0 ? 0 : count);
        for (int i = 0; i < count; i++) made.Push(i * 3 + 1);
        return made;
    }

    static int Drain(Stack<int> from)
    {
        int sum = 17;
        while (from.Count > 0) sum = sum * 31 + from.Pop();
        return sum;
    }

    public static int Pushed(int count) => Drain(Filled(count)) + count;

    // Made from a list and from an array: the first item is the bottom.
    public static int From(int count)
    {
        var list = new List<int>();
        int[] array = new int[count];
        for (int i = 0; i < count; i++) { list.Add(i * 2 + 5); array[i] = 90 - i; }
        var one = new Stack<int>(list);
        var two = new Stack<int>(array);
        return Drain(one) * 7 + Drain(two) + list.Count;
    }

    public static int Popped(int count, int pops)
    {
        Stack<int> stack = Filled(count);
        int sum = 0;
        for (int i = 0; i < pops; i++) sum = sum * 7 + stack.Pop(); // stop: popped
        return sum * 100 + stack.Count;
    }

    public static int Peeked(int count)
    {
        Stack<int> stack = Filled(count);
        int top = stack.Peek(); // stop: peeked
        return top * 10 + stack.Count + stack.Peek();
    }

    public static int Tried(int count, int tries)
    {
        Stack<int> stack = Filled(count);
        int sum = 0, misses = 0;
        for (int i = 0; i < tries; i++)
        {
            if (stack.TryPeek(out int seen)) sum += seen;
            if (stack.TryPop(out int top)) sum = sum * 3 + top;
            else misses += 1 + top;
        }
        stack.TryPop(out _);
        return sum * 100 + misses * 10 + stack.Count;
    }

    public static int Gone(int count)
    {
        Stack<int> stack = Filled(count);
        int sum = 1, turn = 0;
        foreach (int item in stack)
        {
            turn++;
            if (item % 2 == 0) continue;
            sum = sum * 5 + item + turn;
        }
        int[] all = stack.ToArray();
        for (int i = 0; i < all.Length; i++) sum = sum * 3 + all[i] - i;
        return sum + (stack.Contains(4) ? 1000 : 0) + (stack.Contains(5) ? 2000 : 0);
    }

    // A push, or a pop, while a `foreach` goes over it: .NET throws at the next turn.
    public static int Changed(int count, int at)
    {
        Stack<int> stack = Filled(count);
        int sum = 0;
        foreach (int item in stack) // stop: changed
        {
            sum += item;
            if (sum > at)
            {
                if (at % 2 == 0) stack.Push(sum);
                else stack.Pop();
            }
        }
        return sum;
    }

    public static int Cleared(int count)
    {
        Stack<int> stack = Filled(count);
        stack.Clear();
        stack.Push(9);
        Stack<int> none = count > 3 ? null : stack;
        return none.Count + stack.Pop(); // stop: cleared
    }

    public static int Pooled(int takes, int gives)
    {
        var pool = new Pool();
        var out_ = new List<Spare>();
        for (int i = 0; i < takes; i++) out_.Add(pool.Take());
        for (int i = 0; i < gives && i < out_.Count; i++) pool.Give(out_[i]);
        Spare again = pool.Take();
        pool.Give(again);
        return pool.Made * 1000 + pool.Spare * 100 + pool.Top() * 10 + (int)again.Heat;
    }

    public static int Empty(int gives)
    {
        var pool = new Pool();
        for (int i = 0; i < gives; i++) pool.Give(new Spare(i + 4));
        return pool.Top();
    }

    // A static field's stack goes on from call to call.
    public static int Kept(int push)
    {
        if (push < 0) kept.Clear();
        else kept.Push(push);
        int sum = kept.Count;
        foreach (int item in kept) sum = sum * 10 + item;
        return sum;
    }
}
