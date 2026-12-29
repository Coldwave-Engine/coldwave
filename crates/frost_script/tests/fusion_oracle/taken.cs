// Structs copied out of memory into a name of which a method uses some numbers and not
// others (`fusion/emit/taken.rs`), and values named for one use (`fusion/emit/wide/alone.rs`):
// the copy is the element as it was when it was made, whatever becomes of the element after;
// an element that is not there, a list that is none and one that changed stop the step where
// .NET throws, though no number of the copy is asked for.
using System;
using System.Collections.Generic;
using Coldwave;

public struct Place { public float X, Y; public int Room; }
public struct Mark { public bool On; public Place At; public double Weight; public long Seed; public Place Home; }

public sealed class Holder { public Mark Held; public Mark[] Many = new Mark[0]; }

[FusionCompile]
public static class Taken
{
    static Mark kept;

    static Mark[] Marks(int n)
    {
        var made = new Mark[n];
        for (int i = 0; i < n; i++)
        {
            made[i].On = i % 3 != 1;
            made[i].At = new Place { X = i * 1.25f - 4f, Y = 7f - i * 0.5f, Room = i * 7 % 5 };
            made[i].Weight = i * 0.125 - 1.0;
            made[i].Seed = i * 40000000003L;
            made[i].Home = new Place { X = -i, Y = i * i, Room = 9 - i };
        }
        return made;
    }

    static int Bits(double x) { long bits = BitConverter.DoubleToInt64Bits(x); return (int)bits ^ (int)(bits >> 32); }
    static float Far(Mark mark) => mark.Home.Y - mark.At.X;
    static void Move(ref Mark mark) { mark.At.X += 100f; mark.On = !mark.On; }

    // One number, one of a struct inside it, a struct inside it whole, and all of it.
    public static int Uses(int which, int n)
    {
        Mark[] marks = Marks(n);
        int sum = 17;
        foreach (Mark mark in marks)
        {
            switch (which)
            {
                case 0: sum = sum * 31 + mark.Home.Room; break;
                case 1: sum = sum * 31 + (mark.On ? 1 : 0); break;
                case 2: { Place home = mark.Home; sum = sum * 31 + Bits(home.Y) + home.Room; break; }
                case 3: sum = sum * 31 + Bits(Far(mark)); break;
                case 4: { Mark other = mark; other.At.X += 1f; sum = sum * 31 + Bits(other.At.X) + Bits(mark.At.X); break; }
                default: sum = sum * 31 + (int)(mark.Seed >> 7) + Bits(mark.Weight); break;
            }
        }
        return sum;
    }

    // The element is written after it was copied: the copy is what it was.
    public static int Before(int n, int by)
    {
        Mark[] marks = Marks(n);
        int sum = 3;
        for (int i = 0; i < marks.Length; i++)
        {
            Mark was = marks[i];
            marks[i].At.X = by;
            marks[i].Seed += by;
            marks[i].On = !marks[i].On;
            sum = sum * 31 + Bits(was.At.X) + (int)was.Seed + Bits(marks[i].At.X) + (marks[i].On ? 1 : 0);
        }
        return sum;
    }

    // The copy is written, by a field, whole and by `ref`: the element is as it was.
    public static int Written(int n)
    {
        Mark[] marks = Marks(n);
        int sum = 5;
        for (int i = 0; i < marks.Length; i++)
        {
            Mark own = marks[i];
            own.At.Room += 50;
            if (i % 2 == 0) own = marks[marks.Length - 1 - i];
            if (i % 5 == 0) Move(ref own);
            sum = sum * 31 + own.At.Room + Bits(own.At.X) + marks[i].At.Room;
        }
        return sum;
    }

    // Nothing of the copy is used: the element must be there all the same.
    public static int Unused(int which, int n, int at)
    {
        Mark[] marks = Marks(n);
        var list = new List<Mark>(marks);
        int sum = 1;
        switch (which)
        {
            case 0: { Mark one = marks[at]; sum++; break; } // stop: no such element
            case 1: { Mark one = list[at]; sum++; break; } // stop: no such item
            case 2: foreach (Mark one in list) { if (sum++ == at) list.Add(one); } break; // stop: the list changed
            case 3: { Holder? none = at < 0 ? null : new Holder(); Mark one = none!.Held; sum++; break; } // stop: none
            default: foreach (Mark one in marks) sum++; break;
        }
        return sum + list.Count;
    }

    // Two names spelled alike, each using what the other does not; a field of an object and of
    // a static field, copied.
    public static int Alike(int n)
    {
        Mark[] marks = Marks(n);
        int sum = 11;
        foreach (Mark mark in marks) sum = sum * 31 + mark.At.Room;
        foreach (Mark mark in marks) sum = sum * 31 + Bits(mark.Weight);
        var holder = new Holder { Many = marks };
        if (n > 1) { holder.Held = marks[1]; kept = marks[n - 1]; }
        Mark held = holder.Held, last = kept;
        holder.Held.At.Room = -1; kept.Home.X = -1f;
        return sum * 31 + held.At.Room + Bits(last.Home.X) + holder.Many.Length;
    }

    // Values named for one use in a loop that writes arrays, in line and across: the array
    // written may be the one that was read.
    public static int Named(int which, int n)
    {
        var xs = new float[n]; var ys = new float[n]; var ks = new int[n];
        for (int i = 0; i < n; i++) { xs[i] = i * 0.75f - 3f; ks[i] = i * 13 % 7; }
        switch (which)
        {
            case 0: for (int i = 0; i < n; i++) { float x = xs[i]; float y = x * 2f; ys[i] = y; } break;
            case 1: for (int i = 0; i < n; i++) { float x = xs[i]; ys[i] = 1f; xs[i] = x + 1f; } break;
            case 2: for (int i = 0; i < n; i++) { float x = xs[i]; ys[i] = x * x; } break;
            case 3: for (int i = 0; i < n; i++) { float x = xs[i]; float y = ys[i]; xs[i] = y - 1f; ys[i] = x; } break;
            case 4: for (int i = 0; i < n; i++) { int k = ks[i]; double d = k; ys[i] = (float)(d * 0.1); } break;
            case 5: for (int i = 0; i < n; i++) { float x = xs[i]; float y = x > 2f ? x : -x; xs[i] = y; } break;
            default: for (int i = 0; i < n; i++) { int k = ks[i]; int j = k * 3; ks[i] = j ^ i; } break;
        }
        int sum = 0;
        for (int i = 0; i < n; i++) sum = sum * 31 + Bits(xs[i]) + Bits(ys[i]) * 7 + ks[i];
        return sum;
    }
}
