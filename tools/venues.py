"""The buildings one can go into (rebirth/crates/server/src/props.rs, ingame/src/scene.rs): where their doors are and where the rooms behind them.

    python tools/venues.py        writes rebirth/server/world/venues.json

DCUO's houses are solid: behind a door is nothing. So the elevator goes up to a room on the building's own flat roof, which our layer builds there
(`built.rs`); with a real floor under it. Where door and roof are is worked out from heights.json.gz, from where each building stands. The suburb
is a flat free piece of Metropolis with houses of our own: one walks in.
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
# The middle of the suburb, and what stands there: east and north of that, which way the door looks (degrees), and which house.
SUBURB = ("METROPOLIS/MMET101/MMET101", 258.0, -1410.0, [
    ("Maple Street Groceries", "shop-grocery", -24, 22, -90), ("Suburb Diner", "shop-diner", 0, 24, -90), ("Fix-It Repair Shop", "shop-garage", 25, 22, -90),
    ("", "suburb", 0, 0, 0), ("1 Maple Street", "house-a", -26, -22, 90), ("2 Maple Street", "house-b", -4, -23, 90), ("3 Maple Street", "house-a", 20, -22, 90)])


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
    name, x, y, some = SUBURB
    city = cities[name]
    for title, kind, east, north, way in some:
        k = (int((y + north) // SQUARE) - city["y"]) * city["wide"] + int((x + east) // SQUARE) - city["x"]
        out[name].append({"name": title, "kind": kind, "at": [x + east, y + north, city["high"][k] / 10, way]})
    with open(os.path.join(WORLD, "venues.json"), "w", encoding="utf-8", newline="\n") as file:
        file.write("{\n" + ",\n".join('"%s": [\n%s\n]' % (name, ",\n".join(json.dumps(one) for one in some)) for name, some in out.items()) + "\n}\n")


if __name__ == "__main__":
    main()
