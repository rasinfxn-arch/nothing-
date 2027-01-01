"""Where houses stand in Metropolis, for the lit windows of the night (`rooms` in `effects.hlsl`): of every square of six meters
which house is there, how high its roof is and where its lowest floor begins. Made from `server/world/heights.json.gz`, so it holds nothing
of DCUO's own. Roads on pillars, bridges, trees and rocks are left out: nobody lives there.

    python3 tools/houses.py            writes rebirth/crates/ingame/assets/houses.bin

The file: wide, tall (in squares), x, y of its corner (in squares of three meters), 32 bits each, then along x first runs of (how many, house, roof, floor), a byte each.
House 0 is none. Roof: 2.5 m a step from 40 m below zero. Floor: 0.5 m a step from there."""
import gzip
import json
import pathlib
import struct
import sys

import numpy as np
from scipy import ndimage as nd

HERE = pathlib.Path(__file__).resolve().parent.parent / "rebirth"
NOTHING = -32768


def houses(city):
    high = np.array(city["high"], np.int32).reshape(-1, city["wide"])
    there = high != NOTHING
    high = np.where(there, high / 10, np.nan)
    low = nd.minimum_filter(np.where(there, high, 1e6), 21)
    low = np.where(low > 1e5, 0, low)
    # Some houses are only dots on the map, where their corners are: those are filled.
    full = nd.grey_closing(np.where(there, high, -40), size=(5, 5))
    tall = full - low > 9
    # What is narrow is a pillar, a tree or a railway.
    tall = nd.binary_opening(tall, np.ones((5, 5)))
    # Roads: as high as their neighbours for a long way, but thin for that.
    road = np.zeros_like(tall)
    for shift in (0, 1.5):
        level = np.floor((full + shift) / 3).astype(int)
        for one in range(1, 17):
            marks, _ = nd.label(tall & (level == one))
            for n, where in enumerate(nd.find_objects(marks), 1):
                if where is None:
                    continue
                size = [part.stop - part.start for part in where]
                if max(size) < 34:
                    continue
                part = marks[where] == n
                if nd.distance_transform_edt(np.pad(part, 1)).max() < 9 and (part.sum() < 0.45 * size[0] * size[1] or max(size) > 3.2 * min(size)):
                    road[where] |= part
    tall &= ~nd.binary_dilation(road, iterations=2)
    tall = nd.binary_opening(tall, np.ones((4, 4)))
    marks, many = nd.label(tall)
    # Trees have no flat roof, and a pillar of a bridge has water all around.
    flat = np.abs(full - nd.median_filter(full, 5)) < 0.7
    land = nd.binary_closing(there, np.ones((5, 5)))
    number, floor = np.zeros(many + 1, np.uint8), np.zeros(many + 1, np.uint8)
    for n, where in enumerate(nd.find_objects(marks), 1):
        part = marks[where] == n
        roof = np.percentile(full[where][part], 90)
        ground = np.percentile(low[where][part], 30)
        if part.sum() < 20 or roof - ground < 9 or not -30 < ground < 80:
            continue
        if roof - ground < 60 and flat[where][part].mean() < 0.58:
            continue
        wider = tuple(slice(max(side.start - 8, 0), side.stop + 8) for side in where)
        other = marks[wider] != n
        if part.sum() < 900 and land[wider][other].mean() < 0.55 and max(part.shape) < 60:
            continue
        number[n], floor[n] = 1 + (n * 97) % 255, round((max(ground, 0) + 40) * 2)
    house = number[marks]
    roof = np.where(house > 0, np.clip((nd.maximum_filter(full, 3) + 40) / 2.5, 0, 255), 0).astype(np.uint8)
    # Walls stand at the edge of it: one square more all around.
    grown = nd.grey_dilation(house, size=(3, 3))
    roofs, floors = nd.grey_dilation(roof, size=(3, 3)), nd.grey_dilation(floor[marks] * (house > 0), size=(3, 3))
    house, roof, floors = np.where(house > 0, house, grown), np.where(house > 0, roof, roofs), np.where(house > 0, floor[marks], floors)
    half = [x[: x.shape[0] // 2 * 2, : x.shape[1] // 2 * 2].reshape(x.shape[0] // 2, 2, x.shape[1] // 2, 2).max((1, 3)) for x in (house, roof, floors)]
    return np.stack(half, -1).astype(np.uint8)


def packed(of, x, y):
    flat = of.reshape(-1, 3)
    ends = np.flatnonzero((flat[1:] != flat[:-1]).any(1)) + 1
    out = bytearray(struct.pack("<IIii", of.shape[1], of.shape[0], x, y))
    for start, end in zip([0, *ends], [*ends, len(flat)]):
        while start < end:
            run = min(end - start, 255)
            out += bytes([run, *flat[start]])
            start += run
    return bytes(out)


def main():
    (city,) = [city for name, city in json.load(gzip.open(HERE / "server/world/heights.json.gz")).items() if name.startswith("METROPOLIS/")]
    of = houses(city)
    file = HERE / "crates/ingame/assets/houses.bin"
    file.write_bytes(packed(of, city["x"], city["y"]))
    print(file.name, of.shape, len(file.read_bytes()))
    if len(sys.argv) > 1:
        from PIL import Image
        Image.fromarray(of).save(sys.argv[1])


main()
