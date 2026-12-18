// Classes above classes against .NET: abstract, virtual and override methods and
// properties, the script's interfaces, `base.`, constructors that hand on to the class
// above, and `is`, `as`, casts and type patterns. Every method takes and gives whole
// numbers, so that node and .NET can be held to each other call by call (`RunVirt.cs` is
// .NET's side). No method is marked: every one is tried.
using System;
using System.Collections.Generic;

public interface IScored
{
    int Score(int bonus);
    int Weight { get; }
}

public interface INamed
{
    int Code();
}

public abstract class Shape : IScored
{
    public int Made;
    public int Order = 7;
    protected Shape(int made) { Made = made * 10 + Kind(); }
    public abstract int Area();
    public virtual int Kind() => 1;
    public virtual int Score(int bonus) => Area() + bonus;
    public int Weight { get; set; } = 3;
    public abstract int Sides { get; }
    public virtual int Edge => Sides * 2;
}

public class Square : Shape
{
    public int Side;
    public Square(int side) : base(side) { Side = side; }
    public override int Area() => Side * Side;
    public override int Kind() => 2;
    public override int Sides => 4;
}

public sealed class Cube : Square, INamed
{
    public int Depth = 5;
    public Cube(int side) : base(side + 1) { Depth += side; }
    public override int Area() => base.Area() * 6;
    public override int Score(int bonus) => base.Score(bonus) * 2 + Depth;
    public int Code() => 900 + Side;
}

public class Circle : Shape, INamed
{
    public int R;
    public Circle(int r) : base(r) { R = r; }
    public override int Area() => 3 * R * R;
    public override int Sides => 0;
    public override int Edge => 6 * R;
    int INamed.Code() => 100 + R;
}

public sealed class Ring : Circle
{
    public int Hole;
    public Ring(int r, int hole) : base(r) { Hole = hole; }
    public override int Area() => base.Area() - 3 * Hole * Hole;
    public override int Kind() => 4;
}

public sealed class Tag : INamed
{
    public int Code() => 7;
}

public class Counter
{
    public int Count;
    public virtual int Step() => ++Count;
}

public sealed class Twice : Counter
{
    public override int Step() { Count += 2; return Count; }
}

public abstract class Lonely
{
    public abstract int Value();
}

public sealed class Only : Lonely
{
    public int V;
    public override int Value() => V + 1;
}

public static class Virt
{
    static Shape Make(int which, int size) => which switch
    {
        0 => new Square(size),
        1 => new Cube(size),
        2 => new Circle(size),
        _ => new Ring(size, 1),
    };

    public static int Areas(int n)
    {
        var shapes = new List<Shape>();
        for (int i = 0; i < n; i++) shapes.Add(Make(i & 3, i + 1));
        int total = 0;
        foreach (Shape s in shapes) total = total * 3 + s.Area() + s.Kind() * 1000;
        return total;
    }

    public static int Scores(int n, int bonus)
    {
        var all = new IScored[n];
        for (int i = 0; i < n; i++) all[i] = Make((i * 7) & 3, i + 2);
        int total = 0;
        for (int i = 0; i < n; i++) total = total * 5 + all[i].Score(bonus) + all[i].Weight;
        return total;
    }

    public static int Made(int which, int size)
    {
        Shape s = Make(which, size);
        return s.Made * 100 + s.Order + s.Sides * 7 + s.Edge;
    }

    public static int Codes(int n)
    {
        var named = new List<INamed>();
        for (int i = 0; i < n; i++)
        {
            Shape s = Make(i & 3, i);
            if (s is INamed one) named.Add(one);
            else named.Add(new Tag());
        }
        int total = 0;
        foreach (INamed one in named) total = total * 7 + one.Code();
        return total;
    }

    public static int Tests(int which)
    {
        Shape s = Make(which, 3);
        int bits = 0;
        if (s is Square) bits |= 1;
        if (s is Cube) bits |= 2;
        if (s is Circle) bits |= 4;
        if (s is Ring) bits |= 8;
        if (s is INamed) bits |= 16;
        if (s is IScored) bits |= 32;
        if (s is Circle c && c.R == 3) bits |= 64;
        Square? q = s as Square;
        if (q != null) bits |= 128 + q.Side * 256;
        Ring? r = s as Ring;
        if (r == null) bits |= 1 << 20;
        return bits;
    }

    public static int Switched(int which) => Make(which, 2) switch
    {
        Cube cube => cube.Depth * 10 + 1,
        Square square => square.Side * 10 + 2,
        Ring { } ring => ring.Hole * 10 + 3,
        Circle => 4,
        _ => 5,
    };

    public static int Cast(int which)
    {
        Shape s = Make(which, 4);
        Circle c = (Circle)s;
        return c.R * 10 + c.Area();
    }

    public static int CastNull(int n)
    {
        Shape? s = null;
        Square? q = (Square?)s;
        return q == null ? n + 1 : n;
    }

    public static int Nothing(int n)
    {
        Shape? s = n > 100 ? new Square(n) : null;
        return s!.Area();
    }

    public static int Counted(int n)
    {
        Counter one = (n & 1) == 0 ? new Counter() : new Twice();
        for (int i = 0; i < n; i++) one.Step();
        return one.Count;
    }

    public static int Lone(int n)
    {
        Lonely l = new Only { V = n };
        return l.Value();
    }

    public static int Guarded(int n)
    {
        Square? q = n > 3 ? new Square(n) : null;
        return q != null && q.Side > 4 ? q.Side : -1;
    }

    public static int Weighed(int n)
    {
        Shape s = Make(n & 3, n);
        s.Weight = n * 2;
        IScored scored = s;
        return scored.Weight + s.Weight;
    }

    public static int Handed(int n)
    {
        IMover m = (n & 1) == 0 ? new Walker() : new Leaper();
        int at = n, total = 0;
        for (int i = 0; i < 3; i++)
        {
            total += m.Move(ref at, out int moved, i + 1) + moved;
            m.Nudge(ref at);
        }
        return total * 1000 + at;
    }
}

// Values handed by `ref` and `out` through a call chosen as the step runs.
public interface IMover
{
    int Move(ref int at, out int moved, int by);
    void Nudge(ref int at);
}

public class Walker : IMover
{
    public int Move(ref int at, out int moved, int by) { at += by; moved = by; return at * 2; }
    public void Nudge(ref int at) => at -= 1;
}

public class Leaper : IMover
{
    public int Leaps;
    public int Move(ref int at, out int moved, int by) { Leaps++; moved = by * 3; at = at * 2 + moved; return Leaps; }
    public void Nudge(ref int at) { at *= 3; }
}
