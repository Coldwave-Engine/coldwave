#!/usr/bin/env python3
"""Makes Breaker's sounds from square and triangle waves and a fixed noise. Mono, 8 bits,
11025 samples a second. Standard library only; the same bytes on every run."""
import pathlib
import wave

RATE = 11025


def square(phase):
    return 1.0 if phase % 1.0 < 0.5 else -1.0


def thin(phase):
    return 1.0 if phase % 1.0 < 0.25 else -1.0


def triangle(phase):
    return 4 * abs(phase % 1.0 - 0.5) - 1


class Noise:
    def __init__(self, seed=0x2545F491):
        self.state = seed

    def __call__(self, _phase):
        self.state = (self.state * 1103515245 + 12345) & 0x7FFFFFFF
        return self.state / 0x3FFFFFFF - 1


def sweep(wave_of, start, end, seconds, loudness, attack=0.004, curve=1.0, fall=1.5):
    samples, phase = [], 0.0
    count = int(RATE * seconds)
    for at in range(count):
        t = at / count
        phase += (start + (end - start) * t**curve) / RATE
        fade = min(1.0, at / (RATE * attack)) * (1 - t) ** fall
        samples.append(wave_of(phase) * loudness * fade)
    return samples


def mix(*voices):
    length = max(len(voice) for voice in voices)
    return [sum(voice[at] for voice in voices if at < len(voice)) for at in range(length)]


def after(seconds, samples):
    return [0.0] * int(RATE * seconds) + samples


STEPS = {"C": -9, "D": -7, "E": -5, "F": -4, "G": -2, "A": 0, "B": 2}


def pitch(name):
    sharp = 1 if "#" in name else 0
    return 220.0 * 2 ** ((STEPS[name[0]] + sharp) / 12 + int(name[-1]) - 3)


def line(notes, beat, wave_of, loudness, hold=0.9):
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


def drums(pattern, beat, loudness):
    """`k` a kick, `h` a hat, `s` a snare, `-` nothing: one letter a half beat."""
    samples = []
    count = int(RATE * beat / 2)
    for letter in pattern:
        if letter == "k":
            hit = sweep(triangle, 150, 40, 0.09, loudness * 1.6, curve=0.5)
        elif letter == "s":
            hit = sweep(Noise(77), 1, 1, 0.08, loudness)
        elif letter == "h":
            hit = sweep(Noise(5), 1, 1, 0.02, loudness * 0.5)
        else:
            hit = []
        samples += (hit + [0.0] * count)[:count]
    return samples


def theme():
    """Eight bars in D minor at 138, driving, ending on the turn back to the start."""
    beat = 60 / 138
    bass = []
    for root, fifth in [("D2", "A2"), ("D2", "A2"), ("A#1", "F2"), ("A#1", "F2"),
                        ("G2", "D3"), ("G2", "D3"), ("A2", "E3"), ("A2", "C#3")]:
        up = root[:-1] + str(int(root[-1]) + 1)
        bass += [(root, 0.5), (root, 0.5), (up, 0.5), (root, 0.5), (fusion, 0.5), (root, 0.5), (up, 0.5), (fusion, 0.5)]
    tune = [
        ("D4", 0.5), ("-", 0.5), ("F4", 0.5), ("A4", 1), ("G4", 0.5), ("F4", 1),
        ("E4", 0.5), ("F4", 0.5), ("D4", 2), ("-", 1),
        ("D4", 0.5), ("-", 0.5), ("F4", 0.5), ("A#4", 1), ("A4", 0.5), ("F4", 1),
        ("G4", 0.5), ("A4", 0.5), ("F4", 2), ("-", 1),
        ("G4", 0.5), ("-", 0.5), ("A#4", 0.5), ("D5", 1), ("C5", 0.5), ("A#4", 1),
        ("A4", 0.5), ("A#4", 0.5), ("G4", 2), ("-", 1),
        ("A4", 0.5), ("-", 0.5), ("C#5", 0.5), ("E5", 1), ("D5", 0.5), ("C#5", 1),
        ("A4", 1), ("G4", 1), ("E4", 1), ("C#4", 1),
    ]
    beat_line = "k-h-s-hkk-h-s-hh" * 4
    return mix(
        line(bass, beat, triangle, 0.40, hold=0.8),
        line(tune, beat, square, 0.15, hold=0.85),
        line([(n, b) for n, b in tune], beat, thin, 0.05, hold=0.5),
        drums(beat_line, beat, 0.16),
    )


SOUNDS = {
    # A short dry tick: a brick. The game raises its pitch along a combo.
    "brick.wav": mix(sweep(square, 720, 540, 0.07, 0.4), sweep(Noise(), 1, 1, 0.03, 0.15)),
    # A hard high clink: steel that held.
    "steel.wav": mix(sweep(thin, 1900, 1700, 0.09, 0.3), sweep(triangle, 950, 900, 0.12, 0.3)),
    # A duller knock: iron.
    "iron.wav": mix(sweep(triangle, 240, 180, 0.08, 0.6), sweep(thin, 1200, 1150, 0.04, 0.12)),
    # A round low pop: the paddle.
    "paddle.wav": sweep(triangle, 330, 250, 0.09, 0.75, curve=0.5),
    # A soft tap: a wall.
    "wall.wav": sweep(triangle, 520, 480, 0.04, 0.45),
    # A burst that falls away: powder.
    "boom.wav": mix(sweep(Noise(9), 1, 1, 0.42, 0.55, fall=2.2), sweep(triangle, 160, 35, 0.4, 0.7, curve=0.4)),
    # Three notes up: a capsule caught.
    "power.wav": line([("D5", 1), ("F5", 1), ("A5", 2)], 0.06, square, 0.3),
    # The ball leaves the paddle.
    "launch.wav": sweep(square, 300, 760, 0.1, 0.32, curve=0.6),
    # A fall: a ball lost.
    "lose.wav": mix(sweep(square, 380, 60, 0.45, 0.4, curve=0.5), sweep(Noise(3), 1, 1, 0.2, 0.2)),
    # A climb to a held fifth: the level is clear.
    "clear.wav": mix(
        line([("D4", 1), ("F4", 1), ("A4", 1), ("D5", 1), ("A4", 1), ("D5", 4)], 0.1, square, 0.28),
        after(0.5, line([("A5", 4)], 0.1, triangle, 0.3)),
    ),
    # Down and out: the game is over.
    "over.wav": line([("D4", 2), ("C4", 2), ("A#3", 2), ("A3", 5)], 0.13, square, 0.3),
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
