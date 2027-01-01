"""DCUO's own cars for driving (rebirth/crates/ingame/src/scene.rs): made on the PC of whoever plays, out of the DCUO there. What comes out
is DCUO's and is never passed on.

    python tools/vehicles.py OUT.BIN

Of every car its triangles, each with the color its picture has there: [name 16 bytes, how many, [3 points in cm, 3 bytes color, 1 byte 0]].
"""
import glob
import os
import struct
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import heights
import textures
from package import COOKED, Package

CARS = [("car-bat", "0137"), ("car-sport", "0111"), ("car-police", "0102"), ("car-van", "0101"), ("bike", "0144"), ("car-suv", "0107"), ("car-pickup", "0106"), ("car-fire", "0141")]


def corners(package, thing, points):
    """Where on the picture each point is: right behind the points."""
    d = package.data
    at = d.find(points[:3].tobytes(), thing.at, thing.at + thing.size) + 12 * len(points)
    for skip in range(0, 64):
        sets, stride, many, full, again, count = struct.unpack_from("<6I", d, at + skip)
        if many == count == len(points) and stride == again and 12 <= stride <= 64 and 1 <= sets <= 4 and full in (0, 1):
            raw = np.frombuffer(d, "u1", stride * many, at + skip + 24).reshape(many, stride)
            first = stride - sets * (8 if full else 4)
            return raw[:, first:first + (8 if full else 4)].copy().view("<f4" if full else "<f2").astype("f4")
    return None


def main(out):
    places = {os.path.basename(path).upper(): path for path in glob.glob(os.path.join(COOKED, "VEHICLE", "**", "DVEHMEH*.UPK"), recursive=True)}
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with open(out, "wb") as file:
        for name, number in CARS:
            package = Package(places["DVEHMEH%s.UPK" % number])
            thing = next(one for one in package.objects if one.kind == "StaticMesh" and one.name.upper() == "VEHMEH" + number)
            points, faces = heights.faces(package, thing)
            uv = corners(package, thing, points)
            ink = np.full((len(faces), 3), 70, "u1")
            pictures = [one for one in package.objects if one.kind == "Texture2D" and one.name.upper().endswith(("_DIFFUSE", "_D"))]
            # The car's own, not that of what flies off it.
            pictures.sort(key=lambda one: (not one.name.upper().startswith("VEHTEX"), one.name))
            if uv is not None and pictures:
                image = np.asarray(textures.picture(package, pictures[0], 512).convert("RGB"))
                spots = uv[faces]
                some = [spots.mean(1)] + [0.6 * spots[:, n] + 0.4 * spots.mean(1) for n in range(3)]
                high, wide = image.shape[:2]
                ink = np.mean([image[(np.floor(at[:, 1] % 1 * high)).astype(int) % high, (np.floor(at[:, 0] % 1 * wide)).astype(int) % wide] for at in some], 0).astype("u1")
            low, top = points.min(0), points.max(0)
            points = points - np.array([(low[0] + top[0]) / 2, (low[1] + top[1]) / 2, low[2]], "f4")
            if np.ptp(points[:, 1]) > np.ptp(points[:, 0]):
                points = np.stack([points[:, 1], -points[:, 0], points[:, 2]], 1)
            # Their front is on the other side; and the big one with three wheels is for a giant.
            points = points * np.array([-1, -1, 1], "f4") * (0.45 if name == "bike" else 1)
            file.write(name.encode().ljust(16, b"\0") + struct.pack("<I", len(faces)))
            for face, color in zip(points[faces].astype("<f4"), ink):
                file.write(face.tobytes() + bytes(color) + b"\0")
            print("%-10s %5d triangles, %s, color %s" % (name, len(faces), "x".join("%.1f" % (part / 100) for part in np.ptp(points, 0)), ink.mean(0).astype(int)))


if __name__ == "__main__":
    main(sys.argv[1])
