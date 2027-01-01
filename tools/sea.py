"""Where the sea of Metropolis and Gotham ends at a beach (rebirth/crates/server/src/sea.rs): heights.json.gz knows nothing of the ground
there, it only has what is built.

    python tools/sea.py        writes rebirth/server/world/beaches.json.gz

The sheet of the sea dips where land is. Of a picture with squares of twelve meters, the same as the server makes: every row of squares
in which it isn't as high as the water stands, [the number of the first one, how many].
"""
import gzip
import json
import os
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import heights  # noqa: E402
import seats  # noqa: E402
from package import Package  # noqa: E402

# Of each city: the file with the sheet, its name, and how high its waters stand (below the dam of Metropolis it is another one).
SEAS = {
    "METROPOLIS/MMET101/MMET101": ("METROPOLIS/MMET101/WATERPLANE/MMET101_WATERPLANE_001.MAP", "EPRPMET0208", (-29.3, -340.2)),
    "GOTHAM/MGOT101/MGOT101": ("GOTHAM/MGOT101/MGOT101.MAP", "EPRPGOT0214_WATERPLANE_MAIN", (-13.1,)),
}
# So many of heights.json.gz's squares are one of these, and so much lower the sheet may be.
POINT, LOWER = 4, 0.25


def points(data, at, end):
    """The points of a mesh: the first list in it of twelve bytes each, twice as long as it says."""
    while (at := data.find(b"\x0c\0\0\0", at, end - 16)) >= 0:
        size, count, again, total = struct.unpack_from("<4i", data, at)
        if size == again == 12 and count == total and 3 <= count < 60000 and at + 16 + 12 * count <= end:
            some = np.frombuffer(data, "<f4", 3 * count, at + 16)
            if np.isfinite(some).all() and np.abs(some).max() < 5e6:
                return some.reshape(-1, 3)
        at += 1
    return []


def sheet(file, name):
    """Its triangles, in meters. It stands turned no way, and as large as it is."""
    package = Package(os.path.join(seats.ROOT, *file.split("/")))
    seats.points = lambda package, thing: points(package.data, thing.at + 40, thing.at + thing.size)
    made = next(heights.faces(package, thing) for thing in package.objects if thing.kind == "StaticMesh" and thing.name.upper() == name)
    for thing in package.objects:
        if thing.kind != "DCWaterBorderActor":
            continue
        for skipped in range(80):
            try:
                values = package.tagged(thing.at + skipped, thing.at + thing.size)[0]
            except Exception:
                continue
            if "StaticMeshComponent" in values:
                break
        else:
            continue
        if seats.component(package, values["StaticMeshComponent"]).upper() == name:
            assert not {"Rotation", "DrawScale", "DrawScale3D"} & set(values)
            return (made[0] + np.array(struct.unpack_from("<3f", values["Location"][1])))[made[1]] / 100
    raise SystemExit("no sheet " + name)


def dips(city, triangles, waters):
    square = heights.SQUARE * POINT
    wide, tall = city["wide"] // POINT, len(city["high"]) // city["wide"] // POINT
    x = city["x"] * heights.SQUARE + (np.arange(wide) + 0.5) * square
    y = city["y"] * heights.SQUARE + (np.arange(tall) + 0.5) * square
    covered, level = np.zeros((tall, wide), bool), np.zeros((tall, wide), bool)
    for a, b, c in triangles:
        low, high = np.minimum(np.minimum(a, b), c), np.maximum(np.maximum(a, b), c)
        i, j = np.searchsorted(x, (low[0] - 1e-3, high[0] + 1e-3))
        k, m = np.searchsorted(y, (low[1] - 1e-3, high[1] + 1e-3))
        around = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if i == j or k == m or abs(around) < 1e-6:
            continue
        px, py = np.meshgrid(x[i:j], y[k:m])
        of_b = ((px - a[0]) * (c[1] - a[1]) - (py - a[1]) * (c[0] - a[0])) / around
        of_c = ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / around
        inside = (of_b >= -1e-4) & (of_c >= -1e-4) & (of_b + of_c <= 1 + 1e-4)
        height = a[2] + of_b * (b[2] - a[2]) + of_c * (c[2] - a[2])
        covered[k:m, i:j] |= inside
        level[k:m, i:j] |= inside & (np.min([np.abs(height - water) for water in waters], axis=0) < LOWER)
    return (covered & ~level).ravel()


def main():
    cities = json.load(gzip.open(os.path.join(heights.WORLD, "heights.json.gz")))
    out = {}
    for name, (file, mesh, waters) in SEAS.items():
        some = dips(cities[name], sheet(file, mesh), waters)
        edges = np.flatnonzero(np.diff(np.concatenate(([0], some.astype(int), [0]))))
        out[name] = [[int(at), int(end - at)] for at, end in edges.reshape(-1, 2)]
        print(name, some.sum(), "of", len(some), "squares in", len(out[name]), "rows")
    with gzip.GzipFile(os.path.join(heights.WORLD, "beaches.json.gz"), "wb", 6, mtime=0) as file:
        file.write(json.dumps(out, separators=(",", ":")).encode())
    print(os.path.getsize(os.path.join(heights.WORLD, "beaches.json.gz")), "bytes")


if __name__ == "__main__":
    main()
