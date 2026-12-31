"""Makes rebirth/server/world/lamps.json: where the street lamps and the spotlights of Metropolis stand, for the light they give at night.

    python tools/lamps.py

Only places are written, in meters: [x, y, height of the light, which kind]. 0 is a lamp over a street, 1 a spotlight at the foot of
a building. (In Gotham their light is painted onto the city, and there it goes away by day.)
"""
import collections
import concurrent.futures
import json
import math
import os
import re
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
import seats  # noqa: E402
from package import Package  # noqa: E402

# The lamps of the main city have numbers for names. The last two are posts with a lantern on top.
KINDS = {"EPRPMET0113": 0, "EPRPMET0113_FREEWAY": 0, "EPRPMET0113_WBANNER": 0, "EPRPMET0284": 0, "EPRPGOT0128": 0,
         "EPRPMET0347_STREETLIGHT_WBANNER": 0, "EPRPMET0351_STREETLIGHT": 0, "EPRPMET0235_SPOTLIGHT": 1, "EPRPMET0235_SPOTLIGHTSMALL": 1}


def head(places, kind):
    """Where the light is on a mesh: at the end of a street lamp's arm, or on top of a spotlight."""
    top = max(p[2] for p in places)
    if kind == 0:
        reach = min(p[0] for p in places)
        some = [p for p in places if p[0] < reach + 110 and p[2] > top - 260]
    else:
        some = [p for p in places if p[2] > top - 60]
    return [sum(p[n] for p in some) / len(some) for n in range(3)]


def once(lamps):
    """Every lamp once: the maps have most of them two or three times, for near and for far."""
    out, taken = [], collections.defaultdict(list)
    for lamp in sorted(set(lamps)):
        cell = [int(v // 2) for v in lamp[:3]]
        near = [other for a in (-1, 0, 1) for b in (-1, 0, 1) for c in (-1, 0, 1) for other in taken[(cell[0] + a, cell[1] + b, cell[2] + c)]]
        if all(math.dist(lamp[:3], other[:3]) > 1.8 for other in near):
            taken[tuple(cell)].append(lamp)
            out.append(lamp)
    return out


def one(path):
    parts = os.path.relpath(path, seats.ROOT).upper().replace("\\", "/").split("/")
    whole = "/".join([parts[0], parts[1], parts[1]]) if len(parts) > 2 else ""
    try:
        package = Package(path)
    except Exception:
        return whole, [], {}
    if not any(name.upper() in KINDS for name in package.names):
        return whole, [], {}
    stands, heads = [], {}
    for thing in package.objects:
        name = thing.name.upper()
        if thing.kind == "StaticMesh" and name in KINDS:
            places = seats.points(package, thing)
            if places:
                heads[name] = head(places, KINDS[name])
        elif thing.kind in seats.COLLECTIONS:
            values, end = package.tagged(thing.at + 4, thing.at + thing.size)
            if "StaticMeshComponents" not in values:
                continue
            count, at, _ = values["StaticMeshComponents"]
            if thing.at + thing.size - end < 64 * count:
                continue
            for n, number in enumerate(struct.unpack_from("<%di" % count, package.data, at)):
                if number > 0:
                    name = seats.component(package, package.objects[number - 1]).upper()
                    if name in KINDS:
                        stands.append((name, struct.unpack_from("<16f", package.data, end + 64 * n)))
    return whole, stands, heads


def main():
    paths = [os.path.join(base, name) for base, _, names in os.walk(os.path.join(seats.ROOT, "METROPOLIS")) for name in names if name.upper().endswith((".MAP", ".UPK")) and not re.search("AUDIO|BAKEDLIGHT", name.upper())]
    heads, stands = {}, collections.defaultdict(list)
    with concurrent.futures.ProcessPoolExecutor(5) as pool:
        for whole, some, made in pool.map(one, paths, chunksize=24):
            stands[whole] += some
            for name, at in made.items():
                heads.setdefault(name, at)
    print({name: [round(v) for v in at] for name, at in heads.items()})
    out = {}
    for whole, some in sorted(stands.items()):
        lamps = []
        for name, m in some:
            if name in heads:
                x, y, z = heads[name]
                lamps.append(tuple(round((x * m[k] + y * m[4 + k] + z * m[8 + k] + m[12 + k]) / 100, 1) for k in range(3)) + (KINDS[name],))
        lamps = once(lamps)
        if lamps:
            out[whole] = sorted(map(list, lamps))
            print(whole, "street", sum(lamp[3] == 0 for lamp in lamps), "spot", sum(lamp[3] == 1 for lamp in lamps))
    with open(os.path.join(seats.WORLD, "lamps.json"), "w", newline="\n") as file:
        file.write("{\n" + ",\n".join(' "%s": %s' % (whole, json.dumps(lamps, separators=(",", ":"))) for whole, lamps in out.items()) + "\n}\n")


if __name__ == "__main__":
    main()
