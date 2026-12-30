"""DCUO's own sounds, out of its banks (FSB4, not encrypted, as FMOD wrote them). Private use on this computer only.

    python tools/banks.py [WORD ...]      which sounds there are, by the words in their names
"""
import glob
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import COOKED  # noqa: E402

FOLDER = os.path.join(COOKED, "FMODBIN")
MPEG, IMA, PCM16 = 0x00000200, 0x00400000, 0x00000010


def sounds(path):
    """[(name, seconds, mode, rate, channels, where its data is, how long that is)] of one bank."""
    with open(path, "rb") as file:
        head = file.read(48)
        if head[:4] != b"FSB4":
            raise ValueError("not a plain bank: " + path)
        count, headers, _, _, flags = struct.unpack_from("<5I", head, 4)
        table = file.read(headers)
    out, at, data = [], 0, 48 + headers
    for _ in range(count):
        size, name, samples, packed, _, _, mode, rate, _, _, _, channels = struct.unpack_from("<H30s6I3HH" if False else "<H30s5IiHhHH", table, at)
        out.append((name.split(b"\0")[0].decode("latin1"), samples / max(rate, 1), mode, rate, channels, data, packed))
        at += size
        # Each begins at an even place.
        data += packed
        if flags & 0x40:
            data = (data + 31) & ~31
    return out


def banks(word=""):
    return sorted(path for path in glob.glob(os.path.join(FOLDER, "*.FSB")) if word in os.path.basename(path))


if __name__ == "__main__":
    words = [word.upper() for word in sys.argv[1:]]
    for path in banks():
        for one in sounds(path):
            if any(word in one[0].upper() for word in words):
                print("%-24s %-32s %6.1f s  mode %08x  %d Hz x%d" % (os.path.basename(path), *one[:5]))
