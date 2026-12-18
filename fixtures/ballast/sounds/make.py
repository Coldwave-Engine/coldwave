#!/usr/bin/env python3
"""Makes Ballast's sounds. Run it from anywhere: python3 fixtures/ballast/sounds/make.py

Everything is made here from square and triangle waves and a fixed noise, the way an
old console made its sounds, and kept small: mono, 8 bits, 11025 samples a second. The
same input always writes the same bytes, so the WAV files beside this script are
checked in and this is how to change them. Only the standard library is used.
"""
import pathlib
import wave

RATE = 11025


def square(phase):
    return 1.0 if phase % 1.0 < 0.5 else -1.0


def thin(phase):
    """A square wave that is high a quarter of the time: a reedier voice."""
    return 1.0 if phase % 1.0 < 0.25 else -1.0


def triangle(phase):
    return 4 * abs(phase % 1.0 - 0.5) - 1


class Noise:
    """The same hiss on every run. `hold` keeps each value for that many samples: a lower rumble."""

    def __init__(self, hold=1):
        self.state, self.hold, self.count, self.value = 0x2545F491, hold, 0, 0.0

    def __call__(self, _phase):
        if self.count % self.hold == 0:
            self.state = (self.state * 1103515245 + 12345) & 0x7FFFFFFF
            self.value = self.state / 0x3FFFFFFF - 1
        self.count += 1
        return self.value


def sweep(wave_of, start, end, seconds, loudness, attack=0.004, curve=1.0):
    """One voice sliding from `start` to `end` Hz and fading out."""
    samples, phase = [], 0.0
    count = int(RATE * seconds)
    for at in range(count):
        t = at / count
        phase += (start + (end - start) * t**curve) / RATE
        fade = min(1.0, at / (RATE * attack)) * (1 - t) ** 1.5
        samples.append(wave_of(phase) * loudness * fade)
    return samples


def mix(*voices):
    length = max(len(voice) for voice in voices)
    return [sum(voice[at] for voice in voices if at < len(voice)) for at in range(length)]


def after(seconds, samples):
    return [0.0] * int(RATE * seconds) + samples


# ---------------------------------------------------------------- the music

# Twelve-tone names to steps above A. The tune is in D minor.
STEPS = {"C": -9, "D": -7, "E": -5, "F": -4, "G": -2, "A": 0, "B": 2}


def pitch(name):
    """`A3`, `C4`, `A#3`: the note's frequency."""
    sharp = 1 if "#" in name else 0
    return 220.0 * 2 ** ((STEPS[name[0]] + sharp) / 12 + int(name[-1]) - 3)


def line(notes, beat, wave_of, loudness, hold=0.9):
    """A row of notes, each a name and a length in beats. `-` is a rest."""
    samples = []
    for name, beats in notes:
        count = int(RATE * beat * beats)
        if name == "-":
            samples += [0.0] * count
            continue
        frequency, sounding = pitch(name), int(count * hold)
        for at in range(count):
            fade = min(1.0, at / 30) * max(0.0, 1 - at / sounding) ** 0.6 if at < sounding else 0.0
            samples.append(wave_of(at * frequency / RATE) * loudness * fade)
    return samples


def beats(pattern, beat, loudness):
    """A row of knocks: `x` a low thump, `o` a tick, `-` nothing, each half a beat."""
    samples = []
    for mark in pattern:
        count = int(RATE * beat / 2)
        hit = {"x": sweep(triangle, 150, 45, 0.11, loudness, curve=0.4), "o": sweep(Noise(), 1, 1, 0.03, loudness * 0.35), "-": []}[mark]
        samples += (hit + [0.0] * count)[:count]
    return samples


def theme():
    """Eight bars of work going on somewhere below, which end where they begin."""
    beat = 60 / 104
    bass = []
    for root in ["D2", "D2", "A#1", "A#1", "G1", "G1", "A1", "A1"]:
        up = root[:-1] + str(int(root[-1]) + 1)
        bass += [(root, 1.5), (root, 0.5), ("-", 0.5), (up, 0.5), (root, 1)]
    tune = [
        ("D4", 1), ("F4", 1), ("A4", 1.5), ("G4", 0.5),
        ("F4", 1), ("E4", 1), ("D4", 2),
        ("D4", 1), ("F4", 1), ("A#4", 1.5), ("A4", 0.5),
        ("G4", 1), ("F4", 1), ("D4", 2),
        ("G4", 1), ("A#4", 1), ("D5", 1.5), ("C5", 0.5),
        ("A#4", 1), ("A4", 1), ("G4", 2),
        ("A4", 1), ("C#5", 1), ("E5", 1.5), ("D5", 0.5),
        ("C#5", 1), ("A4", 1), ("E4", 1), ("-", 1),
    ]
    return mix(
        line(bass, beat, triangle, 0.40, hold=0.95),
        line(tune, beat, thin, 0.13, hold=0.8),
        beats("x-o-x-oo" * 8, beat, 0.5),
    )


SOUNDS = {
    # A quick rise: the hop.
    "jump.wav": sweep(square, 220, 520, 0.12, 0.36, curve=0.6),
    # Boots on plate.
    "land.wav": mix(sweep(triangle, 170, 60, 0.07, 0.6, curve=0.4), sweep(Noise(2), 1, 1, 0.04, 0.2)),
    # A latch and a note: a switch goes down.
    "switch.wav": mix(sweep(Noise(), 1, 1, 0.025, 0.4), after(0.02, sweep(square, 660, 660, 0.06, 0.3)), after(0.07, sweep(square, 880, 880, 0.14, 0.3))),
    # A motor taking up the load: the lift, the hatch, the platform.
    "motor.wav": mix(sweep(thin, 70, 110, 0.45, 0.3, attack=0.05, curve=0.5), sweep(Noise(6), 1, 1, 0.3, 0.12)),
    # Something heavy comes down. The game plays it lower for the weight.
    "thud.wav": mix(sweep(triangle, 120, 38, 0.28, 0.85, curve=0.35), sweep(Noise(4), 1, 1, 0.12, 0.35)),
    # A chain lets go: a crack, then links running out.
    "snap.wav": mix(sweep(Noise(), 1, 1, 0.05, 0.6), sweep(square, 1400, 300, 0.09, 0.3, curve=0.4),
                    *[after(0.08 + 0.045 * at, sweep(thin, 1900 - at * 90, 1700 - at * 90, 0.03, 0.14)) for at in range(8)]),
    # The launcher: a spit of air.
    "dart.wav": mix(sweep(Noise(), 1, 1, 0.09, 0.5), sweep(square, 900, 180, 0.08, 0.25, curve=0.5)),
    # A dart on steel.
    "clang.wav": mix(sweep(thin, 1245, 1245, 0.22, 0.22), sweep(square, 1870, 1860, 0.16, 0.14), sweep(Noise(), 1, 1, 0.02, 0.4)),
    # A fall with a crackle under it: hurt.
    "hurt.wav": mix(sweep(square, 400, 70, 0.34, 0.42, curve=0.5), sweep(Noise(), 1, 1, 0.2, 0.3)),
    # Three notes up: a door, and the next room.
    "door.wav": line([("D5", 1), ("F5", 1), ("A5", 2.5)], 0.1, square, 0.3),
    # A climb to a held chord: the way out.
    "win.wav": mix(
        line([("D4", 1), ("F4", 1), ("A4", 1), ("D5", 1), ("A4", 1), ("D5", 4)], 0.11, square, 0.3),
        after(0.55, line([("F5", 4)], 0.11, triangle, 0.3)),
        after(0.55, line([("A5", 4)], 0.11, thin, 0.12)),
    ),
    "theme.wav": theme(),
}

folder = pathlib.Path(__file__).parent
for name, samples in SOUNDS.items():
    data = bytes(128 + round(max(-1.0, min(1.0, sample)) * 127) for sample in samples)
    with wave.open(str(folder / name), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(1)
        file.setframerate(RATE)
        file.writeframes(data)
    print(f"{name}: {len(samples) / RATE:.2f} s, {(folder / name).stat().st_size} bytes")
