#!/usr/bin/env python3
"""Makes Cinder's sounds. Run it from anywhere: python3 fixtures/platformer/sounds/make.py

Everything is made here from square and triangle waves and a fixed noise, the way an
old console made its sounds, and kept small: mono, 8 bits, 11025 samples a second. The
same input always writes the same bytes, so the WAV files beside this script are
checked in and this is how to change them. Only the standard library is used.
"""
import math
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
    """The same hiss on every run."""

    def __init__(self):
        self.state = 0x2545F491

    def __call__(self, _phase):
        self.state = (self.state * 1103515245 + 12345) & 0x7FFFFFFF
        return self.state / 0x3FFFFFFF - 1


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

# Twelve-tone names to steps above A. The tune is in A minor.
STEPS = {"C": -9, "D": -7, "E": -5, "F": -4, "G": -2, "A": 0, "B": 2}


def pitch(name):
    """`A3`, `C4`, `G#3`: the note's frequency."""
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


def theme():
    """Eight bars that end where they begin, so the loop has no seam."""
    beat = 60 / 132
    bass = []
    for root in ["A2", "A2", "F2", "F2", "C3", "C3", "G2", "E2"]:
        bass += [(root, 1), ("-", 0.5), (root, 0.5), (root, 1), (root[0] + str(int(root[1]) + 1), 1)]
    chords = [("A", "C", "E"), ("A", "C", "E"), ("F", "A", "C"), ("F", "A", "C"),
              ("C", "E", "G"), ("C", "E", "G"), ("G", "B", "D"), ("E", "G#", "B")]
    arp = []
    for low, mid, high in chords:
        arp += [(note + "4", 0.5) for note in (low, mid, high, mid, low, mid, high, mid)]
    tune = [
        ("E5", 1.5), ("D5", 0.5), ("C5", 1), ("A4", 1),
        ("C5", 1.5), ("D5", 0.5), ("E5", 2),
        ("F5", 1.5), ("E5", 0.5), ("C5", 1), ("A4", 1),
        ("C5", 1), ("A4", 1), ("F4", 2),
        ("G5", 1.5), ("E5", 0.5), ("C5", 1), ("E5", 1),
        ("G5", 1), ("E5", 1), ("C5", 2),
        ("D5", 1.5), ("B4", 0.5), ("G4", 1), ("B4", 1),
        ("E5", 1), ("G#4", 1), ("B4", 1), ("-", 1),
    ]
    return mix(
        line(bass, beat, triangle, 0.42, hold=0.95),
        line(arp, beat, thin, 0.10, hold=0.7),
        line(tune, beat, square, 0.17, hold=0.85),
    )


SOUNDS = {
    # A quick rise: the hop.
    "jump.wav": sweep(square, 260, 620, 0.13, 0.42, curve=0.6),
    # Two bright notes a fifth apart: an ember. The game raises the pitch along a run.
    "ember.wav": mix(sweep(square, 988, 988, 0.05, 0.36), after(0.045, sweep(square, 1480, 1480, 0.12, 0.36))),
    # A fall with a crackle under it: hurt.
    "hurt.wav": mix(sweep(square, 420, 70, 0.34, 0.45, curve=0.5), sweep(Noise(), 1, 1, 0.2, 0.3)),
    # A short low knock: a crawler flattened.
    "stomp.wav": mix(sweep(triangle, 300, 60, 0.12, 0.7, curve=0.4), sweep(Noise(), 1, 1, 0.05, 0.25)),
    # A soft chime: a lantern takes the flame.
    "lantern.wav": mix(sweep(triangle, 660, 660, 0.3, 0.5), after(0.07, sweep(triangle, 990, 990, 0.38, 0.45))),
    # A climb to a held chord: the beacon burns.
    "win.wav": mix(
        line([("A4", 1), ("C5", 1), ("E5", 1), ("A5", 1), ("E5", 1), ("A5", 4)], 0.11, square, 0.3),
        after(0.55, line([("C5", 4)], 0.11, triangle, 0.3)),
        after(0.55, line([("E5", 4)], 0.11, thin, 0.12)),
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
