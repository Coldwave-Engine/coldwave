"""terrain.py OUT_DIR: the land of the game, as a 16-bit height picture and four tiling
ground pictures, all made here from numbers (no outside art).

World: x right, z towards the viewer, y up, metres. The picture covers SIZE metres square
centred on (CX, CZ); row 0 is at -z.
  - the siege camp's hill in front (z 24..70), its top about 9 m;
  - a sea channel between (z -4..22), its floor below the sea at y = 0;
  - the castle's rock: a plateau at 6 m (x -34..34, z -58..-4), cliffs to the sea;
  - headlands to the sides, and mountains far behind, hazed by the sky.
"""
import sys, math
import numpy as np
from PIL import Image

OUT = sys.argv[1]
N = 512
SIZE = 640.0
CX, CZ = 0.0, -120.0
LOW, HIGH = -8.0, 110.0
PLATEAU = 6.0

rng = np.random.default_rng(7)


def value_noise(n, cells, seed):
    r = np.random.default_rng(seed)
    g = r.random((cells + 1, cells + 1))
    g[-1, :] = g[0, :]
    g[:, -1] = g[:, 0]
    t = np.linspace(0, cells, n, endpoint=False)
    i = t.astype(int)
    f = t - i
    f = f * f * (3 - 2 * f)
    a = g[np.ix_(i, i)]
    b = g[np.ix_(i, i + 1)]
    c = g[np.ix_(i + 1, i)]
    d = g[np.ix_(i + 1, i + 1)]
    fx = f[None, :]
    fy = f[:, None]
    return (a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy


def fbm(n, base, octaves, seed):
    s = np.zeros((n, n))
    amp = 1.0
    tot = 0
    for o in range(octaves):
        s += amp * value_noise(n, base * 2 ** o, seed + o)
        tot += amp
        amp *= 0.5
    return s / tot


xs = CX - SIZE / 2 + (np.arange(N) + 0.5) * SIZE / N
zs = CZ - SIZE / 2 + (np.arange(N) + 0.5) * SIZE / N
X, Z = np.meshgrid(xs, zs)
n1 = fbm(N, 6, 5, 11)
n2 = fbm(N, 24, 3, 31)


def smooth(e0, e1, v):
    t = np.clip((v - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


# The sea floor everywhere first.
h = np.full((N, N), -6.0) + n1 * 2

# The castle's rock: a rounded rectangle plateau with steep sides.
def rrect(x, z, x0, x1, z0, z1, r):
    dx = np.maximum(np.maximum(x0 + r - x, x - (x1 - r)), 0)
    dz = np.maximum(np.maximum(z0 + r - z, z - (z1 - r)), 0)
    return np.sqrt(dx * dx + dz * dz) - r  # < 0 inside

edge = (n1 - 0.5) * 9
d = rrect(X, Z, -36, 36, -64, -3, 10) + edge
rock = PLATEAU + 0.4 * (n2 - 0.5)
cliff = PLATEAU * (1 - smooth(0, 5, d)) + (-6) * smooth(0, 5, d) + 2.0 * (n2 - 0.5) * (1 - smooth(4, 6, d))
h = np.maximum(h, np.where(d < 0, rock, cliff))

# The camp's hill in front: rises from the shore to a broad top.
hill_d = np.sqrt(((X - 2) / 64) ** 2 + ((Z - 50) / 30) ** 2)
fall = 1 - smooth(0.25, 1.05, hill_d)
hill = (13.0 + (n1 - 0.5) * 4) * fall - 7.0 * (1 - fall)
h = np.maximum(h, hill - 1.5)

# Headlands to the left and the right, framing the channel.
for (hx, hz, rx, rz, top) in [(-120, -10, 55, 70, 26), (130, -40, 60, 80, 32), (-95, 55, 45, 30, 15)]:
    dd = np.sqrt(((X - hx) / rx) ** 2 + ((Z - hz) / rz) ** 2)
    h = np.maximum(h, top * (1 - smooth(0.2, 1.0, dd)) * (0.7 + 0.6 * n1) - 4)

# Mountains far behind the castle.
m = smooth(-220, -310, Z) * (22 + 50 * fbm(N, 5, 6, 51)) * smooth(-60, 120, X)
h = np.maximum(h, m - 6)

h = np.clip(h, LOW, HIGH)
img = ((h - LOW) / (HIGH - LOW) * 65535).round().astype(np.uint16)
Image.fromarray(img).save(f"{OUT}/land.png")

with open(f"{OUT}/land.ground.toml", "w") as f:
    f.write(f'''# The land: made by tools/terrain.py from numbers, no outside art.
heights = "land.png"
size = [{SIZE}, {SIZE}]
low = {LOW}
high = {HIGH}
layers = [
    {{ image = "sand.png", tile = 7 }},
    {{ image = "grass.png", tile = 9, height = [0.6, 1.6] }},
    {{ image = "rock.png", tile = 6, slope = [28, 40] }},
    {{ image = "snow.png", tile = 13, height = [58, 70] }},
]
''')


def tile(name, base, var, seed, scale=8, streak=False):
    n = fbm(256, scale, 5, seed)
    if streak:
        n = 0.6 * n + 0.4 * fbm(256, 2, 3, seed + 9)[:, :1].repeat(256, 1)
    c = np.array(base, dtype=float)[None, None, :] + (n[..., None] - 0.5) * np.array(var, dtype=float)[None, None, :]
    Image.fromarray(np.clip(c, 0, 255).astype(np.uint8)).quantize(256, dither=Image.Dither.NONE).save(f"{OUT}/{name}.png", optimize=True)


tile("grass", (104, 150, 66), (40, 50, 24), 3)
tile("sand", (214, 190, 140), (30, 28, 24), 5)
tile("rock", (104, 106, 112), (110, 108, 112), 7, scale=14, streak=True)
tile("snow", (236, 240, 248), (14, 12, 8), 9)
print("land", h.min(), h.max(), "plateau", PLATEAU)
