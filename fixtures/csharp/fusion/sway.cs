using Coldwave;
[FusionCompile] public static class Main
{
    public static void Step(float dt, TransformColumns transform)
    {
        for (int i = 0; i < transform.Rows; i++) transform.Y[i] += dt * 2f;
    }
}
