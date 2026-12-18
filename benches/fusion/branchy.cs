// A column loop of branches, as a game writes them: `if`s that change locals and columns,
// `double` in between, a whole number counted down.
using Coldwave;
[FusionCompile]
public static class Branchy
{
    public static void Step(float dt, BodyColumns body)
    {
        double step = dt;
        for (int i = 0; i < body.Rows; i++)
        {
            double heat = body.Heat[i] + 0.75 * step;
            int hp = body.Hp[i];
            if (heat > 1.0)
            {
                heat -= 1.0;
                hp -= 1;
            }
            if (hp <= 0)
            {
                hp = 100;
                heat = heat * 0.5;
            }
            else if (body.X[i] > 160f)
            {
                heat += 0.01;
            }
            body.Heat[i] = (float)heat;
            body.Hp[i] = hp;
        }
    }
}
