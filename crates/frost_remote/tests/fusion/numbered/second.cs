using Coldwave;

// Classes of this script's own, numbered before or after the library's, and a library
// class's object kept in a static field: the world keeps the object with its class's number.
[FusionCompile]
public abstract class Order_second { public int Age; }

[FusionCompile]
public sealed class Order_second_a : Order_second { }

[FusionCompile]
public static class Script_second
{
    static readonly Mind mind = new Keen();
    static readonly Mood mood = new Low();
    static readonly Order_second order = new Order_second_a();

    public static void Step(float dt, MoteColumns mote)
    {
        order.Age++;
        mote.Seen[0] = mind.Think(order.Age) + mood.Feel(order.Age);
    }
}
