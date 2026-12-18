#!/usr/bin/env python3
"""Writes the glass fixture's scenes. Run it from anywhere: python3 fixtures/glass/make.py

Frosted glass (`Backdrop`), sheets whose fill alone is see-through (`Rect.alpha`), the line
of light along glass's top edge (`Border.light`) and light behind the interface (a radial
`Gradient` added as light, `Blend`), over a moving 3D scene (scene.toml, game.toml) and
over a moving 2D one (flat.toml, flat_scene.toml). The same input writes the same bytes;
only the standard library is used.
"""
import pathlib
import random

HERE = pathlib.Path(__file__).resolve().parent


def table(name, **parts):
    lines = [f"[{name}]"]
    for part, fields in parts.items():
        body = ", ".join(f"{k} = {v}" for k, v in fields.items())
        lines.append(f"{part} = {{ {body} }}" if body else f"{part} = {{}}")
    return "\n".join(lines) + "\n"


def words(text, style, color, layer):
    return {"text": f'"{text}"', "color": color, "layer": layer}, {"style": f'"{style}"'}


def interface():
    """The interface both scenes share: a glass panel of settings, a dark glass card that
    keeps its words readable over anything, a glass bar of actions, and soft light behind."""
    out = []
    # Light behind the glass: two round glows added to the picture, under the glass layer
    # so the glass blurs them too.
    for name, (x, y, color) in {"glow_a": (170, 250, "0x7c5cff"), "glow_b": (520, 110, "0x00d1ff")}.items():
        out.append(table(
            name,
            Transform={"x": x, "y": y},
            Screen={},
            Rect={"w": 300, "h": 300, "color": color, "alpha": 0.55, "layer": 5},
            Gradient={"to": color, "alpha": 0, "radial": "true", "r": 0.7},
            Blend={"add": 1},
        ))
    # A pale glass panel: a tenth of white, its fill alone see-through, what is on it whole.
    out.append(table(
        "panel",
        Transform={"x": 160, "y": 190},
        Screen={},
        Rect={"w": 250, "h": 250, "color": "0xffffff", "alpha": 0.1, "layer": 10},
        Corners={"r": 22},
        Border={"color": "0xffffff", "alpha": 0.28, "light": 0.55},
        Halo={"y": -10, "blur": 30, "alpha": 0.4},
        Backdrop={"blur": 16, "saturate": 1.6},
    ))
    text, font = words("Glass", "title", "0xffffff", 12)
    out.append(table("panel_title", Transform={"x": 160, "y": 280}, Screen={}, Text=text, Font=font))
    for at, (label, on) in enumerate([("Music", 0.7), ("Effects", 0.45), ("Shake", 0.9)]):
        y = 230 - at * 44
        # A row: a sheet a little whiter, its words and its slider whole on it.
        out.append(table(
            f"row_{at}",
            Transform={"x": 160, "y": y},
            Screen={},
            Rect={"w": 220, "h": 36, "color": "0xffffff", "alpha": 0.08, "layer": 11},
            Corners={"r": 12},
        ))
        text, font = words(label, "body", "0xffffff", 13)
        out.append(table(f"row_{at}_label", Transform={"x": 70, "y": y}, Screen={}, Text={**text, "align": 0}, Font=font))
        out.append(table(
            f"row_{at}_track",
            Transform={"x": 205, "y": y},
            Screen={},
            Rect={"w": 100, "h": 8, "color": "0x000000", "alpha": 0.3, "layer": 12},
            Corners={"r": 4},
        ))
        out.append(table(
            f"row_{at}_fill",
            Transform={"x": 155 + 50 * on, "y": y},
            Screen={},
            Rect={"w": 100 * on, "h": 8, "color": "0xffffff", "layer": 13},
            Corners={"r": 4},
            Halo={"color": "0xffffff", "alpha": 0.5, "y": 0, "blur": 8},
        ))
    # A dark glass card: black at two fifths under white words, readable over any scene.
    out.append(table(
        "card",
        Transform={"x": 480, "y": 220},
        Screen={},
        Rect={"w": 230, "h": 150, "color": "0x0b0d14", "alpha": 0.42, "layer": 10},
        Corners={"r": 18},
        Border={"color": "0xffffff", "alpha": 0.16, "light": 0.3},
        Halo={"y": -8, "blur": 24, "alpha": 0.45},
        Backdrop={"blur": 24, "saturate": 1.3},
    ))
    text, font = words("Wave 3", "title", "0xffffff", 12)
    out.append(table("card_title", Transform={"x": 480, "y": 260}, Screen={}, Text=text, Font=font))
    text, font = words("Hold the gate until the bell.", "body", "0xd9dbe6", 12)
    out.append(table("card_line", Transform={"x": 480, "y": 220}, Screen={}, Text=text, Font=font))
    out.append(table(
        "card_go",
        Transform={"x": 480, "y": 178},
        Screen={},
        Rect={"w": 150, "h": 30, "color": "0xff7a59", "layer": 11},
        Corners={"r": 15},
        Gradient={"to": "0xff3d71", "angle": 0},
        Halo={"color": "0xff5a6e", "alpha": 0.5, "y": 0, "blur": 14},
    ))
    text, font = words("Ready", "body", "0xffffff", 12)
    out.append(table("card_go_label", Transform={"x": 480, "y": 178}, Screen={}, Text=text, Font=font))
    # A glass bar of actions along the bottom.
    out.append(table(
        "bar",
        Transform={"x": 480, "y": 60},
        Screen={},
        Rect={"w": 260, "h": 46, "color": "0xffffff", "alpha": 0.12, "layer": 10},
        Corners={"r": 23},
        Border={"color": "0xffffff", "alpha": 0.3, "light": 0.5},
        Halo={"y": -6, "blur": 18, "alpha": 0.35},
        Backdrop={"blur": 12, "saturate": 1.8},
    ))
    for at, color in enumerate(["0xffd166", "0x06d6a0", "0x118ab2", "0xef476f"]):
        out.append(table(
            f"bar_{at}",
            Transform={"x": 405 + at * 50, "y": 60},
            Screen={},
            Rect={"w": 30, "h": 30, "color": color, "layer": 11},
            Corners={"r": 15},
            Gradient={"to": "0xffffff", "alpha": 0.9, "radial": "true", "x": 0.35, "y": 0.7, "r": 1.1},
        ))
    return out


def scene_3d():
    random.seed(7)
    out = ["# Written by make.py: boxes that turn under coloured lamps, and the interface over them.\n"]
    out.append(table("camera", Transform={"x": 0, "y": 4.5, "z": 10, "turn": "{ x = -20 }"}, Camera={"fov": 55}))
    out.append(table("air", Light={"kind": '"ambient"', "color": "0xffffff", "energy": 0.12}))
    out.append(table("sun", Transform={"turn": "{ x = -50, y = 30 }"}, Light={"kind": '"sun"', "color": "0xfff1dd", "energy": 1.2}))
    out.append(table("floor", Transform={"y": -0.1, "sx": 30, "sy": 0.2, "sz": 30}, Mesh={"file": '"box"', "tint": "0x1d2030"}))
    tints = ["0xff4d6d", "0xffb703", "0x3a86ff", "0x8338ec", "0x06d6a0", "0xfb5607", "0xf2f2f2"]
    for at in range(18):
        x, z = random.uniform(-7, 7), random.uniform(-6, 3)
        size = random.uniform(0.6, 1.8)
        out.append(table(
            f"box_{at}",
            Transform={"x": round(x, 2), "y": round(size / 2 + random.uniform(0, 1.5), 2), "z": round(z, 2),
                       "sx": round(size, 2), "sy": round(size, 2), "sz": round(size, 2)},
            Mesh={"file": '"box"', "tint": random.choice(tints)},
            Spin={"rate": random.choice([-60, -35, 35, 60]), "axis_x": 0.3, "axis_y": 1, "axis_z": 0.2},
        ))
    for at, color in enumerate(["0xff3d71", "0x00d1ff", "0xffd166"]):
        out.append(table(f"lamp_{at}", Transform={"x": -5 + at * 5, "y": 2.5, "z": 1},
                         Light={"kind": '"point"', "color": color, "energy": 6, "range": 9}))
    return "\n".join(out + interface())


def scene_2d():
    random.seed(11)
    out = ["# Written by make.py: bright shapes that turn, and the interface over them.\n"]
    colors = ["0xff4d6d", "0xffb703", "0x3a86ff", "0x8338ec", "0x06d6a0", "0xfb5607", "0xffffff"]
    for at in range(34):
        size = random.uniform(40, 170)
        out.append(table(
            f"shape_{at}",
            Transform={"x": round(random.uniform(0, 640), 1), "y": round(random.uniform(0, 360), 1)},
            Screen={},
            Rect={"w": round(size, 1), "h": round(size * random.uniform(0.4, 1), 1),
                  "color": random.choice(colors), "layer": 0},
            Corners={"r": round(size * random.uniform(0.1, 0.5), 1)},
            Gradient={"to": random.choice(colors), "angle": random.randint(0, 359)},
            Spin={"rate": random.choice([-40, -20, 20, 40])},
        ))
    return "\n".join(out + interface())


def main():
    (HERE / "scene.toml").write_text(scene_3d())
    (HERE / "flat_scene.toml").write_text(scene_2d())


if __name__ == "__main__":
    main()
