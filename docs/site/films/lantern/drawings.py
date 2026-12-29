"""The two drawings of the page "Models as text": how the surface is found on a grid, and
what is in the cooked file. Each is worked out, not drawn by eye.

    python3 -I drawings.py OUT

grid.svg: one corner post of the lantern cut across, at the file's own `detail`, by the
engine's method (crates/frost_assets/src/shape/contour.rs) in two directions instead of
three: the cells, which of their corners are inside, where the surface crosses, and the one
corner each crossed cell gets. pack.svg: the cooked file's parts to scale, by the byte
counts plates.py prints.
"""

import math
import os
import sys

INK, FAINT, LINE, WARM, COOL, GROUND = "#d9dde2", "#8b939c", "#3a4148", "#ff9a3c", "#8fc3dc", "#14171b"
FONT = "font-family=\"ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif\""


def field(x, z):
    """How far the place is from the surface: the house, its edges rounded, less its windows."""
    def box(hx, hz, soft=0.0):
        qx, qz = abs(x) - hx + soft, abs(z) - hz + soft
        return math.hypot(max(qx, 0), max(qz, 0)) + min(max(qx, qz), 0) - soft
    return max(box(0.09, 0.09, 0.01), -box(0.06, 0.15), -box(0.15, 0.06))


def slope(x, z, step=4e-6):
    a, b = field(x + step, z) - field(x - step, z), field(x, z + step) - field(x, z - step)
    long = math.hypot(a, b)
    return a / long, b / long


def grid(size=0.004, across=12, down=9):
    first = (13, 14)
    at = lambda i, k: ((first[0] + i + 0.5) * size, (first[1] + k + 0.5) * size)
    inside = {(i, k): field(*at(i, k)) <= 0 for i in range(across + 1) for k in range(down + 1)}

    def crossing(p, q):
        (a, b) = (at(*p), at(*q)) if inside[p] else (at(*q), at(*p))
        for _ in range(14):
            middle = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
            a, b = (middle, b) if field(*middle) <= 0 else (a, middle)
        return a

    made, hits, sides = {}, {}, []
    for i in range(across):
        for k in range(down):
            ring = [(i, k), (i + 1, k), (i + 1, k + 1), (i, k + 1)]
            found = []
            for n in range(4):
                p, q = ring[n], ring[(n + 1) % 4]
                if inside[p] != inside[q]:
                    pair = tuple(sorted((p, q)))
                    hits.setdefault(pair, crossing(p, q))
                    found.append(hits[pair])
            if not found:
                continue
            # The place nearest to every crossing's own line: where two lines meet, an edge.
            mx, mz = (sum(c[n] for c in found) / len(found) for n in (0, 1))
            a = b = d = e = f = 0.0
            for cx, cz in found:
                nx, nz = slope(cx, cz)
                far = nx * (cx - mx) + nz * (cz - mz)
                a, b, d, e, f = a + nx * nx, b + nx * nz, d + nz * nz, e + nx * far, f + nz * far
            a, d = a + 0.01, d + 0.01
            over = a * d - b * b
            made[i, k] = mx + (d * e - b * f) / over, mz + (a * f - b * e) / over
    for (p, q) in hits:
        beside = [(p[0], p[1] - 1), p] if p[1] == q[1] else [(p[0] - 1, p[1]), p]
        if all(cell in made for cell in beside):
            sides.append((made[beside[0]], made[beside[1]]))
    scale = 36
    sx = lambda x: 24 + (x / size - first[0] - 0.5) * scale
    sz = lambda z: 22 + (z / size - first[1] - 0.5) * scale
    out = []
    for i in range(across + 1):
        out.append(f'<path d="M{24 + i * scale} 22V{22 + down * scale}" stroke="{LINE}"/>')
    for k in range(down + 1):
        out.append(f'<path d="M24 {22 + k * scale}H{24 + across * scale}" stroke="{LINE}"/>')
    for (i, k), full in inside.items():
        look = f'fill="{COOL}"' if full else f'fill="{GROUND}" stroke="{FAINT}"'
        out.append(f'<circle cx="{24 + i * scale}" cy="{22 + k * scale}" r="3.6" {look}/>')
    for (ax, az), (bx, bz) in sides:
        out.append(f'<path d="M{sx(ax):.1f} {sz(az):.1f}L{sx(bx):.1f} {sz(bz):.1f}" stroke="{WARM}" stroke-width="3" stroke-linecap="round"/>')
    for x, z in made.values():
        out.append(f'<circle cx="{sx(x):.1f}" cy="{sz(z):.1f}" r="5" fill="{WARM}"/>')
    return "".join(out)


def sheet(width, height, title, body):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" role="img">'
            f'<title>{title}</title><rect width="{width}" height="{height}" fill="{GROUND}"/>{body}</svg>\n')


PARTS = [("Triangles, all three levels", 25200, WARM), ("Places of the corners", 20752, COOL),
         ("Colours", 23452, "#a9d8bf"), ("Left empty: no pictures on it", 23396, LINE),
         ("The way each corner faces", 5848, "#e6c98f"), ("Names, materials, ranges", 888, INK)]


def pack():
    whole, y, out = sum(size for _, size, _ in PARTS), 62, []
    out.append(f'<text x="28" y="38" {FONT} font-size="20" font-weight="600" fill="{INK}">One file, {whole:,} bytes</text>')
    for name, size, colour in PARTS:
        wide = max(2.0, size / max(size for _, size, _ in PARTS) * 424)
        out.append(f'<text x="28" y="{y + 13}" {FONT} font-size="17" fill="{INK}">{name}</text>'
                   f'<text x="452" y="{y + 13}" {FONT} font-size="17" fill="{FAINT}" text-anchor="end">{size:,}</text>'
                   f'<rect x="28" y="{y + 21}" width="{wide:.1f}" height="10" rx="2" fill="{colour}"/>')
        y += 48
    return "".join(out)


def main():
    out = sys.argv[1]
    for name, title, body in (("grid", "The surface found on a grid", grid()), ("pack", "What is in the cooked file, to scale", pack())):
        with open(os.path.join(out, f"{name}.svg"), "w", encoding="utf-8") as file:
            file.write(sheet(480, 360, title, body))


main()
