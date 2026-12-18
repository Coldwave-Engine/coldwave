#!/usr/bin/env python3
"""Makes the fixture's sounds. Run it from this folder: python3 make.py [FOLDER]

blip.wav is one short note, written here. The two Ogg Vorbis files are checked in and
are not written by this script, because no encoder is part of the repository:

  tune.ogg   a second of four notes that ends where it starts, so it goes round with no
             click. Short, so the engine decodes it whole.
  theme.ogg  the tune eleven times, each time a little louder, the right side half as
             loud as the left. Longer than ten seconds, so the engine streams it.

Both were encoded once from the WAV files this script writes into FOLDER when it is
given one (tune-source.wav, theme-source.wav: sine waves, stereo, 16 bits, 44100
samples a second), with libvorbis 1.3.7's examples/encoder_example.c set to quality 0.5,
which reads the WAV on its standard input. That encoder takes a file's serial number
from the clock, so encoding again gives the same sound in slightly different bytes.
Tests in frost_audio depend on the lengths (44100 and 485100 moments) and the levels above.

The same input always writes the same bytes. Standard library only."""
import math
import pathlib
import struct
import sys
import wave


def write(name, rate, channels, moments):
    with wave.open(str(name), "wb") as out:
        out.setnchannels(channels)
        out.setsampwidth(2)
        out.setframerate(rate)
        out.writeframes(b"".join(struct.pack("<" + "h" * channels, *moment) for moment in moments))


count = 22050 // 20
write("blip.wav", 22050, 1, [(round(math.sin(math.tau * 44 * at / count) * (1 - at / count) * 12000),) for at in range(count)])

if len(sys.argv) > 1:
    folder = pathlib.Path(sys.argv[1])
    # Each note is a whole number of waves long, so the tune's end meets its start at zero.
    tune = []
    for frequency in (220, 330, 440, 330):
        count = 44100 // 4
        tune += [math.sin(math.tau * round(frequency / 4) * at / count) for at in range(count)]
    write(folder / "tune-source.wav", 44100, 2, [(round(s * 12000), round(s * 12000)) for s in tune])
    laps = [(round(s * (4000 + lap * 700)), round(s * (2000 + lap * 350))) for lap in range(11) for s in tune]
    write(folder / "theme-source.wav", 44100, 2, laps)
