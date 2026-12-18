"""The limiter fixture's two sounds: a kart's engine note, rich in overtones for a
low-pass to open, and a hit. Each file ends exactly on a period boundary."""
from pathlib import Path
import math
import struct
import wave


def write(name, samples):
    with wave.open(str(Path(__file__).with_name(name + ".wav")), "wb") as out:
        out.setparams((1, 2, 48000, len(samples), "NONE", "not compressed"))
        out.writeframes(b"".join(struct.pack("<h", round(32767 * s)) for s in samples))


# A tenth of a second of 110 Hz with fifteen overtones, each a little quieter.
write("engine", [
    0.3 * sum(math.sin(2 * math.pi * 110 * k * i / 48000) / k for k in range(1, 17))
    for i in range(4800)
])
# A tenth of a second of 900 Hz that dies away.
write("hit", [0.75 * math.sin(2 * math.pi * 900 * i / 48000) * (1 - i / 4800) ** 2 for i in range(4800)])
