#!/usr/bin/env python3
"""Writes a C# game of a chosen size, to measure what a big game's C# costs to check,
reload and export.

    python3 benches/bigcs/make.py OUT_FOLDER [--scripts N] [--seed S]

The same arguments write the same bytes. Nothing is read; only OUT_FOLDER is written (and
emptied of the files this wrote before). The game is 2D: a yard of `THINGS` units, each
with a `Transform`, a `Unit` and a `Drive`, a board thing the scripts read, four libraries
every script is compiled with (two small, two large), and N scripts of a few hundred lines
each: a `[State]` struct, a line of classes, static lists and tables, and a `Step` that
loops over the columns and calls the libraries.
"""

import argparse
import os
import random

THINGS = 192
KINDS = 6


def library_calc():
    return """using System;
using Coldwave;

// Small helpers every script calls.
[FusionCompile]
public static class Calc
{
    public static double Clamp(double v, double lo, double hi) => v < lo ? lo : (v > hi ? hi : v);
    public static float ClampF(float v, float lo, float hi) => v < lo ? lo : (v > hi ? hi : v);
    public static double Lerp(double a, double b, double t) => a + (b - a) * t;
    public static int Wrap(int v, int n) { int r = v % n; return r < 0 ? r + n : r; }
    public static uint Hash(uint x) { x ^= x >> 16; x *= 0x7feb352dU; x ^= x >> 15; x *= 0x846ca68bU; x ^= x >> 16; return x; }
    public static int Sign(double v) => v > 0 ? 1 : (v < 0 ? -1 : 0);
    public static double Length(double x, double y) => Math.Sqrt(x * x + y * y);
    public static double Smooth(double t) { t = Clamp(t, 0, 1); return t * t * (3 - 2 * t); }
}
"""


def library_bus():
    return """using System;
using Coldwave;

// What one script says to the others: a count of each kind of event, read through the board.
[FusionCompile]
public static class Bus
{
    public const int KINDS = %d;
    public static int Channel(int script, int kind) => Calc.Wrap(script * 7 + kind, KINDS);
    public static double Weight(int kind) => 1.0 + kind * 0.25;
    public static int Mix(int a, int b) => (int)(Calc.Hash((uint)(a * 31 + b)) & 1023u);
}
""" % KINDS


def library_grid(rnd):
    """A large library: a grid of cells and many small queries over it."""
    out = ["using System;", "using System.Collections.Generic;", "using Coldwave;", "",
           "// The yard as a grid of cells: a large library every script is compiled with.",
           "[FusionCompile]", "public sealed class Grid", "{",
           "    public const int SIDE = 32;",
           "    public readonly int[] Count = new int[SIDE * SIDE];",
           "    public readonly double[] Heat = new double[SIDE * SIDE];",
           "    public readonly List<int> Busy = new List<int>();", "",
           "    public static int Cell(double x, double y) => Calc.Wrap((int)Math.Floor(x / 16), SIDE) + SIDE * Calc.Wrap((int)Math.Floor(y / 16), SIDE);", "",
           "    public void Clear() { for (int i = 0; i < Count.Length; i++) { Count[i] = 0; Heat[i] *= 0.5; } Busy.Clear(); }", "",
           "    public void Add(double x, double y, double heat)", "    {",
           "        int c = Cell(x, y);", "        if (Count[c] == 0) Busy.Add(c);", "        Count[c]++;", "        Heat[c] += heat;", "    }", ""]
    for m in range(48):
        a, b, c = rnd.randint(2, 9), rnd.randint(1, 7), rnd.randint(3, 13)
        out += [f"    public double Query{m}(double x, double y, int reach)", "    {",
                "        int c0 = Cell(x, y);", "        double sum = 0;",
                "        for (int dy = -reach; dy <= reach; dy++)", "        {",
                "            for (int dx = -reach; dx <= reach; dx++)", "            {",
                "                int c = Calc.Wrap(c0 + dx + dy * SIDE, SIDE * SIDE);",
                f"                if (Count[c] > {b % 3}) sum += Heat[c] * {a} - Count[c] * {c};",
                f"                else sum -= {b} * 0.125;",
                "            }", "        }",
                f"        return Calc.Clamp(sum / {a + c}, -1000, 1000);", "    }", ""]
    out += ["    public int Hottest()", "    {", "        int best = -1; double most = double.MinValue;",
            "        foreach (int c in Busy) if (Heat[c] > most) { most = Heat[c]; best = c; }", "        return best;", "    }", "}", ""]
    return "\n".join(out)


def library_rules(rnd):
    """A large library: a line of behaviours, each scoring a unit."""
    out = ["using System;", "using Coldwave;", "",
           "// How a unit weighs what to do: a line of classes, a large library every script is compiled with.",
           "[FusionCompile]", "public abstract class Behaviour", "{",
           "    public int Kind;", "    public double Bias;",
           "    public abstract double Score(double hp, double speed, double heat);",
           "    public virtual int Pick(int a, int b) => a > b ? a : b;", "}", ""]
    for k in range(24):
        p, q, r = rnd.randint(2, 11), rnd.randint(1, 9), rnd.randint(1, 5)
        out += ["[FusionCompile]", f"public sealed class Behaviour{k} : Behaviour", "{",
                f"    public Behaviour{k}() {{ Kind = {k}; Bias = {k} * 0.0625; }}",
                "    public override double Score(double hp, double speed, double heat)", "    {",
                f"        double s = hp * {p} * 0.01 - speed * {q} + Bias;",
                f"        if (heat > {r * 10}) s -= heat * 0.5;",
                f"        else s += Calc.Smooth(heat / {r * 10 + 1}.0) * {p};",
                "        return s;", "    }"]
        if k % 3 == 0:
            out += [f"    public override int Pick(int a, int b) => (a + b + {k}) % 2 == 0 ? a : b;"]
        out += ["}", ""]
    out += ["[FusionCompile]", "public static class Rules", "{",
            "    public static Behaviour Make(int kind)", "    {", "        switch (kind % 24)", "        {"]
    for k in range(24):
        out.append(f"            case {k}: return new Behaviour{k}();")
    out += ["            default: return new Behaviour0();", "        }", "    }", ""]
    for m in range(32):
        a, b = rnd.randint(2, 17), rnd.randint(1, 9)
        out += [f"    public static double Table{m}(int hp, int team, double t)", "    {",
                f"        double v = (hp % {a}) * {b} + team * {a + b};",
                f"        for (int i = 0; i < {b + 2}; i++) v = v * 0.5 + Math.Abs(Math.Sin(t + i)) * {a};",
                "        return v;", "    }", ""]
    out += ["}", ""]
    return "\n".join(out)


def script(i, rnd):
    """One script: a few hundred lines of gameplay over the yard's columns."""
    k = f"{i:04d}"
    n_orders = rnd.randint(3, 5)
    helpers = rnd.randint(18, 24)
    out = ["using System;", "using System.Collections.Generic;", "using Coldwave;", "",
           f"// Script {i} of the yard: its units' orders, its tally and its share of the grid.",
           f"[State] public struct Kept{k} {{ public int Turns; public int Orders; public double Sum; public double Best; public bool Calm; }}", "",
           "[FusionCompile]", f"public abstract class Order{k}", "{",
           "    public int Row;", "    public int Age;", "    public abstract double Push(double x, double y);", "}", ""]
    for o in range(n_orders):
        a, b = rnd.randint(1, 9), rnd.randint(2, 13)
        out += ["[FusionCompile]", f"public sealed class Order{k}x{o} : Order{k}", "{",
                "    public double Tx, Ty;",
                "    public override double Push(double x, double y)", "    {",
                f"        double d = Calc.Length(Tx - x, Ty - y) + {a};",
                f"        return Age < {b * 10} ? {b} / d : -{a} / d;", "    }", "}", ""]
    out += ["[FusionCompile]", f"public static class Yard{k}", "{",
            "    static int steps;",
            f"    static uint dice = {rnd.randint(1, 2**31)}u;",
            f"    static readonly List<Order{k}> orders = new List<Order{k}>();",
            "    static readonly Dictionary<int, int> seen = new Dictionary<int, int>();",
            "    static readonly double[] table = new double[64];",
            "    static readonly Grid grid = new Grid();",
            f"    static readonly Behaviour mind = Rules.Make({i});", "",
            "    static uint Next()", "    {", "        dice ^= dice << 13;", "        dice ^= dice >> 17;", "        dice ^= dice << 5;", "        return dice;", "    }", ""]
    for h in range(helpers):
        a, b, c = rnd.randint(2, 19), rnd.randint(1, 11), rnd.randint(3, 29)
        shape = rnd.randrange(4)
        out += [f"    static double Helper{h}(double x, double y, int hp)", "    {"]
        if shape == 0:
            out += [f"        double v = x * {a} * 0.01 + y * {b} * 0.01;",
                    f"        for (int i = 0; i < {b + 2}; i++)", "        {",
                    f"            v = v * 0.75 + table[(hp + i) & 63] * {c} * 0.001;",
                    f"            if (v > {a * 10}) v -= {a * 5};", "        }", "        return v;"]
        elif shape == 1:
            out += [f"        int key = (int)(Calc.Hash((uint)(hp * {a} + {c})) & 255u);",
                    "        if (seen.TryGetValue(key, out int was)) seen[key] = was + 1;",
                    "        else seen[key] = 1;",
                    f"        return seen[key] * {b} * 0.5 + Calc.Lerp(x, y, {c % 10} * 0.1);"]
        elif shape == 2:
            out += [f"        double s = Rules.Table{rnd.randrange(32)}(hp, {b}, x * 0.01);",
                    f"        s += grid.Query{rnd.randrange(48)}(x, y, {1 + b % 2});",
                    f"        return Calc.Clamp(s, -{c * 10}, {c * 10});"]
        else:
            out += [f"        double best = double.MaxValue;",
                    f"        foreach (Order{k} order in orders)", "        {",
                    "            double p = order.Push(x, y);",
                    "            if (p < best) best = p;", "        }",
                    f"        return best == double.MaxValue ? {a} : best * {b} + hp * 0.01;"]
        out += ["    }", ""]
    s1, s2 = rnd.randint(2, 9), rnd.randint(1, 7)
    out += [f"    public static void Step(float dt, ref Kept{k} kept, UnitColumns unit, DriveColumns drive, TransformColumns transform)", "    {",
            "        steps++;", "        kept.Turns++;",
            "        grid.Clear();",
            "        for (int i = 0; i < transform.Rows; i++) grid.Add(transform.X[i], transform.Y[i], unit.Hp[i] * 0.01);",
            "        for (int t = 0; t < table.Length; t++) table[t] = table[t] * 0.5 + (Next() & 1023u) * 0.001;", "",
            f"        // Orders come and go: every {s1 + 3} steps one more, at most 12.",
            f"        if (steps % {s1 + 3} == 0)", "        {",
            "            int row = (int)(Next() % (uint)Math.Max(1, unit.Rows));"]
    for o in range(n_orders):
        cond = "if" if o == 0 else "else if"
        tail = f"steps % {n_orders} == {o}" if o < n_orders - 1 else "true"
        out.append(f"            {cond} ({tail}) orders.Add(new Order{k}x{o} {{ Row = row, Tx = (Next() & 511u), Ty = (Next() & 511u) }});")
    out += ["            if (orders.Count > 12) orders.RemoveAt(0);", "            kept.Orders++;", "        }",
            f"        foreach (Order{k} order in orders) order.Age++;", "",
            "        double sum = 0;",
            f"        // This script's share of the yard: every {KINDS}th unit from row {i % KINDS}.",
            f"        for (int i = {i % KINDS}; i < unit.Rows; i += {KINDS})", "        {",
            "            double x = transform.X[i], y = transform.Y[i];",
            "            int hp = unit.Hp[i];",
            f"            double want = Helper{rnd.randrange(helpers)}(x, y, hp) - Helper{rnd.randrange(helpers)}(y, x, hp);",
            "            double score = mind.Score(hp, drive.Speed[i], grid.Heat[Grid.Cell(x, y)]);",
            f"            if (score > {s1}) drive.Vx[i] = Calc.ClampF(drive.Vx[i] + (float)(want * 0.001), -2f, 2f);",
            f"            else drive.Vy[i] = Calc.ClampF(drive.Vy[i] - (float)(want * 0.001), -2f, 2f);",
            "            transform.X[i] = (float)Calc.Clamp(transform.X[i] + drive.Vx[i] * dt * 30, 0, 511);",
            "            transform.Y[i] = (float)Calc.Clamp(transform.Y[i] + drive.Vy[i] * dt * 30, 0, 511);",
            f"            if (unit.Cool[i] > 0) unit.Cool[i]--;",
            f"            else if ((Next() & 63u) == {s2}) {{ unit.Cool[i] = {s1 * 10}; unit.Hp[i] = Math.Max(1, hp - {s2}); }}",
            "            sum += score * Bus.Weight(unit.Kind[i]);", "        }",
            "        kept.Sum = kept.Sum * 0.9 + sum * 0.1;",
            "        if (sum > kept.Best) kept.Best = sum;",
            "        kept.Calm = grid.Hottest() < 0 || kept.Sum < 0;",
            f"        if (steps % 120 == {i % 120}) World.Set(World.Find(\"board\"), \"Board\", \"said\", Bus.Mix({i}, kept.Turns));",
            "    }", "}", ""]
    return "\n".join(out)


def scene(rnd):
    out = ["# The yard: written by benches/bigcs/make.py.", "",
           "[board]", "Board = { said = 0 }", ""]
    for t in range(THINGS):
        out += [f"[unit{t}]",
                f"Transform = {{ x = {rnd.randint(0, 511)}.0, y = {rnd.randint(0, 511)}.0 }}",
                f"Unit = {{ hp = {rnd.randint(20, 100)}, team = {t % 2}, cool = 0, kind = {t % KINDS} }}",
                f"Drive = {{ vx = 0.0, vy = 0.0, speed = {rnd.randint(1, 4)}.0 }}", ""]
    return "\n".join(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out")
    parser.add_argument("--scripts", type=int, default=50)
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args()
    rnd = random.Random(args.seed)
    files = {
        "lib/Calc.cs": library_calc(),
        "lib/Bus.cs": library_bus(),
        "lib/Grid.cs": library_grid(rnd),
        "lib/Rules.cs": library_rules(rnd),
        "scene.toml": scene(rnd),
    }
    names = []
    for i in range(args.scripts):
        name = f"scripts/s{i:04d}.cs"
        names.append(name)
        files[name] = script(i, rnd)
    files["game.toml"] = "\n".join([
        f"# A C# game of {args.scripts} scripts, written by benches/bigcs/make.py (seed {args.seed}).",
        'scene = "scene.toml"',
        'libraries = ["lib/Calc.cs", "lib/Bus.cs", "lib/Grid.cs", "lib/Rules.cs"]',
        "scripts = [" + ", ".join(f'"{n}"' for n in names) + "]",
        f"seed = {args.seed}", "",
        "[csharp]", 'fusion = "native"', "",
        "[components]",
        "Unit = { hp = 100, team = 0, cool = 0, kind = 0 }",
        "Drive = { vx = 0.0, vy = 0.0, speed = 1.0 }",
        "Board = { said = 0 }", ""])
    # Only what an earlier run wrote is taken away: the scripts folder is this tool's.
    scripts = os.path.join(args.out, "scripts")
    if os.path.isdir(scripts):
        for old in os.listdir(scripts):
            if old.startswith("s") and old.endswith(".cs"):
                os.remove(os.path.join(scripts, old))
    for path, text in files.items():
        full = os.path.join(args.out, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    lines = sum(t.count("\n") for p, t in files.items() if p.endswith(".cs"))
    print(f"wrote {args.out}: {args.scripts} scripts, {lines} lines of C#")


if __name__ == "__main__":
    main()
