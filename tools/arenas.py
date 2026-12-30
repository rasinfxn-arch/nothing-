"""Where a boss can live in Metropolis and Gotham (rebirth/crates/server/src/bosses.rs): places in the open, far from each other.

    python tools/arenas.py        writes rebirth/server/world/arenas.json (after tools/heights.py)

Nobody can fight in a hedge, and a giant needs room. So of all places as high as the city's benches nearby stand (tools/seats.py),
which is where people walk, the ones are taken around which the ground is flat and free the furthest.
"""
import collections
import gzip
import json
import math
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from heights import NOTHING, SQUARE, WORLD  # noqa: E402

CITIES = {"METROPOLIS/MMET101/MMET101": 40, "GOTHAM/MGOT101/MGOT101": 34}
# Meters around a fight that should be free, what still counts as flat, how much of it has to be, and how near a bench is.
ROOM, FLAT, SHARE, BENCH = 21.0, 0.5, 0.9, 45.0


def around(meters):
    reach = int(meters // SQUARE)
    return [(i, k) for i in range(-reach, reach + 1) for k in range(-reach, reach + 1) if math.hypot(i, k) * SQUARE <= meters]


def main():
    kept = json.load(gzip.open(os.path.join(WORLD, "seats.json.gz")))
    maps = json.load(gzip.open(os.path.join(WORLD, "heights.json.gz")))
    out = {}
    for city, many in CITIES.items():
        made = maps[city]
        high = np.array(made["high"], "f4").reshape(-1, made["wide"]) / 10
        high[high < -3000] = np.nan
        # Whether people are there: the height of a bench not far off.
        street = np.zeros(high.shape, bool)
        for x, y, _, _, _, _, ground in kept[city]:
            i, k, reach = math.floor(x / SQUARE) - made["x"], math.floor(y / SQUARE) - made["y"], int(BENCH // SQUARE)
            part = (slice(max(k - reach, 0), k + reach + 1), slice(max(i - reach, 0), i + reach + 1))
            street[part] |= np.abs(high[part] - ground) < 0.3
        near, wide = around(7.5), around(ROOM)
        flat = np.zeros(high.shape, "f4")
        for i, k in wide:
            flat += np.abs(np.roll(high, (k, i), (0, 1)) - high) < FLAT
        flat /= len(wide)
        for i, k in near:
            flat[~(np.abs(np.roll(high, (k, i), (0, 1)) - high) < FLAT)] = 0
        flat[~street] = 0
        edge = int(ROOM // SQUARE) + 1
        flat[:edge], flat[-edge:], flat[:, :edge], flat[:, -edge:] = 0, 0, 0, 0
        ks, js = np.nonzero(flat >= SHARE)
        places = np.stack([(js + made["x"] + 0.5) * SQUARE, (ks + made["y"] + 0.5) * SQUARE, high[ks, js], flat[ks, js]], 1)
        # The first is the one with the most room; every next one is as far as can be from those before it, and with as much room.
        chosen = [places[np.argmax(places[:, 3])]]
        apart = np.hypot(places[:, 0] - chosen[0][0], places[:, 1] - chosen[0][1])
        while len(chosen) < many:
            chosen.append(places[np.argmax(apart * (places[:, 3] - SHARE + 0.1))])
            apart = np.minimum(apart, np.hypot(places[:, 0] - chosen[-1][0], places[:, 1] - chosen[-1][1]))
        nearest = min(math.hypot(a[0] - b[0], a[1] - b[1]) for n, a in enumerate(chosen) for b in chosen[:n])
        out[city] = [[round(float(v), 2) for v in one[:3]] for one in chosen]
        print("%s: %d places with room; %d chosen, %.0f m apart, %.0f%% to %.0f%% free; heights %s" % (
            city, len(places), len(chosen), nearest, 100 * min(one[3] for one in chosen), 100 * max(one[3] for one in chosen), collections.Counter(round(float(one[2]), 1) for one in chosen).most_common(6)))
    with open(os.path.join(WORLD, "arenas.json"), "w", encoding="utf-8", newline="\n") as file:
        json.dump(out, file)


if __name__ == "__main__":
    main()
