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
        for (int i = 0; i < 40; i++)
        {
            Thing cell = i % 4 == 0 ? World.Spawn("Cell") : World.Spawn("Cell", "Twin", "Aside");
            World.Set(cell, "Cell", "near", World.Random() * 100);
            World.Set(cell, "Cell", "whole", i);
        }
    }

    static void Is(string what, double got, double wanted)
    {
        reads++;
        if (got != wanted) throw new System.InvalidOperationException($"{what} is {got}, but the step's span has {wanted}");
    }

    public static void Step(float dt, CellColumns cell, TwinColumns twin, ref Kept kept)
    {
        reads = 0;
        double total = 0;
        for (int row = 0; row < cell.Rows; row++)
        {
            Thing thing = cell.Thing(row), other = cell.Thing((row + 7) % cell.Rows);
            // The same thing's field, written by the span and then read by its handle.
            cell.Near[row] = cell.Near[row] * 0.75f + row + kept.Steps * 0.01f;
            Is("near", World.Get(thing, "Cell", "near"), cell.Near[row]);
            cell.Far[row] += cell.Near[row] / 3.0;
            Is("far", World.Get(thing, "Cell", "far"), cell.Far[row]);
            cell.Whole[row] = unchecked(cell.Whole[row] * 31 + row);
            Is("whole", World.Get(thing, "Cell", "whole"), cell.Whole[row]);
            cell.Plain[row] = unchecked(cell.Plain[row] * 2654435761u + 7u);
            Is("plain", World.Get(thing, "Cell", "plain"), cell.Plain[row]);
            // Another thing's, whose column is lent: written this step for a row before this
            // one, and as the step found it for a row after.
            Is("other near", World.Get(other, "Cell", "near"), cell.Near[(row + 7) % cell.Rows]);
            // Written, then another column read, then the first again: no write is lost.
            cell.Near[row] += 0.5f;
            Is("far again", World.Get(thing, "Cell", "far"), cell.Far[row]);
            Is("near again", World.Get(thing, "Cell", "near"), cell.Near[row]);
            // A second lent component with a field of the same name and place, and one not lent.
            int at = twin.Row(thing);
            if (World.Has(thing, "Twin") != at >= 0) throw new System.InvalidOperationException("Has and Row differ");
            if (at >= 0)
            {
                twin.Near[at] = cell.Near[row] - 1f;
                twin.Whole[at]++;
                Is("twin near", World.Get(thing, "Twin", "near"), twin.Near[at]);
                Is("twin whole", World.Get(thing, "Twin", "whole"), twin.Whole[at]);
                Is("aside", World.Get(thing, "Aside", "near"), 1.5);
            }
            // By a name the compiler does not know: the call that finds the field by its text.
            string field = row % 2 == 0 ? "near" : "far";
            Is("by name", World.Get(thing, "Cell", field), row % 2 == 0 ? cell.Near[row] : cell.Far[row]);
            total += cell.Near[row] + cell.Far[row];
        }
        Thing sum = World.Find("sum");
        World.Set(sum, "Sum", "total", total);
        World.Set(sum, "Sum", "reads", reads);
        kept.Steps++;
    }
}
