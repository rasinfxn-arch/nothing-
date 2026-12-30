"""How high everything in Metropolis and Gotham is (rebirth/crates/server/src/heights.rs): for whoever is thrown across the city.

    python tools/heights.py        writes rebirth/server/world/heights.json.gz

A map of squares of three meters, each with the height of the highest thing in it: worked out from the triangles of everything that
stands there. Where only water is, or nothing, there is no height: nobody can come down there.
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

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import seats  # noqa: E402
from package import Package  # noqa: E402

CITIES = ("METROPOLIS/MMET101", "GOTHAM/MGOT101")
WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
# Meters a square is wide, and what stands for "nothing", in tenths of a meter.
SQUARE, NOTHING = 3.0, -32768
# So many meters around the places where the benches are.
AROUND = 150
# What nobody can bump into, and what is no ground.
AIR = re.compile(r"SKY|CLOUD|FOG|MIST|BEAM|GLOW|HALO|LIGHTRAY|GODRAY|SMOKE|SHADOW|BUILDINGCASTER|^FX")
WATER = re.compile(r"WATER|OCEAN|RIVER|HARBOR_SURF")


def faces(package, thing):
    """(the points of a mesh, its triangles)."""
    points = np.array(seats.points(package, thing), "<f4")
    if not len(points):
        return None
    d, end = package.data, thing.at + thing.size
    # Right behind the points comes what else is known of them, then the triangles: looked for from the first place they can be.
    at = d.find(points[:3].tobytes(), thing.at, end) + 12 * len(points)
    while True:
        at = d.find(b"\x02\0\0\0", at, end - 8)
        if at < 0:
            return None
        count = struct.unpack_from("<i", d, at + 4)[0]
        if count >= 3 and count % 3 == 0 and at + 8 + 2 * count <= end:
            some = np.frombuffer(d, "<u2", count, at + 8)
            if some.max() == len(points) - 1:
                return points, some.reshape(-1, 3)
        at += 1


def stands(path):
    """(the file, the meshes in it, [(mesh, the matrix it is put there with)])."""
    try:
        package = Package(path)
    except Exception:
        return path, [], []
    out = []
    for thing in package.objects:
        if thing.kind not in seats.COLLECTIONS:
            continue
        values, end = package.tagged(thing.at + 4, thing.at + thing.size)
        if "StaticMeshComponents" not in values:
            continue
        count, at, _ = values["StaticMeshComponents"]
        if thing.at + thing.size - end < 64 * count:
            continue
        for n, number in enumerate(struct.unpack_from("<%di" % count, package.data, at)):
            matrix = struct.unpack_from("<16f", package.data, end + 64 * n)
            if number > 0 and all(math.isfinite(v) and abs(v) < 5e6 for v in matrix):
                name = seats.component(package, package.objects[number - 1]).upper()
                # What ends in _P is only a plain block in the place of something.
                if name and not name.endswith("_P") and not AIR.search(name):
                    out.append((name, matrix))
    return path, [thing.name.upper() for thing in package.objects if thing.kind == "StaticMesh"], out


def squares(job):
    """Every square some meshes of a file reach, with how high: [(whether it is water, x, y, height)], and what has no triangles."""
    path, wanted = job
    package, out, lost = Package(path), [], []
    for thing in package.objects:
        places = wanted.get(thing.name.upper()) if thing.kind == "StaticMesh" else None
        if not places:
            continue
        made = faces(package, thing)
        if made is None:
            lost.append(thing.name)
            continue
        points, triangles = made
        for matrix in places:
            m = np.array(matrix, "f8").reshape(4, 4)
            world = (points @ m[:3, :3] + m[3, :3]) / 100
            corners = world[triangles]
            size = np.ptp(world, axis=0)
            if size[0] > 2500 or size[1] > 2500:
                lost.append("huge " + thing.name)
                continue
            longest = np.max(np.linalg.norm(corners - np.roll(corners, 1, axis=1), axis=2), axis=1)
            steps = np.clip(np.ceil(longest / 1.4), 1, 1200).astype(int)
            found = []
            for many in np.unique(steps):
                some = corners[steps == many]
                a, b = np.meshgrid(np.arange(many + 1), np.arange(many + 1))
                inside = a + b <= many
                a, b = a[inside] / many, b[inside] / many
                share = np.stack([1 - a - b, a, b], 1)
                for part in np.array_split(some, max(1, len(some) * len(share) // 2000000)):
                    dots = np.einsum("sk,tkc->tsc", share, part).reshape(-1, 3)
                    found.append(dots)
            dots = np.concatenate(found)
            x, y = np.floor(dots[:, 0] / SQUARE).astype(np.int64), np.floor(dots[:, 1] / SQUARE).astype(np.int64)
            order = np.lexsort((-dots[:, 2], y, x))
            x, y, z = x[order], y[order], dots[order, 2]
            first = np.ones(len(x), bool)
            first[1:] = (x[1:] != x[:-1]) | (y[1:] != y[:-1])
            out.append((bool(WATER.search(thing.name.upper())), x[first].astype(np.int32), y[first].astype(np.int32), z[first].astype(np.float32)))
    return out, lost


def gather(name, pool):
    """({file: {mesh of it: the matrices it stands with}}, what is in none of the files)."""
    folder = os.path.join(seats.ROOT, *name.split("/"))
    paths = [os.path.join(base, file) for base, _, names in os.walk(folder) for file in names if file.upper().endswith((".MAP", ".UPK"))]
    own, owner, all_of_them = {}, {}, []
    for path, meshes, some in pool.map(stands, paths, chunksize=16):
        own[path] = set(meshes)
        for mesh in meshes:
            owner.setdefault(mesh, path)
        all_of_them.append((path, some))
    jobs, nowhere = collections.defaultdict(lambda: collections.defaultdict(set)), collections.Counter()
    for path, some in all_of_them:
        for mesh, matrix in some:
            # Many files have a mesh of the same name, and not all of those look the same.
            where = path if mesh in own[path] else owner.get(mesh)
            if where is None:
                nowhere[mesh] += 1
            else:
                jobs[where][mesh].add(matrix)
    return {path: {mesh: sorted(some) for mesh, some in wanted.items()} for path, wanted in jobs.items()}, nowhere


def city(name):
    with concurrent.futures.ProcessPoolExecutor(5) as pool:
        jobs, nowhere = gather(name, pool)
        found, lost = [], collections.Counter()
        for some, without in pool.map(squares, jobs.items(), chunksize=4):
            found += some
            lost.update(without)
    land = [one for one in found if not one[0]]
    # The city, without what only stands around it to be looked at.
    fights = json.load(gzip.open(os.path.join(WORLD, "seats.json.gz")))[name + "/" + name.split("/")[1]]
    (x0, x1), (y0, y1) = [(math.floor((min(at[k] for at in fights) - AROUND) / SQUARE), math.floor((max(at[k] for at in fights) + AROUND) / SQUARE)) for k in (0, 1)]
    wide, long = x1 - x0 + 1, y1 - y0 + 1
    top, wet = np.full((long, wide), -1e9, "f4"), np.full((long, wide), -1e9, "f4")
    for water, x, y, z in found:
        inside = (x >= x0) & (x <= x1) & (y >= y0) & (y <= y1)
        np.maximum.at(wet if water else top, (y[inside] - y0, x[inside] - x0), z[inside])
    top[wet > top] = -1e9
    out = np.where(top < -3000, NOTHING, np.clip(np.round(top * 10), -32000, 32000)).astype(np.int16)
    print("%s: %d things of %d kinds, %d not in its files %s, without a shape %s; %d x %d squares, %.0f%% with something, water on %d" % (
        name, sum(len(some) for wanted in jobs.values() for some in wanted.values()), len({mesh for wanted in jobs.values() for mesh in wanted}), len(nowhere), nowhere.most_common(4), lost.most_common(5), wide, long, 100 * np.mean(out != NOTHING), np.sum(wet > -1e8)))
    return {"x": x0, "y": y0, "wide": wide, "high": out}


def check(name, made):
    """The benches of the city know how high the ground is where they stand."""
    kept = json.load(gzip.open(os.path.join(WORLD, "seats.json.gz")))[name + "/" + name.split("/")[1]]
    off = []
    for x, y, _, _, _, _, ground in kept:
        i, k = math.floor(x / SQUARE) - made["x"], math.floor(y / SQUARE) - made["y"]
        near = made["high"][max(k - 2, 0):k + 3, max(i - 2, 0):i + 3]
        near = near[near != NOTHING]
        if len(near):
            off.append(float(near.min()) / 10 - ground)
    off = np.array(off)
    print("  %d seats, %d with something there; the lowest around them is within half a meter of the ground for %.0f%%, middle %.2f" % (len(kept), len(off), 100 * np.mean(np.abs(off) < 0.5), np.median(off)))


def main():
    out = {}
    for name in CITIES:
        made = city(name)
        check(name, made)
        out[name + "/" + name.split("/")[1]] = {**made, "high": made["high"].ravel().tolist()}
    with gzip.GzipFile(os.path.join(WORLD, "heights.json.gz"), "wb", 6, mtime=0) as file:
        file.write(json.dumps(out, separators=(",", ":")).encode())
    print(os.path.getsize(os.path.join(WORLD, "heights.json.gz")) // 1000, "KB")


if __name__ == "__main__":
    main()
