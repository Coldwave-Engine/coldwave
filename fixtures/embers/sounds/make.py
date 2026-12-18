#!/usr/bin/env python3
"""Makes Embers' sounds. Run it from anywhere: python3 sounds/make.py

Made here from square and triangle waves and a fixed noise, and kept small: mono, 8 bits,
11025 samples a second. The same input always writes the same bytes, so the WAV files
beside this script are checked in and this is how to change them. Only the standard
library is used.
"""
import math
import pathlib
import wave

RATE = 11025


def square(phase):
    return 1.0 if phase % 1.0 < 0.5 else -1.0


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


def sweep(wave_of, start, end, seconds, loudness, attack=0.004):
    """One voice sliding from `start` to `end` Hz and fading out."""
    samples, phase = [], 0.0
    count = int(RATE * seconds)
    for at in range(count):
        t = at / count
        phase += (start + (end - start) * t) / RATE
        fade = min(1.0, at / (RATE * attack)) * (1 - t) ** 1.5
        samples.append(wave_of(phase) * loudness * fade)
    return samples


def mix(*voices):
    length = max(len(voice) for voice in voices)
    return [sum(voice[at] for voice in voices if at < len(voice)) for at in range(length)]


def after(seconds, samples):
    return [0.0] * int(RATE * seconds) + samples


def notes(names, each, wave_of, loudness):
    """A run of notes in Hz, each `each` seconds, one after another."""
    out = []
    for at, hz in enumerate(names):
        out = mix(out, after(at * each, sweep(wave_of, hz, hz, each * 1.6, loudness))) if out else sweep(wave_of, hz, hz, each * 1.6, loudness)
    return out


def write(name, samples):
    path = pathlib.Path(__file__).with_name(name + ".wav")
    with wave.open(str(path), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(1)
        out.setframerate(RATE)
        out.writeframes(bytes(max(0, min(255, round(128 + 127 * s))) for s in samples))


write("ember", mix(sweep(triangle, 660, 1320, 0.18, 0.5), after(0.06, sweep(square, 990, 1980, 0.16, 0.18))))
write("jump", sweep(square, 220, 520, 0.14, 0.22))
write("hurt", mix(sweep(Noise(3), 0, 0, 0.35, 0.45), sweep(square, 180, 60, 0.35, 0.25)))
write("start", notes([392, 523, 659], 0.08, triangle, 0.45))
write("win", notes([523, 659, 784, 1047, 784, 1047], 0.11, triangle, 0.45))
# A warden's growl when it sees you: a low rasp that slides down, with a rumble.
write("growl", mix(sweep(Noise(6), 0, 0, 0.5, 0.35), sweep(square, 110, 70, 0.5, 0.3), sweep(triangle, 55, 45, 0.5, 0.35)))
write("lose", notes([392, 330, 262, 196], 0.16, square, 0.22))


# The music: a dusk loop of 16 seconds, four chords of A minor (Am, F, C, G) held two
# seconds each and played twice, the second time with a slow line above, soft triangle
# voices that swell in and out so that its end meets its start with no click.
def pad(freqs, seconds, loudness):
    count = int(RATE * seconds)
    phases, out = [0.0] * len(freqs), []
    for at in range(count):
        swell = math.sin(math.pi * at / count) ** 2
        sample = 0.0
        for k, hz in enumerate(freqs):
            phases[k] += hz / RATE
            sample += triangle(phases[k])
        out.append(sample / len(freqs) * loudness * swell)
    return out


CHORDS = [[110.0, 220.0, 261.63, 329.63], [87.31, 174.61, 220.0, 261.63], [65.41, 130.81, 196.0, 261.63], [98.0, 196.0, 246.94, 293.66]]
LINE = [659.26, 587.33, 523.25, 493.88]
theme = []
for turn in range(2):
    for at, chord in enumerate(CHORDS):
        part = pad(chord, 2.0, 0.32)
        if turn == 1:
            part = mix(part, pad([LINE[at]], 2.0, 0.08))
        theme += part
write("dusk", theme)
