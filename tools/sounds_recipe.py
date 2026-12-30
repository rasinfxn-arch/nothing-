"""Where in DCUO's own banks the sounds of our fights are (tools/boss_sounds.py), so that a friend's launcher can take them out of the
DCUO on their computer (rebirth/launcher/src/extras.rs). The list only says which file, from where to where: nothing of DCUO is in it.

    python tools/sounds_recipe.py                 writes rebirth/launcher/assets/sounds.json.gz
"""
import glob
import gzip
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import banks  # noqa: E402
import boss_sounds  # noqa: E402


def places(data):
    """The pieces of `data` that `boss_sounds.frames` keeps, as (from, long), those side by side as one."""
    out, at = [], 0
    if data[:3] == b"ID3":
        at = 10 + (data[6] << 21 | data[7] << 14 | data[8] << 7 | data[9])
    while at + 4 <= len(data):
        version, layer = data[at + 1] >> 3 & 3, data[at + 1] >> 1 & 3
        rate, hertz, pad = data[at + 2] >> 4, data[at + 2] >> 2 & 3, data[at + 2] >> 1 & 1
        if data[at] != 0xFF or data[at + 1] & 0xE0 != 0xE0 or version not in boss_sounds.HERTZ or layer not in (1, 2) or rate in (0, 15) or hertz == 3 or (version, layer) not in boss_sounds.RATES:
            at += 1
            continue
        samples = 1152 if version == 3 or layer == 2 else 576
        size = min(samples // 8 * boss_sounds.RATES[(version, layer)][rate] * 1000 // boss_sounds.HERTZ[version][hertz] + pad, len(data) - at)
        if out and out[-1][0] + out[-1][1] == at:
            out[-1][1] += size
        else:
            out.append([at, size])
        at += size
    return out


def main():
    wanted = {**{track: "BOSS_" + boss_sounds.name_of(boss) for boss, track in boss_sounds.TRACKS.items()}, **{sound: "CITY_" + name.upper() for name, sound in boss_sounds.CITY.items()}}
    game = os.path.dirname(os.path.dirname(os.path.dirname(banks.FOLDER)))
    while not os.path.isdir(os.path.join(game, "UNREAL3")):
        game = os.path.dirname(game)
    found, total = {}, 0
    for path in banks.banks():
        for name, _, mode, _, _, at, long in banks.sounds(path):
            if name in wanted and wanted[name] not in found and mode & banks.MPEG:
                with open(path, "rb") as file:
                    file.seek(at)
                    data = file.read(long)
                pieces = places(data)
                whole = b"".join(data[a:a + n] for a, n in pieces)
                assert whole == boss_sounds.frames(data)[0], name
                # Each piece as how far it is from the end of the one before, and how long it is.
                steps, end = [], 0
                for a, n in pieces:
                    steps += [a - end, n]
                    end = a + n
                found[wanted[name]] = [os.path.relpath(path, game).replace("\\", "/"), at, len(whole), hashlib.sha256(whole).hexdigest(), steps]
                total += len(whole)
    missing = sorted(set(wanted.values()) - set(found))
    out = os.path.join(os.path.dirname(HERE), "rebirth", "launcher", "assets", "sounds.json.gz")
    with open(out, "wb") as file, gzip.GzipFile(filename="", mode="wb", fileobj=file, mtime=0) as packed:
        packed.write(json.dumps(found, separators=(",", ":"), sort_keys=True).encode())
    print("%d sounds, %d MB in DCUO's own files; the list is %d KB; not found: %s" % (len(found), total >> 20, os.path.getsize(out) >> 10, missing or "none"))


if __name__ == "__main__":
    main()
