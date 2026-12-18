#!/usr/bin/env python3
"""Makes Vigil's sounds. Run it from anywhere: python3 fixtures/arena/sounds/make.py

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

# Twelve-tone names to steps above A. The tune is in D minor.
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
    """Eight bars over a walking bass that end where they begin, so the loop has no seam."""
    beat = 60 / 150
    bass = []
    for root in ["D2", "D2", "A#2", "A#2", "F2", "F2", "C3", "A2"]:
        octave = root[:-1] + str(int(root[-1]) + 1)
        bass += [(root, 0.5), (root, 0.5), (octave, 0.5), (root, 0.5), (root, 0.5), (octave, 0.5), (root, 0.5), (octave, 0.5)]
    tune = [
        ("D5", 1), ("F5", 1), ("A5", 1.5), ("G5", 0.5),
        ("F5", 1), ("D5", 1), ("-", 1), ("A4", 1),
        ("A#4", 1), ("D5", 1), ("F5", 1.5), ("E5", 0.5),
        ("D5", 2), ("-", 2),
        ("C5", 1), ("F5", 1), ("A5", 1.5), ("G5", 0.5),
        ("F5", 1), ("C5", 1), ("-", 1), ("F5", 1),
        ("E5", 1), ("G5", 1), ("C5", 1), ("E5", 1),
        ("C#5", 1.5), ("E5", 0.5), ("A4", 1), ("-", 1),
    ]
    return mix(line(bass, beat, triangle, 0.40, hold=0.8), line(tune, beat, thin, 0.15, hold=0.8))


SOUNDS = {
    # A short bright tick: a spark of light leaves the lamp. Played often, so it is quiet.
    "spark.wav": sweep(thin, 1320, 880, 0.06, 0.22, curve=0.5),
    # A soft puff: a moth is gone.
    "pop.wav": mix(sweep(triangle, 520, 140, 0.10, 0.5, curve=0.5), sweep(Noise(), 1, 1, 0.06, 0.2)),
    # A rising buzz: a wasp makes up its mind.
    "buzz.wav": sweep(square, 110, 240, 0.30, 0.22, attack=0.05, curve=2.0),
    # A fall with a crackle under it: the keeper is stung.
    "hurt.wav": mix(sweep(square, 380, 60, 0.36, 0.45, curve=0.5), sweep(Noise(), 1, 1, 0.22, 0.3)),
    # Two notes up: an ember picked up.
    "ember.wav": mix(sweep(square, 784, 784, 0.05, 0.3), after(0.05, sweep(square, 1175, 1175, 0.12, 0.3))),
    # Three quick notes: the next wave is coming.
    "wave.wav": line([("D4", 1), ("A4", 1), ("D5", 2)], 0.09, square, 0.3),
    # A slow fall: the lamp is out.
    "over.wav": line([("D4", 2), ("C4", 2), ("A#3", 2), ("A3", 5)], 0.13, triangle, 0.5),
    # A climb to a held chord: dawn.
    "dawn.wav": mix(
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
