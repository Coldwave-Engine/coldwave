using Coldwave;

// Classes of this script's own, numbered before or after the library's, and a library
// class's object kept in a static field: the world keeps the object with its class's number.
[FusionCompile]
public abstract class Order_first { public int Age; }

[FusionCompile]
public sealed class Order_first_a : Order_first { }

[FusionCompile]
public static class Script_first
{
    static readonly Mind mind = new Calm();
    static readonly Mood mood = new High();
    static readonly Order_first order = new Order_first_a();

    public static void Step(float dt, MoteColumns mote)
    {
        order.Age++;
        mote.Seen[0] = mind.Think(order.Age) + mood.Feel(order.Age);
    }
}
