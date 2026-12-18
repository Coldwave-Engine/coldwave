#!/usr/bin/env python3
"""Writes the sound sample's two WAV files with the standard library: blip.wav, a short
falling tone, and hum.wav, a one-second loop of two soft tones for music. 16-bit mono at
11,025 a second. Run it again to make the same bytes."""
import math
import struct
import wave
from pathlib import Path

RATE = 11025


def write(name, samples):
    with wave.open(str(Path(__file__).with_name(name)), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes(b"".join(struct.pack("<h", round(s * 32767)) for s in samples))


def blip(n=int(RATE * 0.12)):
    for i in range(n):
        t = i / RATE
        yield 0.5 * math.sin(2 * math.pi * (880 - 2400 * t) * t) * (1 - i / n)


def hum(n=RATE):
    # Whole cycles of 110 and 165 Hz in one second, so the loop has no click.
    for i in range(n):
        t = i / RATE
        yield 0.15 * math.sin(2 * math.pi * 110 * t) + 0.1 * math.sin(2 * math.pi * 165 * t)


write("blip.wav", blip())
write("hum.wav", hum())
