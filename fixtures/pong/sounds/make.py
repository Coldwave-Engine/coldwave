#!/usr/bin/env python3
"""Makes Pong's four sounds. Run it from anywhere: python3 fixtures/pong/sounds/make.py

The sounds are square waves with a fade, the way a 1970s console made them, kept tiny:
mono, 8 bits, 11025 samples a second. The same input always writes the same bytes, so
the WAV files beside this script are checked in and this is how to change them.
"""
import pathlib
import wave

RATE = 11025


def tone(notes, loudness=0.5):
    """Square waves one after the other: (frequency in Hz, seconds) each, fading out."""
    samples = []
    for frequency, seconds in notes:
        count = int(RATE * seconds)
        for at in range(count):
            high = (at * frequency * 2 // RATE) % 2 == 0
            fade = min(1.0, at / 20) * (1 - at / count)
            samples.append(128 + round((127 if high else -127) * loudness * fade))
    return bytes(samples)


SOUNDS = {
    "hit.wav": tone([(440, 0.06)]),
    "wall.wav": tone([(220, 0.05)]),
    "point.wav": tone([(330, 0.08), (165, 0.18)]),
    "win.wav": tone([(392, 0.1), (523, 0.1), (659, 0.1), (784, 0.3)]),
}

folder = pathlib.Path(__file__).parent
for name, samples in SOUNDS.items():
    with wave.open(str(folder / name), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(1)
        file.setframerate(RATE)
        file.writeframes(samples)
    print(f"{name}: {(folder / name).stat().st_size} bytes")
