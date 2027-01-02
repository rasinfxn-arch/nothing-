"""Where Brainiac's bottles stood the street is a crater, and below it is nothing. This finds all of them in the DCUO on this PC and writes
where a street of our own closes them: rebirth/server/world/craters.json, which tools/venues.py puts into venues.json.

    python tools/craters.py
"""
import glob
import json
import os
from concurrent.futures import ProcessPoolExecutor

import heights
import package

WORLD = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "rebirth", "server", "world")
CITIES = {"GOTHAM/MGOT101/MGOT101": ("GOTHAM", "MGOT101"), "METROPOLIS/MMET101/MMET101": ("METROPOLIS", "MMET101")}
# A corner closes a square beside where it stands, and a straight one the half before it, in meters. The crossing is a flat street already.
TILES = {"EBLDBRA0105_BOTTLEMINITILE_CORNER": (0, 0, 64, 64), "EBLDBRA0105_BOTTLEMINITILE_STRAIGHT": (0, -64, 64, 64)}


def one(path):
    out = []
    for name, m in heights.stands(path)[2]:
        if name in TILES:
            x0, y0, x1, y1 = TILES[name]
            ends = [(x * m[0] + y * m[4] + m[12] / 100, x * m[1] + y * m[5] + m[13] / 100) for x, y in ((x0, y0), (x1, y1))]
            (x0, x1), (y0, y1) = sorted(round(at[0]) for at in ends), sorted(round(at[1]) for at in ends)
            out += [(x, y) for x in range(x0, x1, 64) for y in range(y0, y1, 64)]
    return out


def main():
    out = {}
    with ProcessPoolExecutor(3) as pool:
        for city, (folder, name) in CITIES.items():
            paths = glob.glob(os.path.join(package.COOKED, "MAPS", folder, "**", name + "_*.MAP"), recursive=True)
            squares = {tuple(64 * round(part / 64) for part in at) for some in pool.map(one, paths, chunksize=8) for at in some}
            # Rows of them are one piece.
            pieces = []
            for x, y in sorted(squares, key=lambda at: (at[1], at[0])):
                if pieces and pieces[-1][1] == y and pieces[-1][2] == x:
                    pieces[-1][2] = x + 64
                else:
                    pieces.append([x, y, x + 64, y + 64])
            out[city] = pieces
            print(city, len(squares), "squares,", len(pieces), "pieces")
    with open(os.path.join(WORLD, "craters.json"), "w", encoding="utf-8", newline="\n") as file:
        file.write(json.dumps(out) + "\n")


if __name__ == "__main__":
    main()
