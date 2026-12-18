// Rocks are dropped into the bowl, turned and scaled at random; each step a ball is cast
// across the bowl, a capsule down into it and a box along it, and a ball, a capsule and a
// box are placed and asked what touches them. The same as fixtures/quarry/quarry.luau,
// call for call.
using Coldwave;

public static class Quarry
{
    public static void OnScene(string scene)
    {
        for (int i = 1; i <= 40; i++)
        {
            double x = -5 + i % 6 * 2 + World.Random() * 0.3, z = -5 + i / 6 % 6 * 2 + World.Random() * 0.3;
            double yaw = World.Random() * 360, pitch = World.Random() * 90, roll = World.Random() * 90;
            var (qx, qy, qz, qw) = Quat.Turn(yaw, pitch, roll);
            double mirror = i % 5 == 0 ? -1 : 1;
            double sx = mirror * (0.8 + World.Random() * 0.8), sy = 0.8 + World.Random() * 0.8, sz = 0.8 + World.Random() * 0.8;
            Thing rock = World.Spawn("Rock", "Body", "Transform", "Mesh", "Collider");
            World.Set(rock, "Transform", "x", x);
            World.Set(rock, "Transform", "y", 5 + i / 36 * 1.5);
            World.Set(rock, "Transform", "z", z);
            World.Set(rock, "Transform", "qx", qx);
            World.Set(rock, "Transform", "qy", qy);
            World.Set(rock, "Transform", "qz", qz);
            World.Set(rock, "Transform", "qw", qw);
            World.Set(rock, "Transform", "sx", sx);
            World.Set(rock, "Transform", "sy", sy);
            World.Set(rock, "Transform", "sz", sz);
            World.Set(rock, "Mesh", "file", "art/rock.gltf");
            World.Set(rock, "Collider", "shape", "hull");
        }
    }

    static double Fraction(Hit? hit) => hit?.Fraction ?? 1;

    public static void Step(float dt)
    {
        Thing tally = World.Find("tally");
        double n = World.Get(tally, "Tally", "touched");
        // The ball across at knee height, the capsule down at a place that goes round, the
        // box along z.
        double turn = n % 360 * 0.0174533;
        Hit? across = Physics.CastSphere(-8, 1, -1, 0.8, 16, 0, 0);
        Hit? down = Physics.CastCapsule(4 * Maths.Cos(turn), 8, 4 * Maths.Sin(turn), 0.6, 1.6, 0, -10, 0);
        Hit? along = Physics.Cast(-2, 0.6, -8, 0.5, 0.5, 0.5, 0, 0, 16);
        World.Set(tally, "Tally", "across", Fraction(across));
        World.Set(tally, "Tally", "down", Fraction(down));
        World.Set(tally, "Tally", "along", Fraction(along));
        World.Set(tally, "Tally", "facing", down?.Ny ?? 0);
        World.Set(tally, "Tally", "went", World.Get(tally, "Tally", "went") + Fraction(across) + Fraction(down) + Fraction(along));
        int ball = Physics.OverlapSphere(0, 0.5, 0, 3).Length;
        int capsule = Physics.OverlapCapsule(2, 1, 0, 1, 3).Length;
        int box = Physics.Overlap(-2, 0.5, 2, 3, 1, 3).Length;
        World.Set(tally, "Tally", "ball", ball);
        World.Set(tally, "Tally", "capsule", capsule);
        World.Set(tally, "Tally", "box", box);
        World.Set(tally, "Tally", "touched", n + ball + capsule + box);
    }
}
