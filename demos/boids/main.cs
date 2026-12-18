// Same cell visits, linked-list order and double arithmetic as main.luau.
// Component columns are the C# fast path. All arrays are scratch rebuilt each step.
using System;
using Coldwave;

public static class Main
{
    static double Wrap(double x, int width) => x - Math.Floor(x / width) * width;

    public static void OnScene(string scene)
    {
        int count = (int)Math.Floor(Tuning.Get("count"));
        for (int i = 0; i < count; i++)
        {
            double x = World.Random() * 960, y = World.Random() * 480;
            double vx = (World.Random() - 0.5) * 140, vy = (World.Random() - 0.5) * 140;
            Thing e = World.Spawn("Transform", "Boid", "Sprite");
            World.Set(e, "Transform", "x", x);
            World.Set(e, "Transform", "y", y);
            World.Set(e, "Boid", "vx", vx);
            World.Set(e, "Boid", "vy", vy);
            World.Set(e, "Sprite", "image", "art/boid.png");
            World.Set(e, "Sprite", "w", 10);
            World.Set(e, "Sprite", "h", 6);
            World.Set(e, "Sprite", "tint", 0x83e8c1);
        }
        World.Set(World.Find("count"), "Text", "text", count + " BOIDS / GRID 24 x 12 / RADIUS 40");
    }

    public static void Step(float delta, BoidColumns boids, TransformColumns transforms)
    {
        if (Input.Held("reset")) { Scene.Load("scene.toml"); return; }
        double dt = delta;
        int n = boids.Rows;
        var rows = new int[n];
        var xs = new double[n]; var ys = new double[n];
        var vxs = new double[n]; var vys = new double[n];
        var heads = new int[288]; var nexts = new int[n];
        Array.Fill(heads, -1);
        for (int i = 0; i < n; i++)
        {
            int row = transforms.Row(boids.Thing(i));
            rows[i] = row;
            double x = transforms.X[row], y = transforms.Y[row];
            xs[i] = x; ys[i] = y; vxs[i] = boids.Vx[i]; vys[i] = boids.Vy[i];
            int cell = (int)Math.Floor(y / 40) * 24 + (int)Math.Floor(x / 40);
            nexts[i] = heads[cell]; heads[cell] = i;
        }
        bool gather = Input.Held("gather");
        for (int i = 0; i < n; i++)
        {
            double x = xs[i], y = ys[i], vx = vxs[i], vy = vys[i];
            int cx = (int)Math.Floor(x / 40), cy = (int)Math.Floor(y / 40);
            double sx = 0, sy = 0, ax = 0, ay = 0, ox = 0, oy = 0;
            int count = 0;
            for (int dy = -1; dy <= 1; dy++)
            {
                for (int dx = -1; dx <= 1; dx++)
                {
                    int cell = (int)Wrap(cy + dy, 12) * 24 + (int)Wrap(cx + dx, 24);
                    int j = heads[cell];
                    while (j != -1)
                    {
                        if (j != i)
                        {
                            double rx = xs[j] - x, ry = ys[j] - y;
                            if (rx > 480) rx -= 960; else if (rx < -480) rx += 960;
                            if (ry > 240) ry -= 480; else if (ry < -240) ry += 480;
                            double d2 = rx * rx + ry * ry;
                            if (d2 < 1600 && d2 > 0)
                            {
                                count++;
                                ax += vxs[j]; ay += vys[j]; ox += rx; oy += ry;
                                if (d2 < 144) { sx -= rx / d2; sy -= ry / d2; }
                            }
                        }
                        j = nexts[j];
                    }
                }
            }
            double fx = sx * 600, fy = sy * 600;
            if (count > 0)
            {
                fx += (ax / count - vx) * 0.8 + ox / count * 1.2;
                fy += (ay / count - vy) * 0.8 + oy / count * 1.2;
            }
            if (gather) { fx += (480 - x) * 0.3; fy += (240 - y) * 0.3; }
            vx += Math.Clamp(fx, -180, 180) * dt;
            vy += Math.Clamp(fy, -180, 180) * dt;
            double speed = Math.Sqrt(vx * vx + vy * vy);
            if (speed > 100) { vx = vx / speed * 100; vy = vy / speed * 100; }
            transforms.X[rows[i]] = (float)Wrap(x + vx * dt, 960);
            transforms.Y[rows[i]] = (float)Wrap(y + vy * dt, 480);
            boids.Vx[i] = (float)vx; boids.Vy[i] = (float)vy;
        }
    }
}
