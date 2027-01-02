"""The rooms behind the doors of the city (tools/venues.py puts them over the buildings): which models they are made of (models_list.py), where one comes
in and goes on, and what stands in them for good. Lengths in cm, x y z of each room's own model; degrees: which way one looks who comes in there.
"""
import math

# Where the doors of each room are: x, y, height of the floor, and the way into the room.
DOORS = {
    "lobby": {"in": (-100, -800, 0, 90), "a": (-100, 800, 102, -90), "b": (-560, 200, 102, 0)},
    "stairs-hall": {"in": (-450, -800, 0, 90), "a": (-1150, 200, 0, 0), "b": (280, 800, 144, -90)},
    "hallway": {"in": (-1340, 0, 0, 0), "a": (1340, 0, 0, 180), **{"n%d" % (n + 1): (x, 225, 0, -90) for n, x in enumerate((-1130, -630, -110, 390, 900))}, **{"s%d" % (n + 1): (x, -225, 0, 90) for n, x in enumerate((-1130, -630, -110, 390, 900))}},
    "hospital": {"in": (20, -1360, 36, 90), "a": (20, 1370, 36, -90), "e1": (120, 380, 36, 180), "e2": (120, -240, 36, 180), "e3": (120, -710, 36, 180), "e4": (120, -1130, 36, 180), "w1": (-80, -600, 36, 0), "w2": (-80, -1200, 36, 0)},
    "police-room": {"in": (-600, 1820, 0, -90), "a": (1500, -2600, 0, 90)},
    "gallery": {"in": (-2150, 0, 54, 0), "a": (2050, 0, 54, 180), "n": (0, 580, 54, -90), "s": (0, -580, 54, 90)},
    "club": {"in": (1700, 1700, 180, -90)},
    "office": {"in": (400, -250, 0, 180)},
    "cafe": {"in": (-50, 920, 12, -90)},
    "flat": {"in": (80, -420, 6, 90)},
    "ward": {"in": (490, -92, 0, 180)},
    "tunnel": {"in": (0, -1830, 0, 90), "a": (0, 1830, 0, -90)},
    "apartment": {"in": (-430, -510, 0, 0)},
    "duplex": {"in": (100, -400, 0, 90)},
    "studio": {"in": (170, -740, 0, 90)},
}
for name in ("white", "blue", "dark"):
    DOORS["hallway-" + name] = DOORS["hallway"]



def rows(kind, xs, ys, way, z=0):
    return [(kind, x, y, way, z) for x in xs for y in ys]


# What stands in a room, by what it is there for: (model, x, y, degrees, height of the floor).
LOBBY = [("desk", -400, 420, 0, 102), ("waiting", 200, 500, 180, 102), ("waiting", 200, 250, 180, 102), ("table-small", 90, 375, 0, 102), ("floor-lamp", 220, 640, 0, 102), ("armchair", -330, -420, 0, 0)]
OFFICE = []
TROPHIES = [*rows("bookcase", (-1500, -900, 900, 1500), (520,), -90, 54), *rows("bookcase", (-1500, -900, 900, 1500), (-520,), 90, 54), ("sofa", -300, 0, 180, 54), ("sofa", 300, 0, 0, 54), ("table-small", 0, 200, 0, 54), ("floor-lamp", 0, -180, 0, 54)]
LIBRARY = [*rows("bookcase", range(-1700, 1701, 340), (350,), -90, 54), *rows("bookcase", range(-1700, 1701, 340), (-350,), 90, 54), *rows("sofa", (-1000, 1000), (0,), 0, 54), *rows("desk", (-400, 400), (0,), 0, 54), *rows("floor-lamp", (-1200, 1200), (0,), 0, 54)]
STORE = [*rows("shelf-full", (-1200, -850, -500, -150, 200, 550, 900), (250, -250), 0, 54), *rows("cooler-full", range(-1500, 1501, 190), (560,), -90, 54), *rows("fridge-open", range(-1500, -300, 240), (-560,), 90, 54), *rows("register", (-1750,), (-330, 330), 180, 54),
         ("box-wide", 1400, 100, 20, 54), ("box", 1450, 180, 0, 54), ("box-open", 1400, -60, 70, 54), ("rack", 1750, 350, 180, 54), ("rack", 1750, -350, 180, 54)]
CLOTHES = [*rows("shirts", range(-1500, 1501, 430), (330, -330), 90, 54), *rows("dresser", (-1100, -300, 500, 1300), (520,), -90, 54), *rows("sofa", (-400, 900), (0,), 90, 54), ("register", -1800, 300, 0, 54), ("floor-lamp", -1000, 0, 0, 54), ("rack", 1800, 300, 180, 54)]
GARAGE = [("garage", -1000, 340, -90, 54), ("garage", 0, 340, -90, 54), ("car-pickup", -1000, -250, 90, 54), ("car-sedan", -400, -250, 90, 54), ("car-suv", 300, -250, 90, 54), ("car-sport", 1000, -250, 90, 54), ("bike", 1000, 350, -90, 54), ("bike", 1250, 350, -90, 54), *rows("rack", (600,), (520,), -90, 54), *rows("barrel", (1600, 1680), (450,), 0, 54), ("desk", 1750, -300, 180, 54), ("cone", -700, 60, 0, 54), ("cone", 650, 60, 0, 54)]
BASE = [("computer", 1750, 0, 180, 54), *rows("server", (1100, 1400), (500,), -90, 54), *rows("server", (1100, 1400), (-500,), 90, 54), ("car-bat", -300, 250, -30, 54), ("bike", 250, 300, -60, 54), ("car-sport", -300, -270, 20, 54), *rows("rack", (-1500, -1250), (540,), -90, 54), ("medbed", -1400, -430, 90, 54), ("machine", -1560, -460, 90, 54), ("iv", -1260, -470, 0, 54), ("desk", 800, 250, 180, 54), ("desk", 800, -250, 180, 54)]
LAB = [("computer", 1750, 0, 180, 54), *rows("server", (200, 550, 900, 1250), (500,), -90, 54), *rows("server", (200, 550, 900, 1250), (-500,), 90, 54), *rows("desk", (-900, -400, 100), (200, -200), 180, 54), *rows("medbed", (-1500,), (380, -380), 0, 54), *rows("machine", (-1500,), (270, -270), 0, 54), *rows("cabinet", (-1300, -1230, -1160), (560,), -90, 54)]
BANK = [("vault", 1800, 0, 180, 54), *rows("desk", (-700, -200, 300), (330, -330), 180, 54), *rows("waiting", (-1300,), (350, -350), 0, 54), *rows("table-small", (-1180,), (350, -350), 0, 54), *rows("barrier-metal", (900,), (300, -300), 0, 54), *rows("floor-lamp", (-1500,), (500, -500), 0, 54)]

# A building: its rooms, each (model, what one goes into there, from which room through which of its doors, what stands in it).
OFFICES = lambda hall="hallway", top="Trophy Hall": [
    ("lobby", "", None, None, LOBBY), (hall, "the Hallway", 0, "a", []), ("office", "an Office", 1, "n2", OFFICE), ("office", "the Boss's Office", 1, "n4", OFFICE), ("flat", "the Break Room", 1, "s2", []),
    ("studio", "the Guest Suite", 1, "s4", []), ("duplex", "the Penthouse", 1, "n5", []), ("gallery", "the " + top, 1, "a", TROPHIES), ("tunnel", "the Service Tunnel", 0, "b", []), ("gallery", "the Basement", 8, "a", LAB)]
PLANS = {
    "office": OFFICES(),
    "court": [("stairs-hall", "", None, None, []), ("hallway", "the Hallway", 0, "a", []), ("gallery", "the Courtroom", 0, "b", [*rows("bench", (-900, -600, -300, 0, 300), (250, -250), 0, 54), ("desk", 1300, 0, 180, 54), ("desk", 800, 300, 0, 54), ("desk", 800, -300, 0, 54), *rows("bookcase", (1500,), (480,), -90, 54)]),
              ("office", "the Judge's Office", 1, "n3", OFFICE), ("office", "a Lawyer's Office", 1, "s2", OFFICE), ("flat", "the Break Room", 1, "s4", [])],
    "police": [("police-room", "", None, None, []), ("hallway-blue", "the Hallway", 0, "a", []), ("office", "the Commissioner's Office", 1, "n3", OFFICE), ("flat", "the Break Room", 1, "s2", []), ("gallery", "the Police Garage", 1, "a", [*rows("car-police", (-1200, -500, 200, 900), (250,), -90, 54), *rows("car-van", (-800, 500), (-250,), 90, 54), *rows("barrier-red", (1500,), (300, -300), 0, 54), *rows("cone", (1300,), (200, -200), 0, 54)])],
    "hospital": [("hospital", "", None, None, [("waiting", -540, 560, 0, 36), ("waiting", -540, 760, 0, 36)]), ("ward", "a Patient Room", 0, "e1", []), ("ward", "a Patient Room", 0, "e3", []), ("ward", "the Intensive Care", 0, "w1", []), ("office", "the Doctor's Office", 0, "w2", OFFICE), ("hallway-white", "the Hallway", 0, "a", []),
                 ("ward", "a Patient Room", 5, "n2", []), ("ward", "a Patient Room", 5, "s2", []), ("gallery", "the Laboratory", 5, "a", LAB)],
    "clinic": [("hospital", "", None, None, [("waiting", -540, 560, 0, 36), ("waiting", -540, 760, 0, 36)]), ("ward", "a Patient Room", 0, "e1", []), ("ward", "a Patient Room", 0, "e3", []), ("office", "the Doctor's Office", 0, "w2", OFFICE)],
    "library": [("gallery", "", None, None, LIBRARY), ("hallway", "the Hallway", 0, "a", []), ("gallery", "the Archive", 1, "a", LIBRARY), ("office", "the Librarian's Office", 1, "n3", OFFICE)],
    "bank": [("lobby", "", None, None, LOBBY), ("gallery", "the Bank Hall", 0, "a", BANK), ("hallway", "the Hallway", 0, "b", []), ("office", "the Banker's Office", 2, "n3", OFFICE)],
    "club": [("club", "", None, None, [])],
    "diner": [("cafe", "", None, None, [])],
    "grocery": [("gallery", "", None, None, STORE), ("hallway-white", "the Storage Hallway", 0, "a", [*rows("box-wide", (1000, 600), (60,), 20, 0), *rows("box", (-300,), (60,), 0, 0)]), ("office", "the Manager's Office", 1, "n3", OFFICE), ("flat", "the Break Room", 1, "s2", [])],
    "clothes": [("gallery", "", None, None, CLOTHES), ("hallway", "the Hallway", 0, "a", []), ("office", "the Designer's Office", 1, "n3", OFFICE)],
    "garage": [("gallery", "", None, None, GARAGE), ("hallway-dark", "the Hallway", 0, "a", []), ("office", "the Office", 1, "n3", OFFICE), ("flat", "the Break Room", 1, "s2", [])],
    "lab": [("lobby", "", None, None, LOBBY), ("hallway-white", "the Hallway", 0, "a", []), ("gallery", "the Main Laboratory", 1, "a", LAB), ("office", "a Scientist's Office", 1, "n3", OFFICE), ("ward", "the Test Ward", 1, "s2", []), ("tunnel", "the Test Tunnel", 1, "s4", [])],
    "base": [("tunnel", "", None, None, []), ("gallery", "the Command Center", 0, "a", BASE), ("hallway-dark", "the Hallway", 1, "a", []), ("flat", "the Kitchen", 2, "n2", []), ("studio", "a Hero's Room", 2, "n4", []), ("studio", "a Hero's Room", 2, "s4", []), ("ward", "the Medical Bay", 2, "s2", []), ("gallery", "the Training Hall", 2, "a", [*rows("barrier", (-900, 0, 900), (200, -200), 0, 54), *rows("barrel", (-450, 450), (150, -150), 0, 54)])],
    # Homes that somebody can have for as long as they play.
    **{"home-" + name: [(name, "", None, None, [])] for name in ("apartment", "duplex", "studio", "flat")},
}


# Ten homes, each behind a door of one of the two hallways.
PLANS["homes"] = [("lobby", "", None, None, LOBBY), ("hallway", "the First Floor", 0, "a", []), ("hallway-blue", "the Second Floor", 1, "a", [])] + [
    (kind, "Apartment %d" % (100 * floor + n + 1), floor, door, []) for floor in (1, 2) for n, (door, kind) in enumerate((("n1", "studio"), ("s1", "apartment"), ("n3", "duplex"), ("s3", "apartment"), ("n5", "flat")))]
# How far each room reaches around its middle, in meters, and how high it is.
REACH = {"lobby": 11, "stairs-hall": 15, "hospital": 16, "police-room": 43, "gallery": 24, "club": 29, "office": 7, "cafe": 13, "flat": 8, "ward": 7, "tunnel": 20}
OVER, STORY = 600, 16
# So much larger or smaller than they were made that a door is a good head higher than a hero of 2.45 m, and a table reaches to the hip.
SIZES = {"hallway": 1.1, "hospital": 1.3, "police-room": 1.2, "office": 1.15, "flat": 1.4, "cafe": 1.15, "ward": 1.4, "tunnel": 1.3, "apartment": 0.95, "duplex": 0.95, "studio": 0.95}
OUT = 200
TAKEN = []


def size(room):
    return SIZES.get("hallway" if room.startswith("hallway") else room, 1)


def building(name, plan, door, leaves):
    """All of one: what stands where over the city, and the ways between. `door`: where one goes in; `leaves`: where one comes out, both x, y, z, degrees."""
    at, turns, rooms, ways, home = [], [], [], [], plan.startswith("home-")

    def turned(n, x, y):
        s, c = math.sin(math.radians(turns[n])), math.cos(math.radians(turns[n]))
        return at[n][0] + x * c - y * s, at[n][1] + x * s + y * c

    for n, (kind, _, before, side, stuff) in enumerate(PLANS[plan]):
        # Each room is turned so that one goes on in there the way one came: then the camera is behind one all the time.
        comes = door[3] if before is None else DOORS[PLANS[plan][before][0]][side][3] + turns[before]
        turns.append((comes + 180 - DOORS[kind]["in"][3]) % 360)
        much = size(kind)
        reach = much * REACH.get(kind, 15 if kind.startswith("hallway") else 11)
        level = next(level for level in range(999) if all(one[2] != level or math.hypot(one[0] - door[0], one[1] - door[1]) > one[3] + reach + 4 for one in TAKEN))
        TAKEN.append((door[0], door[1], level, reach))
        at.append((door[0], door[1], OVER + STORY * level))
        put = lambda one, x, y, z, way, large: rooms.append([one, *(round(part, 2) for part in turned(n, x * much / 100, y * much / 100)), round(at[n][2] + z * much / 100, 2), (way + turns[n]) % 360, n, large])
        put(kind, 0, 0, 0, 0, much)
        for one, x, y, way, z in stuff:
            put(one, x, y, z, way, 1 if much == 1 else 1.2)

    def place(n, side, out=0):
        x, y, z, way = spot(PLANS[plan][n][0], side, out)
        x, y = turned(n, x, y)
        return [round(x, 2), round(y, 2), round(at[n][2] + z + (0.05 if out else 0), 2), (way + turns[n]) % 360]

    for n, (kind, title, before, side, _) in enumerate(PLANS[plan]):
        if before is None:
            ways.append({"at": [*door], "to": place(n, "in", OUT), "says": "Enter " + name, "into": n, **({"home": name} if home else {})})
            ways.append({"at": place(n, "in"), "to": leaves, "says": "Leave " + name, "room": n})
        else:
            own = title.startswith("Apartment")
            ways.append({"at": place(before, side), "to": place(n, "in", OUT), "says": "Go into " + title, "room": before, "into": n, **({"home": name + ", " + title} if own else {})})
            ways.append({"at": place(n, "in"), "to": place(before, side, OUT), "says": "Go back to " + (PLANS[plan][before][1] or "the Entrance"), "room": n, "into": before})
    return {"name": name, "kind": "", "at": door, "rooms": rooms, "ways": ways}


def spot(room, door, out=0):
    """In meters, in the room: where that door is, or where one stands who just came in through it."""
    x, y, z, way = DOORS[room][door]
    turn, much = math.radians(way), size(room)
    return (x * much + out * math.cos(turn)) / 100, (y * much + out * math.sin(turn)) / 100, z * much / 100, way
