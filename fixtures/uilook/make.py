#!/usr/bin/env python3
"""Writes the uilook fixture's scene and pictures. Run it from anywhere:
python3 fixtures/uilook/make.py

The fixture for how a box looks (`Corners`, `Border`, `Halo` with its ring, `Gradient`) and
for text in a style kept as fields drawn larger than its size: a HUD, a settings panel and
an inventory of cards in a view whose corners are rounded. Every picture is drawn here from
shapes, nothing taken from anywhere else; the same input writes the same bytes, so the files
are checked in and this is how to change them. Only the standard library is used.

  scene.toml      the three panels, written from the tables below
  art/NAME.png    64x64 the inventory's nine pictures, a thing on a soft backdrop
"""
import math
import pathlib
import struct
import zlib

HERE = pathlib.Path(__file__).resolve().parent

# The look shared by the panels and controls.
INK = 0x151922
EDGE = 0x283040
PAPER = 0xEAE6DE
DIM = 0x8D96A8
GOLD = 0xF2C46B
WELL = 0x0B0E14
RAISED = 0x232A37
RAISED_EDGE = 0x323B4D

# The inventory: a name, a rarity and what its picture draws.
ITEMS = [
    ("Lantern", "common", "lantern"),
    ("Rope", "common", "rope"),
    ("Tonic", "rare", "potion"),
    ("Compass", "rare", "compass"),
    ("Ice gem", "epic", "gem"),
    ("Bell", "common", "bell"),
    ("Old map", "rare", "map"),
    ("Crown", "legend", "crown"),
    ("Key", "epic", "key"),
]

# A rarity's card: the gradient from, through (or None) and to, and its border.
RARITY = {
    "common": (0x2C, 0x2C323E, None, 0x1D222B, 0x8D96A8),
    "rare": (0x2B, 0x2B4A7A, None, 0x18233B, 0x6FA3FF),
    "epic": (0x5A, 0x5A2F7A, 0x3A2A6A, 0x1B1A33, 0xC08CFF),
    "legend": (0x8A, 0x9A6420, 0x5A3A14, 0x2A1C0E, 0xFFC86B),
}


def hexa(value):
    return f"0x{value:06x}"


def node(name, parent=None, **fields):
    """A node's table: its place in the tree and its other parts, in order."""
    lines = [f"[{name}]", "Transform = {}", "Screen = {}"]
    own = fields.pop("Node", {})
    if parent:
        own = {"parent": f'"{parent}"', **own}
    lines.append("Node = { " + ", ".join(f"{k} = {v}" for k, v in own.items()) + " }" if own else "Node = {}")
    for part, values in fields.items():
        if values is None:
            continue
        body = ", ".join(f"{k} = {v}" for k, v in values.items())
        lines.append(f"{part} = {{ {body} }}" if body else f"{part} = {{}}")
    return "\n".join(lines) + "\n"


def text(words, style, color, layer):
    return {"text": f'"{words}"', "color": hexa(color), "layer": layer}, {"style": f'"{style}"'}


def panel(name, title, w, h, x, count=None):
    """A panel: a dark box with rounded corners, a hairline border and a deep soft shadow,
    its title in the display style."""
    out = node(
        name,
        Node={"w": w, "h": h},
        Anchor={"x": x, "dx": 24 if x == 0 else -24, "dy": -16},
        Rect={"color": hexa(INK), "layer": 1},
        Corners={"r": 18},
        Border={"color": hexa(EDGE)},
        Halo={"y": -10, "blur": 34, "alpha": 0.6},
    )
    words, font = text(title, "title", GOLD, 6)
    out += node(f"{name}_title", name, Anchor={"x": 0, "y": 1, "dx": 18, "dy": -12}, Text=words, Font=font)
    out += node(
        f"{name}_rule",
        name,
        Node={"h": 1},
        Anchor={"y": 1, "dy": -44, "dx": 18, "stretch_x": "true"},
        Rect={"color": 0x262D3B, "layer": 2},
    )
    if count:
        words, font = text(count, "small", DIM, 6)
        out += node(f"{name}_count", name, Anchor={"x": 1, "y": 1, "dx": -18, "dy": -20}, Text=words, Font=font)
    return out


def ring():
    """The focus ring every control wears, of no width until it has the focus."""
    return {"ring_width": 0, "ring_color": hexa(GOLD)}


def scene():
    parts = ["# Written by make.py: the uilook fixture's one screen.\n"]
    # The backdrop: three colours top to bottom, under everything, the whole frame.
    parts.append(
        node(
            "backdrop",
            Anchor={"stretch_x": "true", "stretch_y": "true", "bleed": "true"},
            Node={"focus": "false", "pointer": "false"},
            Rect={"color": "0x1b2240", "layer": 0},
            Gradient={"via": "0x14182a", "to": "0x0b0d12", "angle": 270},
        )
    )
    # The HUD: health in a chip with a bar that glows, coins in a gold chip.
    chip = {"Corners": {"r": 15}, "Halo": {"y": -4, "blur": 14, "alpha": 0.55}}
    parts.append(
        node(
            "hp_chip",
            Node={"w": 196, "h": 30, "focus": "false"},
            Anchor={"x": 0, "y": 1, "dx": 14, "dy": -14},
            Rect={"color": "0x121620", "layer": 1},
            Border={"color": hexa(0x2B3242)},
            **chip,
        )
    )
    words, font = text("HP", "small", DIM, 6)
    parts.append(node("hp_label", "hp_chip", Anchor={"x": 0, "dx": 12}, Text=words, Font=font))
    parts.append(
        node(
            "hp_bar",
            "hp_chip",
            Node={"w": 112, "h": 10, "focus": "false"},
            Anchor={"x": 0, "dx": 36},
            Rect={"color": hexa(WELL), "layer": 2},
            Corners={"r": 5},
            Halo={"inset": "true", "y": -1, "blur": 4, "alpha": 0.9},
            Bar={"value": 0.72, "fill": '"hp_fill"'},
        )
    )
    parts.append(
        node(
            "hp_fill",
            "hp_bar",
            Node={"h": 10, "focus": "false"},
            Anchor={"x": 0},
            Rect={"color": "0xff5a4e", "layer": 3},
            Gradient={"to": "0xffa84a", "angle": 0},
            Corners={"r": 5},
            Halo={"color": "0xff5a4e", "y": 0, "blur": 10, "alpha": 0.5},
        )
    )
    words, font = text("72", "small", PAPER, 6)
    parts.append(node("hp_value", "hp_chip", Anchor={"x": 1, "dx": -12}, Text=words, Font=font))
    parts.append(
        node(
            "coins",
            Node={"w": 108, "h": 30, "focus": "false"},
            Anchor={"x": 1, "y": 1, "dx": -14, "dy": -14},
            Rect={"color": "0xffd36b", "layer": 1},
            Gradient={"to": "0xe9962e", "angle": 270},
            Border={"color": "0xfff0c0", "alpha": 0.7},
            **chip,
        )
    )
    parts.append(
        node(
            "coin",
            "coins",
            Node={"w": 16, "h": 16, "focus": "false"},
            Anchor={"x": 0, "dx": 9},
            Rect={"color": "0xfff1c4", "layer": 2},
            Corners={"r": 8},
            Gradient={"to": "0xc7771c", "angle": 315},
            Border={"color": "0x8a5313", "alpha": 0.6},
        )
    )
    words, font = text("1,240", "body", 0x3A2208, 6)
    parts.append(node("coin_count", "coins", Anchor={"x": 1, "dx": -12}, Text=words, Font=font))

    # The settings: rows of a label and a control, then two buttons.
    parts.append(panel("settings", "Settings", 268, 254, 0))
    parts.append(node("rows", "settings", Node={"w": 232}, Anchor={"y": 1, "dy": -58}, Stack={"gap": 10}))
    rows = [
        ("music", "Music", "slider", ("0x7c9cff", None, "0xb48cff"), 0.7),
        ("shake", "Shake", "toggle", None, True),
        ("quality", "Quality", "choice", None, 2),
        ("light", "Brightness", "slider", ("0x3ad0ff", "0x7c9cff", "0xff7ad9"), 0.55),
    ]
    for order, (name, label, kind, paint, value) in enumerate(rows, 1):
        parts.append(node(f"{name}_row", "rows", Node={"w": 232, "h": 26, "order": order, "focus": "false"}))
        words, font = text(label, "body", PAPER, 6)
        parts.append(node(f"{name}_label", f"{name}_row", Anchor={"x": 0}, Text=words, Font=font))
        if kind == "slider":
            parts.append(
                node(
                    name,
                    f"{name}_row",
                    Node={"w": 120, "h": 10},
                    Anchor={"x": 1, "dx": -4},
                    Rect={"color": hexa(WELL), "layer": 3},
                    Corners={"r": 5},
                    Halo={"inset": "true", "y": -1, "blur": 4, "alpha": 0.9, **ring()},
                    Slider={"value": value, "step": 0.05, "event": f'"{name}"', "fill": f'"{name}_fill"'},
                )
            )
            start, via, end = paint
            gradient = {"to": end, "angle": 0}
            if via:
                gradient["via"] = via
            parts.append(
                node(
                    f"{name}_fill",
                    name,
                    Node={"h": 10, "focus": "false", "pointer": "false"},
                    Anchor={"x": 0},
                    Rect={"color": start, "layer": 4},
                    Corners={"r": 5},
                    Gradient=gradient,
                    Halo={"color": start, "y": 0, "blur": 8, "alpha": 0.45},
                )
            )
        elif kind == "toggle":
            parts.append(
                node(
                    name,
                    f"{name}_row",
                    Node={"w": 44, "h": 22},
                    Anchor={"x": 1, "dx": -4},
                    Rect={"color": "0x3a7d5c", "layer": 3},
                    Gradient={"to": "0x2c5f47", "angle": 270},
                    Corners={"r": 11},
                    Border={"color": "0x5fb88a", "alpha": 0.6},
                    Halo={"inset": "true", "y": -1, "blur": 4, "alpha": 0.5, **ring()},
                    Toggle={"on": "true", "event": f'"{name}"', "mark": f'"{name}_knob"'},
                )
            )
            parts.append(
                node(
                    f"{name}_knob",
                    name,
                    Node={"w": 16, "h": 16, "focus": "false", "pointer": "false"},
                    Anchor={"x": 1, "dx": -3},
                    Rect={"color": "0xffffff", "layer": 4},
                    Corners={"r": 8},
                    Halo={"y": -1, "blur": 4, "alpha": 0.45},
                )
            )
        else:
            words, font = text("", "body", PAPER, 6)
            parts.append(
                node(
                    name,
                    f"{name}_row",
                    Node={"w": 120, "h": 24},
                    Anchor={"x": 1, "dx": -4},
                    Rect={"color": hexa(RAISED), "layer": 3},
                    Corners={"r": 12},
                    Border={"color": hexa(RAISED_EDGE)},
                    Halo={"alpha": 0, **ring()},
                    Text=words,
                    Font=font,
                    Choice={"options": '"Low|Medium|High|Ultra"', "index": value, "event": f'"{name}"'},
                )
            )
    parts.append(node("buttons", "settings", Anchor={"y": 0, "dy": 18}, Stack={"dir": '"right"', "gap": 10}))
    buttons = [
        ("back", "Back", ("0x2f3644", "0x20252f"), 0x3A4254, PAPER),
        ("apply", "Apply", ("0xf7b955", "0xe5782e"), 0xFFD690, 0x2A1606),
    ]
    for order, (name, label, (top, bottom), edge, ink) in enumerate(buttons, 1):
        words, font = text(label, "body", ink, 6)
        parts.append(
            node(
                name,
                "buttons",
                Node={"w": 104, "h": 30, "order": order},
                Rect={"color": top, "layer": 3},
                Gradient={"to": bottom, "angle": 270},
                Corners={"r": 10},
                Border={"color": hexa(edge), "alpha": 0.8},
                Halo={"y": -3, "blur": 10, "alpha": 0.5, **ring()},
                Text=words,
                Font=font,
                Button={"event": f'"{name}"'},
            )
        )

    # The inventory: cards in a view whose corners are rounded, which cuts them.
    parts.append(panel("bag", "Inventory", 300, 266, 1, count="9 / 24"))
    parts.append(
        node(
            "view",
            "bag",
            Node={"w": 272, "h": 196, "focus": "false"},
            Anchor={"y": 0, "dy": 14},
            Rect={"color": "0x0e1118", "layer": 2},
            Corners={"r": 14},
            Halo={"inset": "true", "y": -2, "blur": 10, "alpha": 0.8},
            Scroll={},
        )
    )
    parts.append(
        node(
            "cards",
            "view",
            Node={"w": 272, "focus": "false"},
            Anchor={"y": 1},
            Grid={"columns": 3, "row": 100, "gap": 8, "pad": 8},
        )
    )
    for order, (label, rarity, picture) in enumerate(ITEMS, 1):
        _, top, via, bottom, edge = RARITY[rarity]
        gradient = {"to": hexa(bottom), "angle": 270}
        if via is not None:
            gradient["via"] = hexa(via)
        name = f"card_{picture}"
        parts.append(
            node(
                name,
                "cards",
                Node={"order": order, "w": 80, "h": 100},
                Rect={"color": hexa(top), "layer": 3},
                Gradient=gradient,
                Corners={"r": 4, "tl": 14, "br": 14},
                Border={"color": hexa(edge), "alpha": 0.55},
                Halo={"y": -3, "blur": 8, "alpha": 0.45, **ring()},
                Button={"event": '"pick"'},
            )
        )
        parts.append(
            node(
                f"{name}_picture",
                name,
                Node={"w": 52, "h": 52, "focus": "false", "pointer": "false"},
                Anchor={"y": 1, "dy": -10},
                Sprite={"image": f'"art/{picture}.png"', "layer": 4},
                Corners={"r": 12},
                Border={"color": "0xffffff", "alpha": 0.18},
            )
        )
        words, font = text(label, "small", PAPER, 6)
        parts.append(node(f"{name}_name", name, Anchor={"y": 0, "dy": 9}, Text=words, Font=font))
    return "\n".join(parts)


# Pictures: each pixel the mean of 4 by 4 samples of shapes over a soft round backdrop.
def png(path, width, height, pixels):
    raw = b"".join(b"\x00" + bytes(pixels[y * width * 4 : (y + 1) * width * 4]) for y in range(height))
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def inside(shape, x, y):
    """Whether (x, y), from -1 to 1 each way with y up, is in the shape: the colour, or None."""
    kind = shape
    r = math.hypot(x, y)
    if kind == "lantern":
        if abs(x) < 0.32 and -0.5 < y < 0.35:
            return (255, 205, 110) if abs(x) < 0.2 else (90, 70, 50)
        if abs(x) < 0.42 and (0.35 <= y < 0.45 or -0.6 < y <= -0.5):
            return (70, 60, 52)
        if math.hypot(x, y - 0.55) < 0.14 and math.hypot(x, y - 0.55) > 0.07:
            return (70, 60, 52)
    if kind == "rope":
        for k in range(3):
            if abs(math.hypot(x, y) - (0.2 + 0.18 * k)) < 0.07:
                return (196, 160, 110)
    if kind == "potion":
        if math.hypot(x, y + 0.15) < 0.45:
            return (255, 90, 120) if y < 0.0 else (110, 190, 255)
        if abs(x) < 0.12 and -0.1 < y < 0.55:
            return (180, 210, 230)
        if abs(x) < 0.16 and 0.55 <= y < 0.68:
            return (140, 100, 70)
    if kind == "compass":
        if r < 0.62 and r > 0.52:
            return (220, 180, 90)
        if r < 0.52:
            if abs(x) * 3 < (0.45 - abs(y)) and y > 0:
                return (230, 70, 60)
            if abs(x) * 3 < (0.45 - abs(y)):
                return (230, 230, 230)
            return (30, 40, 60)
    if kind == "gem":
        if abs(x) + abs(y) * 0.8 < 0.62:
            return (140, 230, 255) if x + y > 0 else (60, 150, 230)
    if kind == "bell":
        if -0.4 < y < 0.45 and abs(x) < 0.18 + (0.45 - y) * 0.42:
            return (240, 200, 90) if x < 0 else (200, 150, 60)
        if math.hypot(x, y + 0.5) < 0.12:
            return (200, 150, 60)
    if kind == "map":
        if abs(x) < 0.58 and abs(y) < 0.44:
            if abs(math.sin(x * 9) * 0.15 - y) < 0.05:
                return (200, 60, 50)
            return (230, 210, 160) if int((x + 1) * 3) % 2 else (210, 188, 138)
    if kind == "crown":
        if -0.4 < y < 0.1 and abs(x) < 0.55:
            return (255, 205, 80)
        if 0.1 <= y < 0.5 and abs(x) < 0.55:
            peak = 0.5 - abs(((x + 0.55) / 1.1 * 3) % 1 - 0.5) * 0.9
            if y < peak:
                return (255, 205, 80)
        if math.hypot(x, y + 0.15) < 0.09:
            return (220, 60, 90)
    if kind == "key":
        if 0.14 < math.hypot(x + 0.3, y) < 0.3:
            return (230, 200, 120)
        if -0.05 < y < 0.07 and -0.05 < x < 0.62:
            return (230, 200, 120)
        if 0.36 < x < 0.46 and -0.22 < y < 0.0 or 0.5 < x < 0.6 and -0.18 < y < 0.0:
            return (230, 200, 120)
    return None


def picture(kind):
    size = 64
    out = []
    for py in range(size):
        for px in range(size):
            total = [0.0, 0.0, 0.0, 0.0]
            for sy in range(4):
                for sx in range(4):
                    x = ((px + (sx + 0.5) / 4) / size) * 2 - 1
                    y = 1 - ((py + (sy + 0.5) / 4) / size) * 2
                    color = inside(kind, x, y)
                    if color is None:
                        # A soft light behind the thing, darker at the corners.
                        light = max(0.0, 1.0 - math.hypot(x, y + 0.1) / 1.4)
                        color = (int(40 + 60 * light), int(46 + 64 * light), int(64 + 80 * light))
                    for c in range(3):
                        total[c] += color[c]
                    total[3] += 255
            out.extend(int(round(v / 16)) for v in total)
    return out


def main():
    (HERE / "scene.toml").write_text(scene())
    art = HERE / "art"
    art.mkdir(exist_ok=True)
    for _, _, kind in ITEMS:
        png(art / f"{kind}.png", 64, 64, picture(kind))


if __name__ == "__main__":
    main()
