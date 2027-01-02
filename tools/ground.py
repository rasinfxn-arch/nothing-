"""What the streets of the suburb are made of (rebirth/crates/ingame/src/scene.rs): DCUO's own pictures of Metropolis' streets, walks and lawns,
taken out of the DCUO on the PC of whoever plays. What comes out is DCUO's and is never passed on.

    python tools/ground.py OUT.BIN

One after the other: [name 16 bytes, how many bytes, a DDS file with all its smaller sizes].
"""
import glob
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import textures
from package import COOKED, Package

# In the order `GROUND` in scene.rs has them, and in which files of Metropolis they are.
PICTURES = [("lane", "ETEXMETTIL0109_DIFFUSE", "10-10"), ("curb", "ETEXMETTIL0106_DIFFUSE", "0-10"), ("slab", "ETEXMETTIL0112_DIFFUSE", "6-12"), ("paving", "ETEXMETTIL0113_DIFFUSE", "0-10"), ("lawn", "ETEXMETTER0103_DIFFUSE", "0-9"), ("wall", "ETEXMETTIL0105_DIFFUSE", "10-10")]


def dds(package, thing):
    """A picture as it is packed there, no larger than 1024, with every smaller size."""
    values, sizes = textures.levels(package, thing)
    code, block = textures.PACKED[str(values.get("Format", "PF_DXT1"))]
    out, first = [], None
    for wide, high, flags, size, where in sizes:
        if flags & textures.UNUSED or size == 0 or (first is None and max(wide, high) > 2048):
            continue
        if first and (wide, high) != (max(1, first[0] >> len(out)), max(1, first[1] >> len(out))):
            break
        raw = textures.apart(str(values.get("TextureFileCacheName", "")), size, sizes) if flags & textures.APART else package.data[where:where + size]
        if raw is None:
            continue
        raw = textures.whole(raw) if flags & textures.LZO else raw
        first = first or (wide, high)
        out.append(raw[:max(1, (wide + 3) // 4) * max(1, (high + 3) // 4) * block])
    head = struct.pack("<4s7I44x2I4s5I4I4x", b"DDS ", 124, 0xA1007, first[1], first[0], len(out[0]), 0, len(out), 32, 4, code, 0, 0, 0, 0, 0, 0x401008, 0, 0, 0)
    return first, len(out), head + b"".join(out)


def main(out):
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with open(out, "wb") as file:
        for name, called, part in PICTURES:
            package = Package(glob.glob(os.path.join(COOKED, "MAPS", "METROPOLIS", "MMET101", "**", "MMET101-SHARED-%s.UPK" % part), recursive=True)[0])
            size, many, data = dds(package, next(one for one in package.objects if one.kind == "Texture2D" and one.name.upper() == called))
            file.write(name.encode().ljust(16, b"\0") + struct.pack("<I", len(data)) + data)
            print("%-7s %dx%d, %d sizes, %.0f KB" % (name, *size, many, len(data) / 1024))


if __name__ == "__main__":
    main(sys.argv[1])
