"""Compiles the picture effects of the in-game layer (rebirth/crates/ingame/shaders/effects.hlsl).

    python tools/shaders.py

Every function that starts with "ps_" or "vs_" becomes a file of its own beside the source, which goes into ingame.dll. So
nothing has to be compiled on the player's computer. Uses the compiler every Windows 10 has.
"""
import ctypes
import os
import re
import struct
import sys
from concurrent.futures import ThreadPoolExecutor

FOLDER = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "rebirth", "crates", "ingame", "shaders")
OPTIMIZE_MOST = 1 << 15
# A card of today takes an effect of so many steps (D3D9's own limit). One that is longer is refused, and then there are no effects at all.
MOST = 4096


def steps(code):
    """How many steps a compiled effect has."""
    words, at, many = struct.unpack("<%dI" % (len(code) // 4), code), 1, 0
    while at < len(words) and words[at] != 0xFFFF:
        kind = words[at] & 0xFFFF
        if kind == 0xFFFE:
            at += 1 + (words[at] >> 16 & 0x7FFF)
            continue
        many += kind not in (31, 81, 48, 47)
        at += 1 + (words[at] >> 24 & 15)
    return many


def bytes_of(blob):
    """What an ID3DBlob holds."""
    table = ctypes.cast(blob, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p)))[0]
    pointer = ctypes.WINFUNCTYPE(ctypes.c_void_p, ctypes.c_void_p)(table[3])(blob)
    size = ctypes.WINFUNCTYPE(ctypes.c_size_t, ctypes.c_void_p)(table[4])(blob)
    return ctypes.string_at(pointer, size)


def compile_one(source, name):
    compiler = ctypes.WinDLL("d3dcompiler_47")
    code, said = ctypes.c_void_p(), ctypes.c_void_p()
    result = compiler.D3DCompile(source, ctypes.c_size_t(len(source)), b"effects.hlsl", None, None, name.encode(), name[:2].encode() + b"_3_0", OPTIMIZE_MOST, 0, ctypes.byref(code), ctypes.byref(said))
    words = bytes_of(said).decode("latin1").strip("\0\n") if said else ""
    if result < 0 or not code:
        return name, None, words
    return name, bytes_of(code), words


def main():
    source = open(os.path.join(FOLDER, "effects.hlsl"), "rb").read()
    names = re.findall(rb"^\w+ ((?:ps|vs)_\w+)\(", source, re.M)
    failed = False
    with ThreadPoolExecutor(8) as many:
        for name, code, words in many.map(lambda name: compile_one(source, name.decode()), names):
            if code is None:
                failed = True
                print(f"{name}: does not compile\n{words}")
                continue
            if steps(code) > MOST:
                failed = True
                print(f"{name}: too long for the card, {steps(code)} steps of {MOST}")
                continue
            with open(os.path.join(FOLDER, name + ".cso"), "wb") as file:
                file.write(code)
            print(f"{name}: {len(code)} bytes, {steps(code)} steps" + (f"\n{words}" if "error" in words else ""))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
