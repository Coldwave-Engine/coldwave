"""Writes the swing fixture's creature, imp.shape.toml: a model as text, whose hair, ears,
cape and belly are chains of joints for `Swing` to move. It stands 0.9 m to the top of its
head, facing +z. Run it from anywhere: python3 make.py.

  ear.l, ear.r   four joints each, up and out from the head
  hair.1 to .11  a bob: eleven strands of three joints round the head from ear to ear
  cape.1 to .9   nine strands of five joints side by side down the back
  belly          the front of the body, which turns about the spine
"""

import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
out = [
    "# An imp, written by make.py: what hangs from it is chains of joints (`Swing`).",
    "detail = 0.011",
    "triangles = 14000",
]


def at(p):
    return "[" + ", ".join(f"{v:.4g}" for v in p) + "]"


def bone(name, p, parent=None):
    out.append(f'\n[bone."{name}"]\nat = {at(p)}' + (f'\nparent = "{parent}"' if parent else ""))


def part(name, bone, solid, color, *more):
    out.append(f'\n[part."{name}"]\n{solid}\ncolor = {color}\nbone = "{bone}"')
    out.extend(more)


def chain(name, points, parent, radii, color, blend, into=None):
    """Joints at every point but the last, and a tube from each to the next."""
    for i, p in enumerate(points[:-1]):
        joint = name if i == 0 else f"{name}.{i + 1}"
        bone(joint, p, parent if i == 0 else (name if i == 1 else f"{name}.{i}"))
        q = [b - a for a, b in zip(p, points[i + 1])]
        more = [f"at = {at(p)}", f"blend = {blend}"]
        if into:
            more.append(f'in = "{into}"')
        part(f"{joint} skin", joint, f'tube = [[0, 0, 0], {at(q)}]\nradius = [{radii[i]}, {radii[i + 1]}]\ncap = "round"', color, *more)


FUR, PALE, HAIR, WOOL = "0xb9835a", "0xecd9bd", "0x3a2420", "0x9c2f2b"

bone("hips", [0, 0.24, 0])
bone("chest", [0, 0.46, 0], "hips")
bone("neck", [0, 0.56, 0], "chest")
bone("head", [0, 0.72, 0], "neck")
bone("belly", [0, 0.36, 0], "hips")
bone("belly.end", [0, 0.31, 0.2], "belly")

part("body", "hips", "sphere = [0.17, 0.2, 0.15]", FUR, "at = [0, 0.34, 0]")
part("belly", "belly", "sphere = [0.16, 0.15, 0.14]", PALE, "at = [0, 0.32, 0.075]", "blend = 0.05")
part("chest", "chest", "sphere = [0.13, 0.1, 0.11]", FUR, "at = [0, 0.49, 0]", "blend = 0.06")
part("head", "head", "sphere = [0.185, 0.165, 0.165]", FUR, "at = [0, 0.72, 0]", "blend = 0.03")
part("snout", "head", "sphere = [0.08, 0.055, 0.06]", PALE, "at = [0, 0.67, 0.14]", "blend = 0.02")
part("nose", "head", "sphere = [0.024, 0.018, 0.018]", "0x2a1a18", "at = [0, 0.695, 0.195]")
for side, x in (("l", 1), ("r", -1)):
    part(f"eye {side}", "head", "sphere = 0.026", "0x15100f", f"at = [{0.068 * x}, 0.75, 0.138]")
    part(f"glint {side}", "head", "sphere = 0.0085", "0xffffff", f"at = [{0.06 * x}, 0.76, 0.161]")
    part(f"leg {side}", "hips", "capsule = [0.05, 0.2]", FUR, f"at = [{0.08 * x}, 0.12, 0]", "blend = 0.03")
    part(f"foot {side}", "hips", "sphere = [0.055, 0.035, 0.085]", PALE, f"at = [{0.08 * x}, 0.035, 0.035]", "blend = 0.02")
    part(f"arm {side}", "chest", f"tube = [[0, 0, 0], [{0.09 * x}, -0.1, 0.03], [{0.1 * x}, -0.17, 0.09]]\nradius = [0.045, 0.034]\ncap = \"round\"", FUR, f"at = [{0.1 * x}, 0.5, 0.02]", "blend = 0.02")
    points = [[x * (0.085 + 0.035 * i + 0.012 * i * i), 0.84 + 0.115 * i - 0.009 * i * i, -0.012 * i] for i in range(5)]
    chain(f"ear.{side}", points, "head", [0.042, 0.05, 0.052, 0.044, 0.024], FUR, 0.012)

for k in range(11):
    # Round the back from one side of the face to the other.
    turn = math.radians(-120 + 240 * k / 10)
    sx, sz = math.sin(turn), -math.cos(turn)
    ring = [(0.15, 0.825), (0.197, 0.745), (0.208, 0.655), (0.2, 0.575)]
    points = [[r * sx, y, r * sz] for r, y in ring]
    chain(f"hair.{k + 1}", points, "head", [0.048, 0.05, 0.05, 0.034], HAIR, 0.014)
part("crown", "head", "sphere = [0.178, 0.1, 0.165]", HAIR, "at = [0, 0.805, -0.02]", "blend = 0.02")

for k in range(9):
    # A sheet: flat pieces side by side, each other strand a little out, as cloth folds.
    turn = -64 + 128 * k / 8
    sx, sz = math.sin(math.radians(turn)), -math.cos(math.radians(turn))
    out_by = 0.007 if k % 2 else -0.004
    spots = [(0.17 + 0.026 * i + (out_by if i else 0), 0.545 - 0.093 * i) for i in range(6)]
    lean = math.degrees(math.atan2(0.026, 0.093))
    for i, (r, y) in enumerate(spots[:-1]):
        joint = f"cape.{k + 1}" + (f".{i + 1}" if i else "")
        above = "chest" if i == 0 else f"cape.{k + 1}" + (f".{i}" if i > 1 else "")
        bone(joint, [r * sx, y, r * sz], above)
        r, y = (r + spots[i + 1][0]) / 2, (y + spots[i + 1][1]) / 2
        wide = 2 * r * math.tan(math.radians(8)) * 1.35
        part(f"{joint} skin", joint, f"box = [{wide:.4g}, 0.112, 0.03]", WOOL, f"at = {at([r * sx, y, r * sz])}", f"turn = [{-lean:.4g}, {180 - turn:.4g}, 0]", "round = 0.012", "blend = 0.014")
part("collar", "chest", "torus = [0.115, 0.03]", WOOL, "at = [0, 0.555, 0]", "blend = 0.015")
part("clasp", "chest", "sphere = [0.028, 0.028, 0.016]", "0xe0b04a", "at = [0, 0.545, 0.142]")

with open(os.path.join(HERE, "imp.shape.toml"), "w") as file:
    file.write("\n".join(out) + "\n")
