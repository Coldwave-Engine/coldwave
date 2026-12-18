"""Three quiet, periodic tones; each file ends exactly on a period boundary."""
from pathlib import Path
import math
import struct
import wave
for name, frequency in [("low", 100), ("mid", 250), ("high", 400)]:
    with wave.open(str(Path(__file__).with_name(name + ".wav")), "wb") as out:
        out.setparams((1, 2, 48000, 4800, "NONE", "not compressed"))
        out.writeframes(b"".join(struct.pack("<h", round(3000 * math.sin(2 * math.pi * frequency * i / 48000))) for i in range(4800)))
