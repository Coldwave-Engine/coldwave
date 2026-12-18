using Coldwave;

[State]
public struct Run
{
    public int Steps;
    public double Sum;
}

public static class Interop
{
    public static void Step(float dt, ref Run run, TransformColumns transform)
    {
        Thing thing = World.Find("thing");
        int kind = run.Steps++ / 120;
        double sum = 0;
        switch (kind)
        {
            case 0:
                for (int i = 0; i < 8192; i++) sum += World.Get(thing, "Transform", "x");
                break;
            case 1:
                for (int i = 0; i < 8192; i++) World.Set(thing, "Transform", "x", i);
                break;
            case 2:
                for (int i = 0; i < 8192; i++) sum += World.Find("thing").Place;
                break;
            case 3:
                for (int i = 0; i < 8192; i++) sum += World.Has(thing, "Sprite") ? 1 : 0;
                break;
            case 4:
                for (int i = 0; i < 8192; i++) sum += Maths.Sin(i * 0.001);
                break;
            case 5:
                for (int i = 0; i < 8192; i++)
                    for (int row = 0; row < transform.Rows; row++) transform.X[row] += 1;
                sum = transform.X[0];
                break;
        }
        run.Sum = sum;
    }
}
