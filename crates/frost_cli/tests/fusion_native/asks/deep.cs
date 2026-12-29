using Coldwave;

[State]
public struct Asks
{
    public int N, Answered, Path;
    public double Sum;
}

public static class Asker
{
    public static void Step(float dt, ref Asks asks)
    {
        Thing crate = World.Find("crate"), ball = World.Find("ball"), door = World.Find("door"), floor = World.Find("floor");
        int n = ++asks.N, answered = asks.Answered;
        double sum = asks.Sum;
        void Add(int question, bool answers, double value)
        {
            if (answers) answered |= 1 << question;
            sum = sum * 0.97 + value;
        }
        Hit? ray = Physics.Raycast(0.1, 10, 0.2, 0.1, -3, 0, 30);
        Add(0, ray != null, (ray?.Fraction ?? -1) + (ray?.Ny ?? 0) * 2 + (ray?.Z ?? 0));
        Hit? past = Physics.Raycast(0, 10, 0, 0, -1, 0, 30, Physics.All, crate);
        Add(1, past?.Thing.Equals(floor) ?? false, past?.Y ?? -1);
        if (n % 40 == 0) Add(2, Physics.Impulse(crate, new Vec3(1, 4, -1), new Vec3(0.3, 2.4, 0.1)), n);
        if (n % 55 == 0) Add(3, Physics.Impulse(ball, new Vec3(0, 3, 0.5)), n);
        Vec3 push = new Vec3(-2, 12, 0.5);
        Add(4, Physics.Force(ball, push) && Physics.Force(door, new Vec3(0, 0, push.X * 3), new Vec3(-2.4, 1.5, 2)), push.Y);
        JointState? hinge = Physics.Joint(door);
        if (hinge is JointState state) Add(5, state.At != 0 && Physics.Joint(floor) == null, state.At + state.Rate * 2 + state.Effort * 3 + state.Limit * 5 + state.Fx + state.Fy * 7 + state.Fz * 11);
        if (asks.Path != 0 && Nav.Path(asks.Path) is NavPath found)
        {
            asks.Path = 0;
            Add(6, found.Points.Length > 3 && found.Z.Length == found.Points.Length, found.Partial ? 1 : 2);
            for (int at = 0; at < found.Points.Length; at++) sum = sum * 0.97 + found.Points[at].X * 3 + found.Points[at].Y * 5 + found.Z[at];
        }
        if (n % 40 == 1) asks.Path = Nav.Request(-8, 0.5f, -8, 8, 0.5f, -6 + n / 40);
        World.Set(World.Find("tally"), "Tally", "sum", sum);
        (asks.Sum, asks.Answered) = (sum, answered);
    }
}
