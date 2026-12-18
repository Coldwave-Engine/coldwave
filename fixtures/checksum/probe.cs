using Coldwave;
public static class ProbeScript
{
    public static void OnScene(string name) { World.Print(World.Checksum()); }
    public static void Step(float dt)
    {
        World.Print(World.Checksum());
        Thing probe = World.Find("probe");
        World.Set(probe, "Probe", "n", World.Get(probe, "Probe", "n") + 1);
        World.Print(World.Checksum());
    }
}
