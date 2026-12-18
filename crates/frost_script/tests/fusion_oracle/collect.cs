using System.Collections.Generic;
using Coldwave;

// The collector of the persistent heap (docs/fusion-native.md, "The collector"), against
// .NET: the first three classes are the program of the review that found the heap filling,
// as it was written; `Held` is every shape a static field can hold that a move
// could get wrong.
public struct Pt { public float X, Y; }
[FusionCompile] public class Book { public int Pages; public string Title; public Book Next; public int[] Marks; public Book(int pages) { Pages = pages; } }
[FusionCompile] public static class Lk {
  static string label = "hud"; static string mode = "idle"; static int n;
  public static int Rename(int k) { label = "hud" + k; return label.Length; }
  public static int Hud() { n++; string text = "score " + n; return text.Length; }
  public static int Mode() { n++; mode = (n & 1) == 0 ? "idle" : "run"; return mode.Length; }
}

// An object of no fields: it takes no memory, so what is made after it has its address.
[FusionCompile] public class Mark { }

// A struct that holds addresses, where it lies in a static field, an array and an object.
public struct Pair { public Book First; public int[] Marks; public int N; }

[FusionCompile]
public abstract class Limb
{
    public int Id;
    public abstract int Sum();
}

[FusionCompile]
public class Twig : Limb
{
    public string Name;
    public override int Sum() => Id + Name.Length;
}

[FusionCompile]
public class Fork : Limb
{
    public Limb Left, Right;
    public List<Limb> More;
    public Pair Kept;
    public override int Sum()
    {
        int sum = Id + (Left != null ? Left.Sum() : 0) + (Right != null ? Right.Sum() : 0);
        if (More != null) foreach (Limb one in More) sum += one.Sum() * 3;
        return sum + (Kept.First != null ? Kept.First.Pages : 0);
    }
}

[FusionCompile]
public static class Held
{
    // One object two fields hold; a ring of two; objects of no fields beside real ones.
    static Book a, b;
    static Book ring;
    static Mark none, other;
    // One string twice; an array of no elements twice.
    static string word = "w", same;
    static int[] nothing = new int[0];
    static int[] alsoNothing;
    static Pair pair;
    static Pair? maybe;
    static (Book Read, string Said) both;
    static Pair[] pairs = new Pair[3];
    static readonly List<List<string>> rows = new List<List<string>>();
    static readonly Dictionary<string, List<int>> index = new Dictionary<string, List<int>>();
    static readonly Dictionary<int, Book> shelf = new Dictionary<int, Book>();
    static Limb root;
    static Limb[] limbs = new Limb[4];
    static int n;

    public static int Share(int k)
    {
        n++;
        none = new Mark();
        a = new Book(k);
        b = a;
        other = new Mark();
        word = "w" + k;
        same = word;
        alsoNothing = nothing;
        return a.Pages + n;
    }

    // Written through one field and read through the other: still one object.
    public static int Shared(int k)
    {
        a.Pages += k;
        b.Title = "t" + k;
        a.Marks = new int[k & 3];
        int both = b.Pages * 100 + a.Title.Length * 10 + b.Marks.Length;
        return both + same.Length + word.Length + nothing.Length + alsoNothing.Length + (none != null ? 1 : 0) + (other != null ? 2 : 0);
    }

    public static int Ring(int k)
    {
        var one = new Book(k);
        var two = new Book(k + 1);
        one.Next = two;
        two.Next = one;
        ring = one;
        return ring.Next.Next.Pages;
    }

    public static int Round(int k)
    {
        ring = ring.Next;
        ring.Pages += k;
        return ring.Pages * 1000 + ring.Next.Pages + ring.Next.Next.Pages;
    }

    // Structs that hold addresses: a field, a nullable, a tuple, an array's elements.
    public static int Pairs(int k)
    {
        n++;
        pair = new Pair { First = new Book(k), Marks = new int[] { k, n }, N = n };
        if ((k & 1) == 0) maybe = pair;
        else maybe = null;
        both = (pair.First, "said" + k);
        pairs[k % 3] = new Pair { First = (k & 2) == 0 ? pair.First : new Book(k * 2), Marks = pair.Marks, N = k };
        int sum = pair.First.Pages + pair.Marks[1] + both.Read.Pages + both.Said.Length;
        if (maybe.HasValue) sum += maybe.Value.Marks[0] * 7;
        foreach (Pair one in pairs)
            if (one.First != null) sum += one.First.Pages + one.Marks.Length + one.N;
        // What the array's struct and the field's hold is one book, or another.
        pair.First.Pages += 1;
        return sum * 10 + (pairs[k % 3].First.Pages - k);
    }

    // Lists of lists and a dictionary of lists, grown and cut.
    public static int Rows(int k)
    {
        n++;
        var row = new List<string>();
        for (int i = 0; i <= k % 4; i++) row.Add("r" + n + "." + i);
        rows.Add(row);
        if (rows.Count > 3) rows.RemoveAt(0);
        string key = "k" + (k % 5);
        if (!index.TryGetValue(key, out List<int> list))
        {
            list = new List<int>();
            index.Add(key, list);
        }
        list.Add(n);
        if (list.Count > 2) index.Remove(key);
        int sum = 0, place = 1;
        foreach (List<string> one in rows)
            foreach (string cell in one) sum += cell.Length * place++ + cell[cell.Length - 1];
        foreach (var pair in index)
        {
            sum += pair.Key[1] * place++;
            foreach (int at in pair.Value) sum += at;
        }
        return sum;
    }

    // A dictionary of objects whose keys come and go, and the same objects in the ring.
    public static int Shelve(int k)
    {
        n++;
        if (shelf.ContainsKey(k % 7)) shelf.Remove(k % 7);
        else shelf.Add(k % 7, (k & 1) == 0 && a != null ? a : new Book(k));
        int sum = 0, place = 1;
        foreach (var pair in shelf) sum += (pair.Key + 1) * place++ + pair.Value.Pages;
        if (a != null) a.Pages += 1;
        return sum;
    }

    // Objects of a line of classes, held as the class above, one inside another, in a
    // list and an array at once.
    public static int Grow(int k)
    {
        n++;
        Limb twig = new Twig { Id = k, Name = "twig" + n };
        var fork = new Fork { Id = n, Left = twig, Right = root, More = new List<Limb>() };
        fork.More.Add(twig);
        if (limbs[k & 3] != null) fork.More.Add(limbs[k & 3]);
        fork.Kept = new Pair { First = a, Marks = nothing, N = k };
        limbs[k & 3] = twig;
        // Cut what hangs lower than three forks down.
        root = fork;
        Limb at = root;
        for (int depth = 0; depth < 3 && at is Fork down; depth++) at = down.Right;
        if (at is Fork last) last.Right = null;
        int sum = root.Sum();
        foreach (Limb one in limbs)
            if (one != null) sum += one.Sum();
        twig.Id += 1;
        return sum * 10 + (fork.More[0].Id - k);
    }

    // Which of what the fields hold are one object, after the heap was moved under them:
    // `==` and `!=` of objects, and a list's and an array's `IndexOf` and `Contains`.
    public static int Same(int k)
    {
        int bits = 0, at = 0;
        void Bit(bool on) { if (on) bits |= 1 << at; at++; }
        Bit(a == b);
        Bit(a != null && a == ring);
        Bit(ring != null && ring == ring.Next.Next);
        Bit(ring != null && ring != ring.Next);
        Bit(pair.First == both.Read);
        foreach (Pair one in pairs) Bit(one.First == pair.First);
        Bit(maybe.HasValue && maybe.Value.First == pair.First);
        foreach (var kept in shelf) Bit(kept.Value == a);
        foreach (Limb one in limbs) Bit(one == root);
        if (root is Fork fork)
        {
            Bit(fork.More.Contains(limbs[k & 3]));
            Bit(fork.Left == fork.More[0]);
            int found = fork.More.IndexOf(root);
            Bit(found >= 0);
            at += 2;
            bits += System.Array.IndexOf(limbs, fork.Left) << at;
        }
        return bits;
    }
}

// For the measurement of what a collection costs (`collect.rs`, the test left out of the
// gate): as many books as asked for, kept, and a call that makes nothing.
[FusionCompile]
public static class Big
{
    static readonly List<Book> books = new List<Book>();
    static int n;

    public static int Fill(int many)
    {
        for (int i = 0; i < many; i++)
        {
            var book = new Book(i);
            book.Title = "book" + (1000 + i % 9000);
            book.Marks = new int[4];
            books.Add(book);
        }
        return books.Count;
    }

    public static int Touch()
    {
        n++;
        return n + books.Count;
    }
}
