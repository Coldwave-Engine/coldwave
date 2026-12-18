using Coldwave;

[State]
public struct Kept
{
    public int Steps;
}

public static class Main
{
    static int reads;

    public static void OnScene(string scene, ref Kept kept)
    {
        World.Spawn("Sum", name: "sum");
        for (int i = 0; i < 24; i++)
        {
            Thing flag = i % 3 == 0 ? World.Spawn("Flag") : World.Spawn("Flag", "Twin", "Aside");
            World.Set(flag, "Flag", "on", i % 2 == 0);
            World.Set(flag, "Flag", "count", i);
        }
    }

    static void Is(string what, bool got, bool wanted)
    {
        reads++;
        if (got != wanted) throw new System.InvalidOperationException($"{what} is {got}, but the step's span has {wanted}");
    }

    public static void Step(float dt, FlagColumns flag, TwinColumns twin, ref Kept kept)
    {
        reads = 0;
        int lit = 0;
        for (int row = 0; row < flag.Rows; row++)
        {
            int far = (row + 5) % flag.Rows;
            Thing thing = flag.Thing(row), other = flag.Thing(far);
            // The same thing's truth, written by the span and then read by its handle, beside
            // a number written the same way.
            flag.On[row] = !flag.On[row] ^ ((row + kept.Steps) % 3 == 0);
            flag.Count[row]++;
            Is("on", World.GetBool(thing, "Flag", "on"), flag.On[row]);
            if (World.Get(thing, "Flag", "count") != flag.Count[row]) throw new System.InvalidOperationException("count");
            if (World.Get(thing, "Flag", "on") != (flag.On[row] ? 1 : 0)) throw new System.InvalidOperationException("on as a number");
            // Another thing's: written this step for a row before this one, and as the step
            // found it for a row after.
            Is("other on", World.GetBool(other, "Flag", "on"), flag.On[far]);
            // A second truth of the same component, then the first again: no write is lost.
            flag.Lit[row] = flag.On[row] == (flag.Count[row] % 2 == 0);
            Is("lit", World.GetBool(thing, "Flag", "lit"), flag.Lit[row]);
            Is("on again", World.GetBool(thing, "Flag", "on"), flag.On[row]);
            // A second lent component with a field of the same name and place, and one not lent.
            int at = twin.Row(thing);
            if (at >= 0)
            {
                twin.On[at] = !flag.On[row];
                Is("twin on", World.GetBool(thing, "Twin", "on"), twin.On[at]);
                Is("aside", World.GetBool(thing, "Aside", "on"), true);
            }
            // By a name the compiler does not know: the call that finds the field by its text.
            string field = row % 2 == 0 ? "on" : "lit";
            Is("by name", World.GetBool(thing, "Flag", field), row % 2 == 0 ? flag.On[row] : flag.Lit[row]);
            if (flag.Lit[row]) lit++;
        }
        Thing sum = World.Find("sum");
        World.Set(sum, "Sum", "lit", lit);
        World.Set(sum, "Sum", "reads", reads);
        kept.Steps++;
    }
}
