"""Writes the sound under the splash's clips (the player shows the splash silent) as
OUT_DIR/splash.wav, made here from sine waves and noise and nothing else: no samples, no
generator. Speaker-safe: nothing below 100 Hz (a steep high-pass at the end), its peak at
-6 dBFS.

  python3 tools/splash/sound.py OUT_DIR

Its cues are at the seconds the picture moves (crates/frost_render/src/splash/horizon.rs),
so the tone lands as the ring closes. Pure Python: a few seconds. The same bytes every run.
"""

import math
import os
import random
import struct
import sys
import wave

RATE = 48000
TAU = 2 * math.pi


class Mix:
    def __init__(self, seconds):
        self.n = int(seconds * RATE)
        self.l = [0.0] * self.n
        self.r = [0.0] * self.n

    def add(self, start, samples, gain=1.0, pan=0.0):
        """Adds mono `samples` from `start` seconds, panned -1 (left) to 1 (right)."""
        at = int(start * RATE)
        left, right = gain * math.cos((pan + 1) * math.pi / 4), gain * math.sin((pan + 1) * math.pi / 4)
        for i, s in enumerate(samples):
            j = at + i
            if 0 <= j < self.n:
                self.l[j] += s * left
                self.r[j] += s * right


def bell(freq, seconds, decay, bright=1.0):
    """Struck ice or glass: inharmonic partials, the higher dying sooner."""
    n = int(seconds * RATE)
    partials = [(1.0, 1.0), (2.76, 0.5 * bright), (5.40, 0.28 * bright), (8.93, 0.14 * bright), (13.3, 0.06 * bright)]
    out = [0.0] * n
    for ratio, amp in partials:
        f = freq * ratio
        if f > 16000:
            continue
        d = decay / (1 + ratio * 0.35)
        w = TAU * f / RATE
        for i in range(n):
            out[i] += amp * math.sin(w * i) * math.exp(-i / (d * RATE))
    a = int(0.002 * RATE)
    for i in range(min(a, n)):
        out[i] *= i / a
    return out


def tone(freqs, seconds, attack, release):
    """A soft pad: sines with a slow swell and a slow fall, a little detuned."""
    n = int(seconds * RATE)
    out = [0.0] * n
    for k, f in enumerate(freqs):
        for detune in (0.997, 1.003):
            w = TAU * f * detune / RATE
            phase = k * 1.7
            for i in range(n):
                out[i] += math.sin(w * i + phase) / (2 * len(freqs))
    a, r = int(attack * RATE), int(release * RATE)
    for i in range(n):
        g = min(1.0, i / a) if a else 1.0
        if i > n - r:
            g *= (n - i) / r
        out[i] *= g * g * (3 - 2 * g) if g < 1 else g
    return out


def noise(seconds, seed, low, high, shape):
    """Noise between two one-pole filters whose corners follow `shape(p)` (0..1 of the way):
    `low` and `high` in hertz, each a function of p too when callable."""
    rng = random.Random(seed)
    n = int(seconds * RATE)
    out = [0.0] * n
    lp = hp_in = hp = 0.0
    for i in range(n):
        p = i / n
        lo = low(p) if callable(low) else low
        hi = high(p) if callable(high) else high
        x = rng.uniform(-1, 1)
        a = 1 - math.exp(-TAU * hi / RATE)
        lp += a * (x - lp)
        b = math.exp(-TAU * lo / RATE)
        hp = b * (hp + lp - hp_in)
        hp_in = lp
        out[i] = hp * shape(p)
    return out


def reverb(mix, wet, size=1.0):
    """A small cold hall: four combs and two all-passes a side (Schroeder's)."""
    def side(x, spread):
        combs = [int(d * size) + spread for d in (1557, 1617, 1491, 1422)]
        out = [0.0] * len(x)
        for d in combs:
            buf, k, g = [0.0] * d, 0, 0.84
            for i in range(len(x)):
                y = buf[k]
                buf[k] = x[i] + y * g
                k = (k + 1) % d
                out[i] += y * 0.25
        for d in (225 + spread, 556 + spread):
            buf, k = [0.0] * d, 0
            for i in range(len(out)):
                y = buf[k]
                v = out[i] + y * 0.5
                buf[k] = v
                out[i] = y - v * 0.5
                k = (k + 1) % d
        return out
    left, right = side(mix.l, 0), side(mix.r, 23)
    for i in range(mix.n):
        mix.l[i] += left[i] * wet
        mix.r[i] += right[i] * wet


def high_pass(x, corner=110.0):
    """Two second-order Butterworth high-passes in a row (24 dB an octave)."""
    w = TAU * corner / RATE
    cos, alpha = math.cos(w), math.sin(w) / math.sqrt(2)
    b0, b1, b2 = (1 + cos) / 2, -(1 + cos), (1 + cos) / 2
    a0, a1, a2 = 1 + alpha, -2 * cos, 1 - alpha
    for _ in range(2):
        y = [0.0] * len(x)
        x1 = x2 = y1 = y2 = 0.0
        for i, v in enumerate(x):
            out = (b0 * v + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) / a0
            x2, x1, y2, y1 = x1, v, y1, out
            y[i] = out
        x = y
    return x


def write(mix, path):
    left, right = high_pass(mix.l), high_pass(mix.r)
    peak = max(max(abs(v) for v in left), max(abs(v) for v in right)) or 1.0
    gain = 10 ** (-6 / 20) / peak
    fade = int(0.05 * RATE)
    with wave.open(path, "wb") as out:
        out.setnchannels(2)
        out.setsampwidth(2)
        out.setframerate(RATE)
        frames = bytearray()
        for i in range(mix.n):
            g = gain * min(1.0, (mix.n - i) / fade)
            frames += struct.pack("<hh", int(left[i] * g * 32767), int(right[i] * g * 32767))
        out.writeframes(bytes(frames))


def splash():
    # splash/horizon.rs's moments: the line opens from 0.05, the ring is drawn from 0.35
    # and closes, top and bottom at once, at 1.00; the light behind the line rises from 1.05.
    # One event: a quiet breath of air drawn in under the stroke, and the tone where it
    # closes. Nothing else.
    closed = 1.00
    m = Mix(3.0)
    def air(seed):
        breath = lambda p: math.sin(math.pi / 2 * p) ** 3 * (1 - max(0.0, p - 0.92) / 0.08)
        return noise(closed - 0.15, seed, lambda p: 3000 + 2500 * p, 9000, breath)
    m.add(0.15, air(3), 0.07, -0.25)
    m.add(0.15, air(4), 0.07, 0.25)
    m.add(closed, bell(659.3, 2.25, 1.1, 0.55), 0.55)              # the ring closes
    m.add(closed, bell(1318.5, 1.6, 0.7, 0.35), 0.12, 0.15)
    m.add(closed, tone([329.6, 493.9, 987.8], 2.2, 0.05, 1.6), 0.12)
    m.add(1.05, tone([740.0, 1108.7, 1480.0], 1.9, 0.6, 1.0), 0.10)       # the light rises
    reverb(m, 0.45, 1.3)
    return m



if __name__ == "__main__":
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    write(splash(), os.path.join(out, "splash.wav"))
