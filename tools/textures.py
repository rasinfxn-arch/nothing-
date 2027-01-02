"""Reads pictures out of the installed game's packages (Texture2D), also those whose large sizes are kept in a texture cache file.

    python tools/textures.py list WORDS [FOLDER ...]       names that fit a regular expression, with their sizes
    python tools/textures.py save PACKAGE NAME OUT.png     one of them

Nothing is written into the game's folder, and what comes out is DCUO's art: it stays on this computer.
"""
import concurrent.futures
import glob
import io
import json
import os
import re
import struct
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import COOKED, Package, unpack  # noqa: E402

PACKED = {"PF_DXT1": (b"DXT1", 8), "PF_DXT3": (b"DXT3", 16), "PF_DXT5": (b"DXT5", 16)}
# Where the bytes of one size are: not kept, in a file of their own, packed.
UNUSED, APART, ZLIB, LZO = 0x20, 0x01, 0x02, 0x10


def whole(raw):
    """Data in packed blocks, as in a package."""
    tag, block, _, size = struct.unpack_from("<4I", raw, 0)
    if tag != 0x9E2A83C1:
        return raw
    count = (size + block - 1) // block
    sizes = [struct.unpack_from("<2I", raw, 16 + 8 * n) for n in range(count)]
    at, out = 16 + 8 * count, b""
    for small, big in sizes:
        out += unpack(raw[at:at + small], big)
        at += small
    return out


def levels(package, thing):
    """(its values, [(width, height, flags, bytes it takes, where)]) of a picture, the largest first."""
    values, at = package.tagged(thing.at + 4, thing.at + thing.size)
    d, end = package.data, thing.at + thing.size
    # Behind the values comes the picture it was made from, which a finished game has not; then how many sizes there are.
    for start in range(at, min(at + 40, end - 24), 4):
        many = struct.unpack_from("<i", d, start)[0]
        if not 1 <= many <= 14:
            continue
        out, here = [], start + 4
        for _ in range(many):
            if here + 24 > end:
                break
            flags, count, size, where = struct.unpack_from("<4i", d, here)
            here += 16
            inside = not flags & (UNUSED | APART)
            place = here
            if inside:
                here += size
            if size < 0 or count < 0 or here + 8 > end:
                break
            wide, high = struct.unpack_from("<2i", d, here)
            here += 8
            if not (1 <= wide <= 8192 and 1 <= high <= 8192):
                break
            out.append((wide, high, flags, size, place if inside else where))
        if len(out) == many:
            return values, out
    return values, []


def pieces(path):
    """[(where, how long, how long unpacked)] of everything in one file of a texture cache: each begins on a whole page."""
    out = []
    with open(path, "rb") as file:
        data = file.read()
    for at in range(0, len(data) - 16, 4096):
        if data[at:at + 4] == b"\xc1\x83\x2a\x9e":
            _, block, small, big = struct.unpack_from("<4I", data, at)
            if block and big < 1 << 26:
                out.append((at, small + 16 + 8 * ((big + block - 1) // block), big))
    return path, out


def index(name):
    """What is in all files of a cache. It takes a while to find out, so it is kept (REBIRTH_TEXTURES says in which folder)."""
    kept = os.path.join(os.environ.get("REBIRTH_TEXTURES", tempfile.gettempdir()), "dcuo-textures-%s.json" % name.lower())
    for _ in range(20):
        if not os.path.exists(kept):
            break
        try:
            with open(kept) as file:
                return json.load(file)
        except PermissionError:
            time.sleep(0.1)  # another tool puts it there just now
    paths = [path for path in glob.glob(os.path.join(COOKED, "TEXTUREFILECACHE", name + "*.TFC")) if re.fullmatch(re.escape(name) + r"\d*\.TFC", os.path.basename(path), re.I)]
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        out = [[path, some] for path, some in pool.map(pieces, paths)]
    # Several tools ask at once: nobody may find half of it.
    half = "%s.%d" % (kept, os.getpid())
    with open(half, "w") as file:
        json.dump(out, file)
    try:
        os.replace(half, kept)
    except PermissionError:
        os.remove(half)  # another one was first, and somebody reads it just now
    return out


def apart(name, size, sizes):
    """Data out of one of the many files of a texture cache. Which one it is and where is written in a way of the game's own; but all
    sizes of one picture lie near each other in one file, and how long each is, is known."""
    lengths = [s[3] for s in sizes if s[2] & APART and s[3] > 0]
    best = None
    for path, some in index(name):
        there = [piece for piece in some if piece[1] == size]
        if there:
            fits = sum(any(piece[1] == length for piece in some) for length in lengths)
            if best is None or fits > best[0]:
                best = (fits, path, there[0][0])
    if best is None or best[0] < len(lengths):
        return None
    with open(best[1], "rb") as file:
        file.seek(best[2])
        return file.read(size)


def picture(package, thing, most=4096):
    """The largest size of it that can be read, as an image."""
    from PIL import Image
    values, sizes = levels(package, thing)
    form = str(values.get("Format", "PF_DXT1"))
    for wide, high, flags, size, where in sizes:
        if flags & UNUSED or max(wide, high) > most or size == 0:
            continue
        if flags & APART:
            raw = apart(str(values.get("TextureFileCacheName", "")), size, sizes)
            if raw is None:
                continue
        else:
            raw = package.data[where:where + size]
        if flags & LZO:
            raw = whole(raw)
        if form in PACKED:
            code, block = PACKED[form]
            length = max(1, (wide + 3) // 4) * max(1, (high + 3) // 4) * block
            head = struct.pack("<4s7I44x2I4s5I4I4x", b"DDS ", 124, 0x81007, high, wide, length, 0, 1, 32, 4, code, 0, 0, 0, 0, 0, 0x1000, 0, 0, 0)
            return Image.open(io.BytesIO(head + raw[:length])).convert("RGBA")
        if form == "PF_A8R8G8B8":
            return Image.frombytes("RGBA", (wide, high), raw[:4 * wide * high], "raw", "BGRA")
        if form == "PF_G8":
            return Image.frombytes("L", (wide, high), raw[:wide * high]).convert("RGBA")
        raise ValueError("a picture kept as " + form)
    raise ValueError("no size of it is there")


def names(job):
    path, words = job
    out = []
    try:
        package = Package(path)
        for thing in package.objects:
            if thing.kind == "Texture2D" and re.search(words, thing.name, re.I):
                values, sizes = levels(package, thing)
                out.append((thing.name.upper(), values.get("SizeX"), values.get("SizeY"), str(values.get("Format")), str(values.get("TextureFileCacheName")), [(s[0], hex(s[2])) for s in sizes[:3]], os.path.relpath(path, COOKED)))
    except Exception:
        pass
    return out


def main():
    if sys.argv[1] == "save":
        path = glob.glob(os.path.join(COOKED, "**", sys.argv[2]), recursive=True)[0]
        package = Package(path)
        picture(package, next(thing for thing in package.objects if thing.kind == "Texture2D" and thing.name.upper() == sys.argv[3].upper())).save(sys.argv[4])
        return
    folders = sys.argv[3:] or ["ENVIRONMENT", "MAPS", "FX", "STARTUP"]
    paths = [path for folder in folders for path in glob.glob(os.path.join(COOKED, folder, "**", "*.*"), recursive=True) if path.upper().endswith((".UPK", ".MAP")) and os.path.getsize(path) > 3000]
    seen = {}
    with concurrent.futures.ProcessPoolExecutor(5) as pool:
        for some in pool.map(names, [(path, sys.argv[2]) for path in paths], chunksize=30):
            for one in some:
                seen.setdefault(one[0], one)
    for one in sorted(seen.values(), key=lambda one: -(one[1] or 0) * (one[2] or 0)):
        print(*one)


if __name__ == "__main__":
    main()
