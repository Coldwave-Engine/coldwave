#!/usr/bin/env python3
"""Makes Flint's sounds. Run it from anywhere: python3 sounds/make.py

Made here from sine waves, a fixed noise and simple filters, mono, 16 bits, 22050 samples
a second. The same input always writes the same bytes, so the WAV files beside this script
are checked in and this is how to change them. Only the standard library is used.

  shot     the pistol: a sharp crack over a short low thump, with a little tail
  dry      the trigger on an empty magazine: one small click
  reload   the magazine out, a new one in, and the slide let go: three clicks
  ring     a shot on a target's plate: a bright steel ping
  bull     the middle of a plate: the ping with a second one a fifth above
  rise     a target coming up: a short mechanical whirr ending in a knock
  wave     the next wave: two notes up
  start    the round begins: three notes up
  end      the round ends: a cadence of four notes
  step     a footstep on stone: a soft, dull tap
  land     landing from a jump: a heavier one
"""
import math
import pathlib
import struct
import wave

RATE = 22050


class Noise:
    """The same hiss on every run."""

    def __init__(self, seed=0x2545F491):
        self.state = seed

    def __call__(self):
        self.state = (self.state * 1103515245 + 12345) & 0x7FFFFFFF
        return self.state / 0x3FFFFFFF - 1


def seconds(s):
    return int(RATE * s)


def envelope(count, attack, decay):
    """Up in `attack` seconds, then down exponentially with a time constant of `decay`."""
    rise = max(1, seconds(attack))
    return [min(1.0, at / rise) * math.exp(-max(0, at - rise) / (RATE * decay)) for at in range(count)]


def tone(hz, length, attack, decay, loudness, slide=0.0):
    """A sine at `hz` (sliding by `slide` Hz over its length) shaped by the envelope."""
    count, phase, out = seconds(length), 0.0, []
    shape = envelope(count, attack, decay)
    for at in range(count):
        phase += (hz + slide * at / count) / RATE
        out.append(math.sin(2 * math.pi * phase) * shape[at] * loudness)
    return out


def hiss(length, attack, decay, loudness, low=1.0, seed=0x2545F491):
    """Noise, made duller by a one-pole low pass of `low` (1 leaves it bright)."""
    noise, count, value, out = Noise(seed), seconds(length), 0.0, []
    shape = envelope(count, attack, decay)
    for at in range(count):
        value += (noise() - value) * low
        out.append(value * shape[at] * loudness)
    return out


def mix(*voices):
    length = max(len(voice) for voice in voices)
    return [sum(voice[at] for voice in voices if at < len(voice)) for at in range(length)]


def after(s, samples):
    return [0.0] * seconds(s) + samples


def notes(freqs, each, loudness):
    out = [0.0]
    for at, hz in enumerate(freqs):
        out = mix(out, after(at * each, mix(tone(hz, each * 3, 0.004, each * 1.2, loudness),
                                            tone(hz * 2, each * 2, 0.004, each * 0.5, loudness * 0.25))))
    return out


def click(loudness, hz=2600, seed=1):
    return mix(hiss(0.03, 0.0005, 0.004, loudness, 0.8, seed), tone(hz, 0.03, 0.0005, 0.006, loudness * 0.6))


def write(name, samples):
    path = pathlib.Path(__file__).with_name(name + ".wav")
    with wave.open(str(path), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes(b"".join(struct.pack("<h", max(-32767, min(32767, round(32767 * s)))) for s in samples))


write("shot", mix(hiss(0.35, 0.0008, 0.035, 0.55, 0.9),  # the crack
                  hiss(0.45, 0.002, 0.09, 0.3, 0.12, seed=7),  # its tail off the walls
                  tone(95, 0.25, 0.002, 0.05, 0.45, slide=-45)))  # the thump
write("dry", click(0.35, 3200))
write("reload", mix(click(0.4, 1800, 2), after(0.32, click(0.45, 2200, 3)), after(0.72, mix(click(0.5, 1500, 4), tone(420, 0.08, 0.001, 0.02, 0.2)))))
write("ring", mix(tone(1480, 0.6, 0.001, 0.16, 0.36), tone(3700, 0.3, 0.001, 0.05, 0.12), hiss(0.03, 0.0005, 0.006, 0.25)))
write("bull", mix(tone(1480, 0.7, 0.001, 0.18, 0.3), after(0.06, tone(2220, 0.7, 0.001, 0.2, 0.3)), hiss(0.03, 0.0005, 0.006, 0.25)))
write("rise", mix(tone(140, 0.28, 0.02, 0.2, 0.25, slide=120), hiss(0.28, 0.02, 0.2, 0.12, 0.3), after(0.26, mix(tone(160, 0.12, 0.001, 0.03, 0.35), click(0.3, 900, 5)))))
write("wave", notes([659.26, 987.77], 0.11, 0.3))
write("start", notes([523.25, 659.26, 783.99], 0.09, 0.3))
write("end", notes([783.99, 659.26, 523.25, 783.99 * 1.0], 0.14, 0.28))
write("step", mix(hiss(0.09, 0.002, 0.018, 0.35, 0.18, seed=11), tone(110, 0.08, 0.002, 0.015, 0.2)))
write("land", mix(hiss(0.16, 0.002, 0.04, 0.5, 0.15, seed=13), tone(80, 0.14, 0.002, 0.035, 0.4)))
