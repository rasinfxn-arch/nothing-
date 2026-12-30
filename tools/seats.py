"""Makes server/world/seats.json.gz: every chair, couch and bench on the maps of the installed game that somebody can sit on.

    python tools/seats.py [MAP ...]      all maps, or some (MPYR0235)

Only places are written: where a seat is, how high, which way one looks from it and how wide it is. What a chair looks like is
worked out from its points: the seat is the big flat part at sitting height, and the back is what stands up behind it.
"""
import collections
import concurrent.futures
import gzip
import json
import math
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import COOKED, Package  # noqa: E402

ROOT = os.path.join(COOKED, "MAPS")
WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
# The bench of the cities is only a number.
SITS = re.compile(r"^EPRPMET0110|CHAIR|BENCH|STOOL|COUCH|SOFA|_PEW|THRONE|RECLINER|SEATING")
# What only sounds like it, or is broken.
NOT = re.compile(r"WHEELCHAIR|WORKBENCH|WEIGHTBENCH|DAMAGED|BROKEN|TOADSTOOL|STAIR|ROOM|SIGN|SEATED|DESTROYED|DEBRIS|LOD|BLOCK|COLUMN|FRAME|ARCH|PLAQUE|LIP|STADIUM|COLISSEUM|FLOOR|PLANTER|TREE|BASE|BONEPILE|TYPEWRITER|TOPPER|BLUEPRINT")
COLLECTIONS = ("StaticMeshCollectionActor", "DCFadeStaticPropCollectorActor")
# Heights at which one sits, in centimeters, and how wide one person is.
LOW, HIGH, PERSON = 30, 88, 62


def points(package, thing):
    """The points of a mesh: a list of places, told by its two counts standing twice in front of it."""
    d, end = package.data, thing.at + thing.size
    at = thing.at + 40
    while at + 16 < end:
        at = d.find(b"\x0c\0\0\0", at, end - 16)
        if at < 0:
            return []
        wide, count, again, twice = struct.unpack_from("<4i", d, at)
        if wide == again == 12 and count == twice and 3 <= count < 60000 and at + 16 + 12 * count <= end:
            flat = struct.unpack_from("<%df" % (3 * count), d, at + 16)
            if all(math.isfinite(v) and abs(v) < 20000 for v in flat[:300]):
                return [flat[n:n + 3] for n in range(0, len(flat), 3)]
        at += 1
    return []


def shape(places):
    """What one sits on, in the mesh's own space: ((x, y, z of the seat's middle), which way one looks, half its width, whether it has a
    back, how high the ground is). None: not something to sit on."""
    if len(places) < 8:
        return None
    floor = min(p[2] for p in places)
    lay = collections.Counter(round((p[2] - floor) / 3) for p in places if LOW <= p[2] - floor <= HIGH)
    if not lay:
        return None
    best = None
    for step, many in lay.items():
        some = [p for p in places if abs((p[2] - floor) - 3 * step) <= 3.5]
        xs, ys = [p[0] for p in some], [p[1] for p in some]
        wide, deep = max(xs) - min(xs), max(ys) - min(ys)
        if min(wide, deep) < 28:
            continue
        # The lowest big layer: arms and backs are higher, legs are thin.
        worth = min(wide, 90) * min(deep, 90) * min(many, 12) / (1 + 0.02 * max(0, 3 * step - 50))
        if best is None or worth > best[0]:
            best = (worth, 3 * step + floor, xs, ys)
    if best is None:
        return None
    _, height, xs, ys = best
    top = max((p[2] for p in places if abs(p[2] - height) <= 4), default=height)
    x, y = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
    wide, deep = max(xs) - min(xs), max(ys) - min(ys)
    # The back: points well above the seat, and on which side of it they are.
    behind = [p for p in places if p[2] > height + 18]
    has_back = len(behind) >= 3
    if len(behind) >= 3:
        bx, by = sum(p[0] for p in behind) / len(behind) - x, sum(p[1] for p in behind) / len(behind) - y
        # Arms on both sides even out; what is left points to the back.
        if abs(bx) / max(wide, 1) > abs(by) / max(deep, 1):
            looks, across = (-math.copysign(1, bx), 0), deep
        else:
            looks, across = (0, -math.copysign(1, by)), wide
        if math.hypot(bx, by) < 3:
            # Only arms at both ends.
            has_back = False
            looks, across = ((0, 1), wide) if wide >= deep else ((1, 0), deep)
    else:
        # Without a back one looks away from the long side, whichever way.
        looks, across = ((0, 1), wide) if wide >= deep else ((1, 0), deep)
    if across > 1200 or min(wide, deep) > 260:
        return None
    return (x, y, top), looks, max(0.0, across / 2 - PERSON / 2), has_back, floor


def meshes(package):
    return {number: thing.name for number, thing in enumerate(package.objects, 1) if thing.kind == "StaticMesh"}


def component(package, thing):
    """The mesh a component shows, by name."""
    d = package.data
    for skip in (8, 4, 12):
        try:
            at, end = thing.at + skip, thing.at + thing.size
            while at + 24 <= end:
                index, number = struct.unpack_from("<2i", d, at)
                name = package.names[index].upper() if 0 <= index < len(package.names) else ""
                if name in ("", "NONE"):
                    break
                kind, _, size, _ = struct.unpack_from("<4i", d, at + 8)
                word = package.names[kind].upper()
                body = at + 24 + (8 if word in ("STRUCTPROPERTY", "BYTEPROPERTY") else 0)
                if name == "STATICMESH" and word == "OBJECTPROPERTY":
                    value = struct.unpack_from("<i", d, body)[0]
                    return package.objects[value - 1].name if value > 0 else package.imports[-value - 1][0] if value < 0 else ""
                at = body + (4 if word == "BOOLPROPERTY" else size)
        except (IndexError, struct.error):
            continue
    return ""


def one(path):
    """What stands in a file: (the map it is of, [(mesh, the matrix it is put there with)], {mesh: its shape})."""
    parts = os.path.relpath(path, ROOT).upper().replace("\\", "/").split("/")
    whole = "/".join([parts[0], parts[1], parts[1]]) if len(parts) > 2 else ""
    try:
        package = Package(path)
    except Exception:
        return whole, [], {}, 0
    said = [name.upper() for name in package.names]
    if not any(SITS.search(name) and not NOT.search(name) for name in said):
        return whole, [], {}, sum(thing.kind == "DCDoorPhysicsObject" for thing in package.objects)
    fits = lambda name: SITS.search(name.upper()) and not NOT.search(name.upper())  # noqa: E731
    stands, shapes = [], {}
    for thing in package.objects:
        if thing.kind == "StaticMesh" and fits(thing.name):
            made = shape(points(package, thing))
            if made:
                shapes[thing.name.upper()] = made
        elif thing.kind in COLLECTIONS:
            values, end = package.tagged(thing.at + 4, thing.at + thing.size)
            if "StaticMeshComponents" not in values:
                continue
            count, at, _ = values["StaticMeshComponents"]
            if thing.at + thing.size - end < 64 * count:
                continue
            for n, number in enumerate(struct.unpack_from("<%di" % count, package.data, at)):
                if number > 0:
                    name = component(package, package.objects[number - 1])
                    if name and fits(name):
                        stands.append((name.upper(), struct.unpack_from("<16f", package.data, end + 64 * n)))
    return whole, stands, shapes, sum(thing.kind == "DCDoorPhysicsObject" for thing in package.objects)


def put(made, matrix):
    """A seat in the world: [x, y, height in meters, the way one looks in degrees, half its width, whether it has a back, and
    how high the ground is there]."""
    (x, y, z), (lx, ly), half, back, floor = made
    m = matrix
    place = lambda a, b, c: [a * m[k] + b * m[4 + k] + c * m[8 + k] + m[12 + k] for k in range(3)]  # noqa: E731
    at, ahead = place(x, y, z), [lx * m[k] + ly * m[4 + k] for k in range(3)]
    upright, size = m[10] / (math.sqrt(m[8] ** 2 + m[9] ** 2 + m[10] ** 2) or 1), math.hypot(ahead[0], ahead[1])
    if upright < 0.9 or not 0.6 < size < 2 or not all(math.isfinite(v) and abs(v) < 5e6 for v in at):
        # It lies on its side, or is far too big or small to sit on.
        return None
    return [round(at[0] / 100, 2), round(at[1] / 100, 2), round(at[2] / 100, 2), round(math.degrees(math.atan2(ahead[1], ahead[0]))), round(half * size / 100, 2), int(back), round(place(x, y, floor)[2] / 100, 2)]


def main():
    wanted = [word.upper() for word in sys.argv[1:]]
    paths = [os.path.join(base, name) for base, _, names in os.walk(ROOT) for name in names if name.upper().endswith((".MAP", ".UPK")) and not re.search("AUDIO|BAKEDLIGHT", name.upper())]
    if wanted:
        paths = [path for path in paths if any("\\%s\\" % word in path.upper() for word in wanted)]
    shapes, stands, doors = {}, collections.defaultdict(list), collections.Counter()
    with concurrent.futures.ProcessPoolExecutor(5) as pool:
        for whole, some, made, many in pool.map(one, paths, chunksize=24):
            stands[whole] += some
            doors[whole] += many
            for name, value in made.items():
                shapes.setdefault(name, value)
    out, lost = {}, collections.Counter()
    for whole, some in stands.items():
        seats = set()
        for name, matrix in some:
            if name not in shapes:
                lost[name] += 1
                continue
            seat = put(shapes[name], matrix)
            if seat:
                seats.add(tuple(seat))
        if seats:
            out[whole] = sorted(seats)
    print("%d files, %d maps with %d seats of %d kinds; %d doors on %d maps" % (len(paths), len(out), sum(map(len, out.values())), len(shapes), sum(doors.values()), sum(many > 0 for many in doors.values())))
    print("not known what they look like:", lost.most_common(8))
    print("most:", [(whole.split("/")[-1], len(seats)) for whole, seats in sorted(out.items(), key=lambda pair: -len(pair[1]))[:14]])
    if wanted:
        for name, (at, looks, half, back, _) in sorted(shapes.items()):
            print("  %-40s seat %3.0f high, looks %s, %3.0f wide, back %s" % (name, at[2], looks, 2 * half + PERSON, back))
        return out
    with gzip.GzipFile(os.path.join(WORLD, "seats.json.gz"), "wb", mtime=0) as file:
        file.write(json.dumps(out, separators=(",", ":")).encode())
    return out


if __name__ == "__main__":
    main()
