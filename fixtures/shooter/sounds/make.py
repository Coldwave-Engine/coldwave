#!/usr/bin/env python3
"""Makes The Last Lamplighter's sounds from square and triangle waves and a fixed noise. Mono, 8 bits,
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
    """Eight bars in E minor at 112: a slow walk at dusk, ending on the turn back."""
    beat = 60 / 112
    bass = []
    for root, fifth in [("E2", "B2"), ("E2", "B2"), ("C2", "G2"), ("C2", "G2"),
                        ("A1", "E2"), ("A1", "E2"), ("B1", "F#2"), ("B1", "D#2")]:
        bass += [(root, 1), ("-", 0.5), (root, 0.5), (fusion, 1), (root, 0.5), (fusion, 0.5)]
    arp = []
    for low, mid, high in [("E3", "G3", "B3"), ("E3", "G3", "B3"), ("C3", "E3", "G3"), ("C3", "E3", "G3"),
                           ("A2", "C3", "E3"), ("A2", "C3", "E3"), ("B2", "D#3", "F#3"), ("B2", "D#3", "F#3")]:
        up = low[:-1] + str(int(low[-1]) + 1)
        arp += [(n, 0.5) for n in (low, mid, high, up, high, mid, low, mid)]
    tune = [
        ("B4", 1.5), ("G4", 0.5), ("E4", 2),
        ("-", 1), ("E4", 0.5), ("F#4", 0.5), ("G4", 2),
        ("G4", 1.5), ("E4", 0.5), ("C4", 2),
        ("-", 1), ("C4", 0.5), ("E4", 0.5), ("G4", 1), ("A4", 1),
        ("C5", 1.5), ("B4", 0.5), ("A4", 2),
        ("-", 1), ("A4", 0.5), ("B4", 0.5), ("C5", 1), ("E5", 1),
        ("D#5", 1.5), ("B4", 0.5), ("F#4", 2),
        ("B4", 1), ("A4", 1), ("F#4", 1), ("D#4", 1),
    ]
    return mix(
        line(bass, beat, triangle, 0.40, hold=0.9),
        line(arp, beat, thin, 0.07, hold=0.6),
        line(tune, beat, square, 0.14, hold=0.9),
        drums("k---h---k-k-h-s-" * 4, beat, 0.13),
    )


SOUNDS = {
    # A bolt of light leaves the barrel.
    "shot.wav": sweep(thin, 900, 420, 0.07, 0.28, curve=0.5),
    # It lands.
    "hit.wav": mix(sweep(square, 520, 380, 0.05, 0.3), sweep(Noise(), 1, 1, 0.03, 0.2)),
    # A foe goes out.
    "pop.wav": mix(sweep(triangle, 420, 90, 0.16, 0.6, curve=0.5), sweep(Noise(11), 1, 1, 0.09, 0.3)),
    # The lamplighter is touched.
    "hurt.wav": mix(sweep(square, 300, 70, 0.3, 0.45, curve=0.5), sweep(Noise(3), 1, 1, 0.18, 0.3)),
    # Something good picked up.
    "pick.wav": line([("E5", 1), ("G5", 1), ("B5", 2)], 0.055, square, 0.3),
    # A ram winds up.
    "charge.wav": sweep(thin, 140, 520, 0.42, 0.3, curve=1.6, fall=0.4),
    # The Dusk throws.
    "orb.wav": sweep(triangle, 260, 180, 0.12, 0.5),
    # A new wave.
    "wave.wav": line([("E4", 1), ("B4", 1), ("E5", 3)], 0.09, square, 0.28),
    # The Dusk changes.
    "phase.wav": mix(sweep(Noise(21), 1, 1, 0.6, 0.45, fall=2.0), sweep(square, 110, 55, 0.7, 0.4, curve=0.6)),
    # A burst: the Dusk breaks, or anything big.
    "boom.wav": mix(sweep(Noise(9), 1, 1, 0.5, 0.55, fall=2.2), sweep(triangle, 150, 30, 0.5, 0.7, curve=0.4)),
    # The light goes out.
    "over.wav": line([("E4", 2), ("D4", 2), ("C4", 2), ("B3", 5)], 0.13, square, 0.3),
    # Morning.
    "dawn.wav": mix(
        line([("E4", 1), ("G4", 1), ("B4", 1), ("E5", 1), ("B4", 1), ("E5", 5)], 0.11, square, 0.28),
        after(0.55, line([("G5", 5)], 0.11, triangle, 0.3)),
        after(0.55, line([("B5", 5)], 0.11, thin, 0.1)),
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
