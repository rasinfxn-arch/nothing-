"""The buildings one can go into (rebirth/crates/server/src/props.rs, ingame/src/scene.rs): where their doors are and what is behind them.

    python tools/venues.py        writes rebirth/server/world/venues.json

DCUO's houses are solid: behind a door is nothing. So a door takes one to rooms of our own (tools/interiors.py) high over the city, where only
whoever is in them sees them. Where the door is is worked out from heights.json.gz, from where each building stands. The suburb
is land of our own in the sea. It goes into heights.json.gz too: after tools/heights.py this has to run again.
"""
import gzip
import json
import math
import os

from interiors import building

WORLD = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "rebirth", "server", "world")
SQUARE, NOTHING = 3.0, -32768
# So many squares of flat roof, and so high: then it is a building.
ROOM, LOW = 5, 8.0

# City, what it is called, what is in it (PLANS), and about where it stands.
CITY = [
    ("GOTHAM/MGOT101/MGOT101", [
        ("Wayne Tower", "office", 256, -107), ("Gotham City Police", "police", -1152, 1592), ("Gotham Courthouse", "court", -676, 1828), ("Gotham Theater", "club", 127, 536),
        ("Ace Chemicals", "lab", 1561, 105), ("Gotham Library", "library", 349, 46), ("Night Club", "club", 609, 1092), ("Gotham Bank", "bank", -871, 1604), ("Gotham Market", "grocery", 665, 1105),
        ("Gotham Cafe", "diner", 622, 431), ("Crime Alley Hideout", "base", 827, 618), ("Gotham Repairs", "garage", 1697, 200), ("Gotham Apartments", "homes", 420, 800)]),
    ("METROPOLIS/MMET101/MMET101", [
        ("LexCorp", "office", 256, 2304), ("Metropolis Police", "police", -1728, -435), ("Metropolis Bank", "bank", 466, -1749), ("Metropolis Library", "library", -2195, 1326),
        ("Downtown Market", "grocery", 992, 937), ("Corner Cafe", "diner", 211, -2087), ("Storefront", "clothes", 1025, 642), ("Metropolis Club", "club", -607, 2324),
        ("Hero Headquarters", "base", 131, -192), ("S.T.A.R. Laboratory", "lab", 1152, 768), ("Metropolis Hospital", "hospital", -60, -64), ("Metropolis Repairs", "garage", -2053, -763), ("Metropolis Apartments", "homes", 700, 300)]),
]
# The suburb: land of our own in the sea east of Metropolis (ingame/src/land.rs holds whoever walks there), a road from the city to it, and at every
# bridge a sign that takes one there. Meters. Its streets, from west to east and from south to north:
METROPOLIS = "METROPOLIS/MMET101/MMET101"
LAND, ROAD = (1605, -1835, 2055, -1385), (1219, -1408, 1606, -1392)
ACROSS, ALONG = (-1400, -1530, -1660, -1790), (1640, 1830, 2020)
HIGH, FEET, SEA = 0.3, 0.04, -32.0
LOTS = (25, 60, 95, 130, 165)
# On Main Street, north and south of it, west of the middle: name, what is in it, and the house. What is south and east of the middle is the park.
SHOPS = {(-1660, 1): [("Suburb Groceries", "grocery", "mart"), ("Corner Store", "grocery", "mart"), ("Fix-It Repair Shop", "garage", "house-big"), ("M3 Mart", "grocery", "mart"), ("Suburb Offices", "office", "house-big")],
         (-1660, -1): [("Neighborhood Clinic", "clinic", "house-single"), None, ("Suburb Headquarters", "base", "house-single")]}
# Each house has its own rooms, and one walks right in: its door, where one stands before it, how deep it sits in the ground, how high its floor is,
# in cm as it was made; and how much larger it is here.
HOUSES = {"house-big": ((585, 470, 20), (900, 470), 0, 22, 1.3), "house-single": ((630, -370, 9), (760, -370), 0, 9, 1.45), "house-brick": ((30, -10, 181), (450, -10), 84, 181, 1.35), "house-porch": ((680, -540, 18), (800, -540), 0, 18, 1.4),
          "mart": ((735, 17, 72), (940, 17), 0, 72, 1.25)}
# What stands in them for good, where nothing was: model, x, y, degrees.
FURNISHED = {
    "house-porch": [("sofa", -350, -700, 0), ("tv-stand", -180, -700, 180), ("armchair", 150, -800, 90), ("table-small", 150, -650, 0), ("bookcase", -430, -300, 0), ("dresser", -430, 60, 0), ("desk", 650, 300, 180), ("sofa", 650, -200, 180), ("table-small", 500, -200, 0), ("floor-lamp", 690, 480, 0), ("diner-set", 350, 250, 0)],
    "house-brick": [("sofa", 130, 310, -90), ("tv-stand", 130, 115, 90), ("diner-set", -130, -190, 0), ("dresser", -310, -200, 0), ("floor-lamp", 235, 325, 0)],
    "house-single": [("sofa", 430, -35, -90), ("tv-stand", 400, -440, 90), ("table-small", 430, -150, 0), ("diner-set", -60, -400, 0), ("bookcase", -60, 505, -90), ("armchair", 100, 400, 180), ("desk", -580, -300, 0), ("dresser", -470, 20, -90), ("floor-lamp", -240, 500, 0)],
    "clinic": [("waiting", 430, -25, -90), ("table-small", 430, -130, 0), ("desk", -40, -470, 90), ("medbed", -540, -400, 0), ("machine", -590, -290, 0), ("medbed", -540, -180, 0), ("iv", -590, -90, 0), ("medbed", -60, 440, -90), ("cabinet", 120, 510, -90)],
    "base": [("computer", -580, -230, 0), ("server", -40, 500, -90), ("desk", 430, -60, -90), ("desk", -60, -460, 90), ("bookcase", 400, -440, 90), ("armchair", -220, 300, 0)],
}
# The bridges: about where each meets the city.
BRIDGES = [(1211, -1411), (1170, 1222), (-330, 1470), (-330, -60), (-1450, -62), (-1600, 590)]
SIGN = "=-c 10 50e0ff 0 0 3 110 3"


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

    # What the ground is made of, from 20 on: DCUO's own pictures (GROUND in scene.rs, ps_built in effects.hlsl).
    LANE_X, LANE_Y, CROSSING, CURB, SLAB, PAVING, LAWN, WALL, ZEBRA_X, ZEBRA_Y = range(20, 30)
    piece(LAWN, "46562f", *LAND, 0)
    piece(WALL, "8f9296", LAND[0] - 2, LAND[1] - 2, LAND[2] + 2, LAND[3] + 2, -6, SEA * 100)
    piece(SLAB, "a8a6a0", *ROAD, 0)
    piece(WALL, "8f9296", ROAD[0] + 30, ROAD[1] - 1, ROAD[2] - 1, ROAD[3] + 1, -6, -260)
    for x in range(ROAD[0] + 60, ROAD[2] - 20, 55):
        piece(WALL, "8f9296", x - 3, ROAD[1] + 2, x + 3, ROAD[3] - 2, -200, SEA * 100)

    def walk(x0, y0, x1, y1, curb):
        """A walk, with its curb on that side: -1 or 1 along y, -2 or 2 along x."""
        piece(SLAB, "a8a6a0", x0, y0, x1, y1, 8, -12)
        if abs(curb) == 1:
            edge = y1 if curb > 0 else y0
            piece(CURB, "a8a6a0", x0, edge - 0.15, x1, edge + 0.15, 9, -12)
        else:
            edge = x1 if curb > 0 else x0
            piece(CURB, "a8a6a0", edge - 0.15, y0, edge + 0.15, y1, 9, -12)

    # Streets, and walks beside them that stop where another street comes.
    west = {y: ROAD[0] if y == ACROSS[0] else LAND[0] + 2 for y in ACROSS}
    for x in ALONG:
        for y in ACROSS:
            piece(CROSSING, "3c3e42", x - 5, y - 5, x + 5, y + 5, 5)
    for y in ACROSS:
        ends = [west[y]] + [end for x in ALONG for end in (x - 5, x + 5)] + [LAND[2] - 2]
        for a, b in zip(ends[::2], ends[1::2]):
            piece(LANE_X, "3c3e42", a, y - 5, b, y + 5, 5)
            for side in (1, -1):
                # Out on the road over the water there is none.
                a0 = max(a, LAND[0])
                walk(a0, min(y + side * 5, y + side * 7.6), b, max(y + side * 5, y + side * 7.6), -side)
            for at in (a + 1.8, b - 1.8):
                if a + 20 < b and LAND[0] + 10 < at < LAND[2] - 10:
                    piece(ZEBRA_X, "b8b6b0", at - 1.4, y - 4.8, at + 1.4, y + 4.8, 5.8)
    for x in ALONG:
        ends = [LAND[1] + 2] + [end for y in sorted(ACROSS) for end in (y - 5, y + 5)]
        for a, b in zip(ends[::2], ends[1::2]):
            piece(LANE_Y, "3c3e42", x - 5, a, x + 5, b, 5)
            for side in (1, -1):
                x0, x1 = sorted((x + side * 5, x + side * 7.6))
                # The walks of the other streets are there already.
                walk(x0, a + 2.6, x1, b - 2.6, -2 * side)
            for at in (a + 1.8, b - 1.8):
                if at > LAND[1] + 10:
                    piece(ZEBRA_Y, "b8b6b0", x - 4.8, at - 1.4, x + 4.8, at + 1.4, 5.8)
    # A wall around it, so nobody drives into the sea.
    wall = lambda long: "=b 27 b9b7b0 0 0 0 %d 40 75;-b 24 d4d2cc 0 0 75 %d 54 9" % (long * 100, long * 100)
    for x0, x1, y in ((LAND[0], LAND[2], LAND[1]), (LAND[0], LAND[2], LAND[3]), (ROAD[0] + 62, ROAD[2], ROAD[1]), (ROAD[0] + 62, ROAD[2], ROAD[3])):
        many = round((x1 - x0) / 40)
        for n in range(many):
            puts(wall((x1 - x0) / many), x0 + (n + 0.5) * (x1 - x0) / many, y)
    for x, y0, y1 in ((LAND[2], LAND[1], LAND[3]), (LAND[0], LAND[1], ROAD[1])):
        many = round((y1 - y0) / 40)
        for n in range(many):
            puts(wall((y1 - y0) / many), x, y0 + (n + 0.5) * (y1 - y0) / many, 90)
    # Houses and shops, each with a way to its door.
    number, kinds = 0, ("house-big", "house-brick", "house-single", "house-porch")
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
                    kind = shop[2] if shop else kinds[(number * 3 + n // 2) % 4]
                    x, away, way = west + lot, 24, -90 if side == 1 else 90
                    mid, (door, before, deep, floor, size) = y + side * away, HOUSES[kind]
                    # (Turned by 90 degrees either way.)
                    to = lambda a, b: (round(x + side * b * size / 100, 2), round(mid - side * a * size / 100, 2))
                    puts(kind, x, mid, way, z=HIGH - deep * size / 100, size=size)
                    fills(x - 11, mid - 8, x + 11, mid + 8, 48)
                    name = shop[0] if shop else "%d %s" % (100 + number, ("Oak Street", "Maple Street", "Main Street", "Park Street")[ACROSS.index(y)])
                    at = [*to(*door[:2]), round(HIGH + (door[2] - deep) * size / 100, 2), way]
                    # A home is somebody's as long as they play; the shops are everybody's.
                    out.append({"name": name, "kind": "", "at": at, **({} if shop else {"ways": [{"at": at, "to": [x, mid, at[2], way], "says": name, "home": name, "stays": True}]})})
                    for one, a, b, turn in FURNISHED.get(shop[1] if shop and shop[1] in FURNISHED else kind, ()):
                        puts(one, *to(a, b), turn + way, z=HIGH + (floor - deep) * size / 100, size=1.2)
                    half = 70 if shop is None else 420
                    inner, outer = 7.6, away - (before[0] * size - 180) / 100
                    a, _ = to(0, before[1])
                    pieces.append("-b 24 b4b2ac %g %g -12 %g %g 18" % ((a - middle[0]) * 100, (y + side * (inner + outer) / 2 - middle[1]) * 100, half * 2, (outer - inner) * 100))
                    trees = ("tree-wide", "tree-tall", "tree-small")
                    if shop is None:
                        puts(trees[number % 3], x + 15.5, y + side * (14 + number % 4), number * 40 % 360)
                        puts("bush", to(0, before[1])[0] + 1.6, y + side * 10.5, number * 30 % 360)
                        if number % 2:
                            puts(trees[(number + 1) % 3], x - 9 + number % 5, y + side * 38, number * 70 % 360)
                        for k in range(3):
                            puts("fence-broken" if (number + k) % 7 == 0 else "fence", x - 17.4, y + side * (28 + k * 2.4), 0)
                    elif n % 2:
                        puts("bench", x + 7, y + side * 9.2, way)
                    else:
                        puts("dumpster", x + 11, mid, way)
    # Lamps along the streets.
    for y in ACROSS:
        for n, x in enumerate(range(ALONG[0] + 18, ALONG[2], 38)):
            side = 1 if n % 2 and y != ACROSS[0] else -1
            if all(abs(x - other) > 8 for other in ALONG):
                puts("lamp", x, y + side * 7.9, -90 * side)
    # The park: ways, a fountain, benches and trees.
    px, py = (ALONG[1] + ALONG[2]) / 2, (ACROSS[2] + ACROSS[3]) / 2
    piece(PAVING, "c8bfa8", ALONG[1] + 7.6, py - 1.8, ALONG[2] - 7.6, py + 1.8, 4)
    piece(PAVING, "c8bfa8", px - 1.8, ACROSS[3] + 7.6, px + 1.8, ACROSS[2] - 7.6, 4.4)
    piece(PAVING, "c8bfa8", px - 11, py - 11, px + 11, py + 11, 5)
    puts("tree-wide", px, py)
    for n in range(7):
        puts("rock" if n % 2 else "bush", px + 2.2 * math.cos(n * 0.9), py + 2.2 * math.sin(n * 0.9), n * 51)
    for n in range(4):
        x, y = ((9, 0), (0, 9), (-9, 0), (0, -9))[n]
        puts("bench", px + x + (3 if y else 0), py + y + (3 if x else 0), n * 90 + 180)
    for n in range(34):
        # Spread evenly, and not on the ways.
        x, y = (n * 0.618034 % 1 - 0.5) * 160, ((n + 0.5) / 34 - 0.5) * 100
        if min(abs(x), abs(y)) > 5 and max(abs(x), abs(y)) > 14:
            puts(("tree-wide", "tree-small", "tree-tall", "bush-low")[n % 4], px + x, py + y, n * 50 % 360)
    puts("=" + ";".join(pieces), *middle, land=[[LAND[0], LAND[1], LAND[2], LAND[3]], [ROAD[0], ROAD[1], ROAD[2], ROAD[3]]], feet=FEET)
    # The signs at the bridges, and the one back.
    for n, (x, y) in enumerate(BRIDGES):
        near = sorted(((a, b) for a in range(-50, 51) for b in range(-50, 51)), key=lambda at: math.hypot(*at))
        flat = lambda i, k: [high[(k + b) * wide + i + a] for a in (-1, 0, 1) for b in (-1, 0, 1)]
        spot = next((i, k) for i, k in ((int(x // SQUARE) - city["x"] + a, int(y // SQUARE) - city["y"] + b) for a, b in near) if max(flat(i, k)) - min(flat(i, k)) <= 3 and abs(high[k * wide + i]) <= 5)
        at = [(spot[0] + city["x"] + 0.5) * SQUARE, (spot[1] + city["y"] + 0.5) * SQUARE]
        puts(SIGN, *at, 180 if n == 0 else 0, "Bridge to the Suburbs", high[spot[1] * wide + spot[0]] / 10, goes=[1618.0, -1402.5, HIGH + 0.3, 0], says="Go to the Suburbs")
        puts("sign-street", at[0], at[1] + 2.4, 0, "", high[spot[1] * wide + spot[0]] / 10)
        print("bridge at", at)
    puts(SIGN, LAND[0] + 12, -1389, 180, "Suburbs", goes=[1204.0, -1399.0, 0.6, 180], says="Go back to Metropolis")
    return out


def craters(name):
    """Street over the craters that Brainiac's bottles stand in (tools/craters.py), a finger lower than DCUO's own around them."""
    out = []
    for x0, y0, x1, y1 in json.load(open(os.path.join(WORLD, "craters.json")))[name]:
        street = "=-b 22 %s 0 0 -20 %d %d 20" % ("3c3e42", (x1 - x0) * 100, (y1 - y0) * 100)
        out.append({"name": "", "kind": street, "at": [(x0 + x1) / 2, (y0 + y1) / 2, -0.03, 0], "land": [[x0, y0, x1, y1]], "feet": 0.0})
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
            # The door: on the ground, with a house right behind it and nothing before it, nearest to the middle of the building.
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
            (x, y), turn = place(door), math.radians(door[3])
            made.append(building(title, room, [x, y, door[2], door[3]], [round(x + 1.5 * math.cos(turn), 2), round(y + 1.5 * math.sin(turn), 2), door[2] + 0.1, door[3]]))
            print("%-26s door %s" % (title, made[-1]["at"]))
    out[METROPOLIS] += suburb(cities[METROPOLIS])
    for name in out:
        out[name] += craters(name)
    print(len(out[METROPOLIS]), "things in Metropolis")
    with open(os.path.join(WORLD, "heights.json.gz"), "wb") as file, gzip.GzipFile("", "wb", 9, file, 0) as packed:
        packed.write(json.dumps(cities, separators=(",", ":")).encode())
    with open(os.path.join(WORLD, "venues.json"), "w", encoding="utf-8", newline="\n") as file:
        file.write("{\n" + ",\n".join('"%s": [\n%s\n]' % (name, ",\n".join(json.dumps(one) for one in some)) for name, some in out.items()) + "\n}\n")


if __name__ == "__main__":
    main()
