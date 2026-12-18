// Builds a road and drives the car along it: the same as fixtures/track/track.luau, call
// for call. The road is a mesh made once in `OnScene`, whose triangles are drawn and are
// the car's ground; three wedges are hulls of a mesh made there too; and every step the
// tether, a ribbon from the post to the car, is written again with `Mesh.Rewrite`.
using System.Collections.Generic;
using Coldwave;

public static class Track
{
    const double Length = 64;
    const int Stations = 65, Tether = 12;

    // The road's height at `x`: flat, but for a hump two metres high from x = -8 to 16.
    static double Height(double x) => x < -8 || x > 16 ? 0 : 1 + Maths.Cos((x - 4) / 12 * System.Math.PI);

    static void Road()
    {
        var points = new List<float>();
        var colors = new List<int>();
        var uvs = new List<float>();
        var triangles = new List<int>();
        // Four corners a station across the road: the top of the left kerb, the road's two
        // edges, the top of the right kerb.
        for (int i = 0; i < Stations; i++)
        {
            double x = -Length / 2 + i * Length / (Stations - 1);
            double y = Height(x);
            int kerb = i % 2 == 0 ? 0xd03030 : 0xf0f0f0;
            (double z, double up, int color)[] sides = { (-3.5, 0.3, kerb), (-3, 0, 0x50535a), (3, 0, 0x50535a), (3.5, 0.3, kerb) };
            foreach (var side in sides)
            {
                points.Add((float)x);
                points.Add((float)(y + side.up));
                points.Add((float)side.z);
                colors.Add(side.color);
                uvs.Add((float)(x / 4));
                uvs.Add((float)((side.z + 3.5) / 7));
            }
        }
        // Each pair of stations is three strips, each two triangles facing up; corners
        // counted from 0.
        for (int i = 0; i < Stations - 1; i++)
        {
            for (int strip = 0; strip < 3; strip++)
            {
                int a = i * 4 + strip, b = (i + 1) * 4 + strip;
                triangles.AddRange(new[] { a, a + 1, b, b, a + 1, b + 1 });
            }
        }
        Mesh.Make("road", points.ToArray(), triangles.ToArray(), colors: colors.ToArray(), uvs: uvs.ToArray());
    }

    // The tether's corners: a ribbon down a sagging curve from the post's top to the car,
    // two corners a point, one above the other.
    static float[] TetherPoints()
    {
        Thing car = World.Find("car");
        double ax = -28, ay = 3, az = -6;
        double bx = World.Get(car, "Transform", "x"), by = World.Get(car, "Transform", "y"), bz = World.Get(car, "Transform", "z");
        var points = new float[(Tether + 1) * 6];
        for (int i = 0; i <= Tether; i++)
        {
            double t = (double)i / Tether;
            double x = ax + (bx - ax) * t, y = ay + (by - ay) * t - 6 * t * (1 - t), z = az + (bz - az) * t;
            for (int k = 0; k < 2; k++)
            {
                double up = k == 0 ? 0.12 : -0.12;
                points[i * 6 + k * 3] = (float)x;
                points[i * 6 + k * 3 + 1] = (float)(y + up);
                points[i * 6 + k * 3 + 2] = (float)z;
            }
        }
        return points;
    }

    public static void OnScene(string scene)
    {
        Road();
        var triangles = new List<int>();
        for (int i = 0; i < Tether; i++)
        {
            int a = i * 2;
            triangles.AddRange(new[] { a, a + 2, a + 1, a + 1, a + 2, a + 3 });
        }
        Mesh.Make("tether", TetherPoints(), triangles.ToArray());
        // A wedge: a square foot and a ridge, its corners about its middle.
        Mesh.Make("wedge",
            new float[] { -0.5f, -0.4f, -0.5f, 0.5f, -0.4f, -0.5f, 0.5f, -0.4f, 0.5f, -0.5f, -0.4f, 0.5f, 0, 0.4f, -0.5f, 0, 0.4f, 0.5f },
            new[] { 0, 1, 2, 0, 2, 3, 0, 4, 1, 3, 2, 5, 0, 3, 5, 0, 5, 4, 1, 4, 5, 1, 5, 2 },
            colors: new[] { 0x29adff, 0x29adff, 0x29adff, 0x29adff, 0xffffff, 0xffffff });
        for (int i = 1; i <= 3; i++)
        {
            Thing wedge = World.Spawn("Transform", "Mesh", "Collider", "Body");
            World.Set(wedge, "Transform", "x", 10 + i * 4);
            World.Set(wedge, "Transform", "y", 4 + i);
            World.Set(wedge, "Transform", "z", -2.6);
            World.Set(wedge, "Mesh", "file", "wedge");
            World.Set(wedge, "Collider", "shape", "hull");
        }
    }

    // What a player's keys would write into `Vehicle`, by the step: pull away, climb the
    // hump, and brake once down the far side.
    static readonly double[][] Plan =
    {
        new double[] { 30, 0.5, 0, 0 },
        new double[] { 320, 0, 0, 1 },
    };

    public static void Step(float dt)
    {
        Thing car = World.Find("car"), tally = World.Find("tally");
        double at = World.Get(tally, "Tally", "step");
        World.Set(tally, "Tally", "step", at + 1);
        foreach (double[] leg in Plan)
        {
            if (at != leg[0]) continue;
            World.Set(car, "Vehicle", "forward", leg[1]);
            World.Set(car, "Vehicle", "right", leg[2]);
            World.Set(car, "Vehicle", "brake", leg[3]);
        }
        Mesh.Rewrite("tether", TetherPoints());
        double touching = at > 30 ? World.Get(car, "Vehicle", "touching") : 4;
        World.Set(tally, "Tally", "least", System.Math.Min(World.Get(tally, "Tally", "least"), touching));
        double heights = 0;
        foreach (Wheel wheel in Physics.Wheels(car)!) heights += wheel.Y;
        World.Set(tally, "Tally", "heights", World.Get(tally, "Tally", "heights") + heights);
        World.Set(tally, "Tally", "top", System.Math.Max(World.Get(tally, "Tally", "top"), World.Get(car, "Transform", "y")));
    }
}
