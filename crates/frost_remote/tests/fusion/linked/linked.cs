// Fusion's: what static fields hold where objects hold one another as deep as a game goes
// (docs/fusion-native.md, "Static fields and the world"): lists of thousands of nodes, two
// fields that share nodes, a ring, a tree both deep and wide, and every other way one object
// of a class comes to hold another of it: through a class above it, a struct, a struct that
// may be none, an array, a list and a dictionary.
using System.Collections.Generic;
using Coldwave;

public class Node
{
    public int Number;
    public Node Next;
    public float Weight;
}

public class Branch
{
    public int Id;
    public Branch[] Twigs;
    public List<Branch> Leaves;
    public Branch Down;
}

public abstract class Part
{
    public int Id;
    public Part Below;
}

public class Bolt : Part
{
    public float Turns;
}

public class Plate : Part
{
    public Part Beside;
    public int Holes;
}

public struct Doors
{
    public Room Left;
    public int Open;
    public Room Right;
}

public class Room
{
    public int Id;
    public Doors Front;
    public Doors? Back;
    public Doors[] Walls;
    public List<Doors> Floors;
    public Dictionary<int, Room> Ways;
    public string Name;
}

[FusionCompile]
public static class Linked
{
    // The list, and two fields that hold nodes in the middle of it.
    static Node first, half, last;
    static List<Node> picked = new List<Node>();
    static Node ring;
    static Branch tree;
    static Part stack;
    static Room house;

    static Node Listed(int count, int from, Node rest)
    {
        for (int i = 0; i < count; i++) rest = new Node { Number = from + i, Weight = i * 0.5f, Next = rest };
        return rest;
    }

    static void Begin()
    {
        first = Listed(5000, 0, null);
        int at = 0;
        for (Node node = first; node != null; node = node.Next)
        {
            if (at == 2500) half = node;
            if (at % 1000 == 999) picked.Add(node);
            if (node.Next == null) last = node;
            at++;
        }
        ring = Listed(1200, 100000, null);
        Node end = ring;
        while (end.Next != null) end = end.Next;
        end.Next = ring;
        for (int level = 0; level < 1500; level++)
        {
            var twigs = new Branch[level % 5];
            for (int i = 0; i < twigs.Length; i++) twigs[i] = new Branch { Id = level * 10 + i };
            var leaves = new List<Branch>();
            for (int i = 0; i < level % 3; i++) leaves.Add(i == 1 ? null : new Branch { Id = -level, Twigs = twigs });
            // Deep by the last field, by an array's last element and by a list's.
            if (level % 7 == 3 && twigs.Length > 0) { twigs[twigs.Length - 1].Down = tree; tree = null; }
            if (level % 7 == 5) { leaves.Add(tree); tree = null; }
            tree = new Branch { Id = level, Twigs = twigs, Leaves = level % 2 == 0 || leaves.Count > 0 ? leaves : null, Down = tree };
        }
        for (int i = 0; i < 1100; i++)
        {
            if (i % 3 == 0) stack = new Plate { Id = i, Below = stack, Beside = i % 6 == 0 ? new Bolt { Id = -i, Turns = i * 0.25f } : stack, Holes = i };
            else stack = new Bolt { Id = i, Below = stack, Turns = i };
        }
        for (int i = 0; i < 900; i++) house = Built(i, house);
    }

    static Room Built(int i, Room inner)
    {
        var room = new Room { Id = i, Name = i % 4 == 0 ? null : "room " + i };
        room.Ways = new Dictionary<int, Room>();
        room.Ways[i] = room;
        room.Ways[i + 1] = null;
        room.Ways[i + 2] = i % 6 == 0 ? inner : null;
        room.Ways.Remove(i + 1);
        if (i % 6 == 1) room.Front = new Doors { Left = inner, Open = i, Right = room };
        if (i % 6 == 2) room.Back = new Doors { Left = room, Open = -i, Right = inner };
        if (i % 6 == 3) room.Walls = new Doors[] { new Doors { Open = 1 }, new Doors { Left = inner, Open = 2, Right = inner } };
        if (i % 6 == 4) { room.Floors = new List<Doors>(); room.Floors.Add(new Doors { Right = inner, Open = 3 }); room.Floors.Add(new Doors { Left = room }); }
        if (i % 6 == 5) { room.Front.Right = inner; room.Back = new Doors { Open = 7 }; room.Walls = new Doors[0]; }
        return room;
    }

    static Room Inner(Room room)
    {
        switch (room.Id % 6)
        {
            case 0: return room.Ways[room.Id + 2];
            case 1: return room.Front.Left;
            case 2: return room.Back.Value.Right;
            case 3: return room.Walls[1].Left;
            case 4: return room.Floors[0].Right;
            default: return room.Front.Right;
        }
    }

    public static void Step(float dt, MoteColumns mote)
    {
        int step = (int)mote.Seen[0] + 1;
        mote.Seen[0] = step;
        if (step == 1) Begin();
        // The list goes on: 300 more before it, as many let go of after the middle, and
        // numbers changed through the fields that share its nodes.
        first = Listed(300, step * 1000, first);
        for (int i = 0; i < 300 && half.Next != last; i++) half.Next = half.Next.Next;
        if (step % 8 == 0) half.Next = Listed(2400, step, half.Next);
        half.Number += step;
        picked[step % picked.Count].Weight += 1;
        ring = ring.Next;
        ring.Number -= step;
        Branch branch = tree;
        for (int i = 0; i < step && branch.Down != null; i++) branch = branch.Down;
        branch.Id += 1;
        if (step % 10 == 0) { branch.Leaves = new List<Branch>(); branch.Leaves.Add(tree); branch.Leaves.Add(branch); }
        stack = new Plate { Id = step, Below = stack.Below, Beside = stack, Holes = step };
        house = Built(house.Id + 1, house);
        double sum = 0;
        for (Node node = first; node != null; node = node.Next) sum = sum * 0.5 + node.Number + node.Weight;
        Node round = ring;
        for (int i = 0; i < 1200; i++) { sum += round.Number; round = round.Next; }
        for (Part part = stack; part != null; part = part.Below) sum += part.Id;
        for (Room room = house; room != null; room = Inner(room)) sum += room.Id + room.Ways.Count + (room.Name == null ? 0 : room.Name.Length);
        if (mote.Rows > 1) mote.Seen[1] = (float)sum;
    }
}
