"""The buildings one can go into (rebirth/crates/server/src/props.rs, ingame/src/scene.rs): where their doors are and where the rooms behind them.

    python tools/venues.py        writes rebirth/server/world/venues.json

DCUO's houses are solid: behind a door is nothing. So the elevator goes up to a room on the building's own flat roof, which our layer builds there
(`built.rs`); with a real floor under it. Where door and roof are is worked out from heights.json.gz, from where each building stands. The suburb
is land of our own in the sea, with houses one walks into. It goes into heights.json.gz too: after tools/heights.py this has to run again.
"""
import gzip
import json
import math
import os

WORLD = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "rebirth", "server", "world")
SQUARE, NOTHING = 3.0, -32768
# Squares a room needs, and how high a building has to be to have one on top.
ROOM, LOW = 5, 8.0

# City, what it is called, the room in it, and about where it stands.
CITY = [
    ("GOTHAM/MGOT101/MGOT101", [
        ("Wayne Tower", "office", 256, -107), ("Gotham City Police", "police", -1152, 1592), ("Gotham Courthouse", "office", -676, 1828), ("Gotham Theater", "club", 127, 536),
        ("Ace Chemicals", "lab", 1561, 105), ("Gotham Library", "library", 349, 46), ("Night Club", "club", 609, 1092), ("Gotham Bank", "bank", -871, 1604), ("Gotham Market", "grocery", 665, 1105),
        ("Gotham Cafe", "diner", 622, 431), ("Crime Alley Hideout", "base", 827, 618), ("Gotham Repairs", "garage", 1697, 200)]),
    ("METROPOLIS/MMET101/MMET101", [
        ("LexCorp", "office", 256, 2304), ("Metropolis Police", "police", -1728, -435), ("Metropolis Bank", "bank", 466, -1749), ("Metropolis Library", "library", -2195, 1326),
        ("Downtown Market", "grocery", 992, 937), ("Corner Cafe", "diner", 211, -2087), ("Storefront", "clothes", 1025, 642), ("Metropolis Club", "club", -607, 2324),
        ("Hero Headquarters", "base", 131, -192), ("S.T.A.R. Laboratory", "lab", 1152, 768), ("Metropolis Hospital", "hospital", -60, -64), ("Metropolis Repairs", "garage", -2053, -763)]),
]
# The suburb: land of our own in the sea east of Metropolis (ingame/src/land.rs holds whoever walks there), a road from the city to it, and at every
# bridge a sign that takes one there. Meters. Its streets, from west to east and from south to north:
METROPOLIS = "METROPOLIS/MMET101/MMET101"
LAND, ROAD = (1605, -1835, 2055, -1385), (1219, -1408, 1606, -1392)
ACROSS, ALONG = (-1400, -1530, -1660, -1790), (1640, 1830, 2020)
HIGH, FEET, SEA = 0.3, 0.04, -32.0
LOTS = (25, 60, 95, 130, 165)
# On Main Street, north and south of it, west of the middle. What is south and east of the middle is the park.
SHOPS = {(-1660, 1): [("Suburb Groceries", "shop-grocery"), ("Suburb Diner", "shop-diner"), ("Fix-It Repair Shop", "shop-garage"), ("Suburb Clothes", "shop-clothes"), ("Suburb Offices", "shop-office")],
         (-1660, -1): [("Neighborhood Clinic", "shop-clinic"), None, ("Suburb Headquarters", "shop-base")]}
# The bridges: about where each meets the city.
BRIDGES = [(1211, -1411), (1170, 1222), (-330, 1470), (-330, -60), (-1450, -62), (-1600, 590)]
SIGN = "=c 0 8b9096 0 -190 0 9 470;c 0 8b9096 0 190 0 9 470;-b 0 1c6b3a 0 0 300 10 430 170;-b 1 f4f4f4 6 0 455 2 400 7;-b 1 f4f4f4 6 0 306 2 400 7;-b 1 f4f4f4 6 -40 400 2 230 26;-b 1 f4f4f4 6 -40 345 2 170 20;-b 1 f4f4f4 6 135 345 2 20 80;-w 1 f4f4f4 6 135 425 2 70 28;-b 1 f4f4f4 -6 0 455 2 400 7;-b 1 f4f4f4 -6 0 306 2 400 7;-b 1 f4f4f4 -6 40 400 2 230 26;-b 1 f4f4f4 -6 40 345 2 170 20;-b 1 f4f4f4 -6 -135 345 2 20 80;-w 1 f4f4f4 -6 -135 425 2 70 28;-c 10 50e0ff 330 0 3 110 3"


def suburb(city):
    """All of it, and it goes into the heights too, so the server knows that there is ground."""
    out, high, wide = [], city["high"], city["wide"]
    middle = (LAND[0] + LAND[2]) / 2, (LAND[1] + LAND[3]) / 2

    def puts(kind, x, y, way=0, name="", z=HIGH, **more):
        out.append({"name": name, "kind": kind, "at": [round(x, 2), round(y, 2), round(z, 2), way], **more})

    def fills(x0, y0, x1, y1, to):
        for k in range(int(y0 // SQUARE) - city["y"], int(y1 // SQUARE) - city["y"]):
            for i in range(int(x0 // SQUARE) - city["x"], int(x1 // SQUARE) - city["x"]):
                if to != 3 or high[k * wide + i] < 3:
                    high[k * wide + i] = to

    fills(LAND[0] - 9, LAND[1] - 9, LAND[2] + 9, LAND[3] + 9, NOTHING)
    fills(*LAND, 3)
    fills(ROAD[0] + 6, ROAD[1], ROAD[2], ROAD[3], 3)
    pieces = []

    def piece(what, ink, x0, y0, x1, y1, top, low=None):
        """A flat thing from there to there; its top and its bottom in cm over the land."""
        low = top - 20 if low is None else low
        pieces.append("-b %d %s %g %g %g %g %g %g" % (what, ink, ((x0 + x1) / 2 - middle[0]) * 100, ((y0 + y1) / 2 - middle[1]) * 100, low, (x1 - x0) * 100, (y1 - y0) * 100, top - low))

    piece(7, "46562f", *LAND, 0)
    piece(1, "8f9296", LAND[0] - 2, LAND[1] - 2, LAND[2] + 2, LAND[3] + 2, -6, SEA * 100)
    piece(1, "a8a6a0", *ROAD, 0)
    piece(1, "8f9296", ROAD[0] + 30, ROAD[1] - 1, ROAD[2] - 1, ROAD[3] + 1, -6, -260)
    for x in range(ROAD[0] + 60, ROAD[2] - 20, 55):
        piece(1, "8f9296", x - 3, ROAD[1] + 2, x + 3, ROAD[3] - 2, -200, SEA * 100)
    # Streets, and walks beside them that stop where another street comes.
    cuts = [LAND[0]] + [end for x in ALONG for end in (x - 5, x + 5)] + [LAND[2]]
    for y in ACROSS:
        west = ROAD[0] if y == ACROSS[0] else LAND[0] + 2
        piece(8, "3c3e42", west, y - 5, LAND[2] - 2, y + 5, 5)
        for x in range(int(west) + 6, LAND[2] - 6, 12):
            if all(abs(x - other) > 9 for other in ALONG):
                piece(1, "e0c040", x - 1.5, y - 0.08, x + 1.5, y + 0.08, 6)
        for side in (1, -1):
            for a, b in zip(cuts[::2], cuts[1::2]):
                piece(1, "a8a6a0", a, *sorted((y + side * 5, y + side * 7.6)), b, 8) if False else pieces.append("-b 1 a8a6a0 %g %g -12 %g 260 20" % (((a + b) / 2 - middle[0]) * 100, (y + side * 6.3 - middle[1]) * 100, (b - a) * 100))
    for x in ALONG:
        piece(8, "3c3e42", x - 5, LAND[1] + 2, x + 5, ACROSS[0], 4.5)
        for y in range(LAND[1] + 8, ACROSS[0] - 6, 12):
            if all(abs(y - other) > 9 for other in ACROSS):
                piece(1, "e0c040", x - 0.08, y - 1.5, x + 0.08, y + 1.5, 5.5)
    # A wall around it, so nobody drives into the sea.
    wall = lambda long: "=b 1 b9b7b0 0 0 0 %d 40 75;-b 1 d4d2cc 0 0 75 %d 54 9" % (long * 100, long * 100)
    for x0, x1, y in ((LAND[0], LAND[2], LAND[1]), (LAND[0], LAND[2], LAND[3]), (ROAD[0] + 62, ROAD[2], ROAD[1]), (ROAD[0] + 62, ROAD[2], ROAD[3])):
        many = round((x1 - x0) / 40)
        for n in range(many):
            puts(wall((x1 - x0) / many), x0 + (n + 0.5) * (x1 - x0) / many, y)
    for x, y0, y1 in ((LAND[2], LAND[1], LAND[3]), (LAND[0], LAND[1], ROAD[1])):
        many = round((y1 - y0) / 40)
        for n in range(many):
            puts(wall((y1 - y0) / many), x, y0 + (n + 0.5) * (y1 - y0) / many, 90)
    # Houses and shops, each with a way to its door.
    number = 0
    for y in ACROSS:
        for side in (1, -1):
            if y == ACROSS[0] and side == 1:
                continue
            for block, west in enumerate(ALONG[:2]):
                if block == 1 and (y, side) in ((-1660, -1), (-1790, 1)):
                    continue
                shops = SHOPS.get((y, side), []) if block == 0 else []
                for n, lot in enumerate(LOTS):
                    shop = shops[n] if n < len(shops) else None
                    if shops and not shop and side == 1:
                        continue
                    number += 1
                    x, away, way = west + lot, (22 if shop else 24), -90 if side == 1 else 90
                    kind = shop[1] if shop else ("house-a", "house-b", "house-c")[(number * 7 + n) % 3]
                    puts(kind, x, y + side * away, way, shop[0] if shop else "")
                    fills(x - 7, y + side * away - 6, x + 7, y + side * away + 6, 48)
                    half = 130 if shop is None else 420
                    inner, outer = 7.6, away - 6
                    pieces.append("-b 1 b4b2ac %g %g -12 %g %g 18" % ((x - middle[0]) * 100, (y + side * (inner + outer) / 2 - middle[1]) * 100, half * 2, (outer - inner) * 100))
                    if shop is None:
                        puts("mailbox", x + 2.4, y + side * 8.6, way)
                        puts("tree", x + 13, y + side * (12 + number % 4), number * 40 % 360)
                        if number % 2:
                            puts("tree", x - 9 + number % 5, y + side * 37, number * 70 % 360)
                        if number % 3 == 0:
                            puts("fence", x - 11, y + side * 32, 90)
                            puts("fence", x - 15, y + side * 32, 90)
                    elif n % 2:
                        puts("bench", x + 7, y + side * 9.2, way)
                        puts("trash", x + 9, y + side * 9.2, way)
    # Lamps along the streets.
    for y in ACROSS:
        for n, x in enumerate(range(ALONG[0] + 18, ALONG[2], 38)):
            side = 1 if n % 2 and y != ACROSS[0] else -1
            if all(abs(x - other) > 8 for other in ALONG):
                puts("lamp", x, y + side * 7.9, -90 * side)
    # The park: ways, a fountain, benches and trees.
    px, py = (ALONG[1] + ALONG[2]) / 2, (ACROSS[2] + ACROSS[3]) / 2
    piece(1, "c8bfa8", ALONG[1] + 7.6, py - 1.8, ALONG[2] - 7.6, py + 1.8, 4)
    piece(1, "c8bfa8", px - 1.8, ACROSS[3] + 7.6, px + 1.8, ACROSS[2] - 7.6, 4.4)
    piece(1, "c8bfa8", px - 11, py - 11, px + 11, py + 11, 5)
    puts("=c 1 b9b7b0 0 0 0 420 55;-c 9 58b0e0 0 0 55 380 3;c 1 b9b7b0 0 0 55 60 130;-c 1 c9c7c0 0 0 185 170 18;-c 9 80c8f0 0 0 203 150 3;-c 1 b9b7b0 0 0 203 26 90;-c 9 a8dcf8 0 0 293 46 8", px, py)
    for n in range(4):
        x, y = ((9, 0), (0, 9), (-9, 0), (0, -9))[n]
        puts("bench", px + x + (3 if y else 0), py + y + (3 if x else 0), n * 90 + 180)
    for n in range(34):
        # Spread evenly, and not on the ways.
        x, y = (n * 0.618034 % 1 - 0.5) * 160, ((n + 0.5) / 34 - 0.5) * 100
        if min(abs(x), abs(y)) > 5 and max(abs(x), abs(y)) > 14:
            puts("tree", px + x, py + y, n * 50 % 360)
    puts("=" + ";".join(pieces), *middle, land=[[LAND[0], LAND[1], LAND[2], LAND[3]], [ROAD[0], ROAD[1], ROAD[2], ROAD[3]]], feet=FEET)
    # The signs at the bridges, and the one back.
    for n, (x, y) in enumerate(BRIDGES):
        near = sorted(((a, b) for a in range(-50, 51) for b in range(-50, 51)), key=lambda at: math.hypot(*at))
        flat = lambda i, k: [high[(k + b) * wide + i + a] for a in (-1, 0, 1) for b in (-1, 0, 1)]
        spot = next((i, k) for i, k in ((int(x // SQUARE) - city["x"] + a, int(y // SQUARE) - city["y"] + b) for a, b in near) if max(flat(i, k)) - min(flat(i, k)) <= 3 and abs(high[k * wide + i]) <= 5)
        at = [(spot[0] + city["x"] + 0.5) * SQUARE, (spot[1] + city["y"] + 0.5) * SQUARE]
        puts(SIGN, *at, 180 if n == 0 else 0, "Bridge to the Suburbs", high[spot[1] * wide + spot[0]] / 10, goes=[1618.0, -1402.5, HIGH + 0.3, 0], says="Go to the Suburbs")
        print("bridge at", at)
    puts(SIGN, LAND[0] + 12, -1389, 180, "Suburbs", goes=[1204.0, -1399.0, 0.6, 180], says="Go back to Metropolis")
    return out


def main():
    cities, out = json.load(gzip.open(os.path.join(WORLD, "heights.json.gz"))), {}
    for name, some in CITY:
        city, used = cities[name], []
        wide, high = city["wide"], city["high"]

        def top(i, k):
            value = high[k * wide + i] if 0 <= i < wide and 0 <= k < len(high) // wide else NOTHING
            return None if value == NOTHING else value / 10

        made = out.setdefault(name, [])
        for title, room, x, y in some:
            i, k = int(x // SQUARE) - city["x"], int(y // SQUARE) - city["y"]
            around = sorted(((a, b) for a in range(i - 80, i + 81) for b in range(k - 80, k + 81)), key=lambda at: math.dist(at, (i, k)))
            roof = None
            for a, b in around:
                tops = [top(a + n, b + m) for n in range(-(ROOM // 2), ROOM // 2 + 1) for m in range(-(ROOM // 2), ROOM // 2 + 1)]
                if None not in tops and min(tops) > LOW and max(tops) - min(tops) < 0.35 and all(math.dist((a, b), other) > 9 for other in used):
                    roof = (a, b, max(tops))
                    break
            if not roof:
                print("no roof for", title)
                continue
            used.append(roof[:2])
            # The door: on the ground, with a house right behind it and nothing before it, nearest to under the room.
            door = None
            for a, b in sorted(around, key=lambda at: math.dist(at, roof[:2])):
                here = top(a, b)
                if here is None or abs(here) > 3.5:
                    continue
                for da, db in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    wall, free = [top(a + n * da + m * db, b + n * db + m * da) for n in (1, 2, 3) for m in (-1, 0, 1)], [top(a - n * da + m * db, b - n * db + m * da) for n in (1, 2) for m in (-1, 0, 1)]
                    if all(h is not None and h > here + 7 for h in wall) and max(wall) - min(wall) < 1.2 and all(h is not None and abs(h - here) < 0.6 for h in free):
                        door = (a, b, here, math.degrees(math.atan2(-db, -da)))
                        break
                if door:
                    break
            if not door:
                print("no door for", title)
                continue
            place = lambda at: [round((at[0] + city["x"] + 0.5) * SQUARE, 2), round((at[1] + city["y"] + 0.5) * SQUARE, 2)]
            made.append({"name": title, "kind": "room-" + room, "door": place(door) + [door[2], door[3]], "at": place(roof) + [round(roof[2], 2), 0]})
            print("%-26s door %s, room %s" % (title, made[-1]["door"], made[-1]["at"]))
    out[METROPOLIS] += suburb(cities[METROPOLIS])
    print(len(out[METROPOLIS]), "things in Metropolis")
    with open(os.path.join(WORLD, "heights.json.gz"), "wb") as file, gzip.GzipFile("", "wb", 9, file, 0) as packed:
        packed.write(json.dumps(cities, separators=(",", ":")).encode())
    with open(os.path.join(WORLD, "venues.json"), "w", encoding="utf-8", newline="\n") as file:
        file.write("{\n" + ",\n".join('"%s": [\n%s\n]' % (name, ",\n".join(json.dumps(one) for one in some)) for name, some in out.items()) + "\n}\n")


if __name__ == "__main__":
    main()
