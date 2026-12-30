"""Makes server/world/maps.json: the maps of the installed game that nobody recorded, and where a hero starts on each.

    python tools/maps.py

A map says itself where players start (PlayerStart). Names are ours, after what the map's own files are called; one we
could not tell only has its number. Nothing but names and places is read.
"""
import concurrent.futures
import json
import math
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import COOKED, Package  # noqa: E402

ROOT = os.path.join(COOKED, "MAPS")
WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
# These four were recorded and have people on them.
RECORDED = {"MPYR0334", "MPYR0107", "MPYR0208", "MMET101"}
GROUPS = [("GOTHAM", "Gotham City"), ("METROPOLIS", "Other Versions of Metropolis"), ("ADVENTUREZONES", "Adventure Zones"), ("LOCALES", "Big Missions"), ("PLAYROOMS", "Small Missions"),
          ("ARENA", "Arenas"), ("HIDEOUTS", "Hideouts"), ("HEADQUARTERS", "Headquarters"), ("STARLABS", "S.T.A.R. Labs")]
NAMES = {
    "MGOT101": "Gotham City", "MMET110": "Metropolis Museum and Stadium", "MMET106": "Metropolis Dam", "MMET108": "Metropolis Dam, Helicopters", "MMET111": "Metropolis under an Eclipse", "MGOT109": "Gotham, Cloaked Ship",
    "MADV109": "Bludhaven", "MADV110": "Suburban Houses", "MADV134": "Suburban Houses 2", "MADV111": "Khandaq", "MADV113": "Island Spires", "MADV137": "Island Spires 2", "MADV114": "Coast City", "MADV116": "Subway",
    "MADV117": "Bottled City", "MADV120": "Bottled City 2", "MADV121": "Bottled City 3", "MADV124": "Old Hotel", "MADV125": "Hologram City", "MADV131": "Tartarus", "MADV132": "Broken Highway", "MADV135": "Burnt Highway",
    "MADV136": "Helipad by the Sea", "MADV140": "Washington Monument", "MADV141": "The Capitol", "MADV142": "Bone Palace", "MADV143": "Dakota", "MADV145": "Overrun Capitol", "MADV146": "Moonlit Fields", "MADV148": "Village",
    "MADV149": "Giant Forest", "MADV150": "Kaznia", "MADV151": "Pointy Mountains", "MADV152": "Krypton", "MADV154": "Krypton, Sunstone Lab", "MADV156": "Thanagarian Base",
    "MLOC103": "Chemical Plant", "MLOC106": "Ice Canyon Fortress", "MLOC115": "Crystal Fortress", "MLOC130": "Crystal Fortress, Statue Room", "MLOC107": "Arkham Asylum", "MLOC109": "Batcave", "MLOC110": "Exobyte Lab",
    "MLOC112": "Greek Halls", "MLOC117": "Steelworks", "MLOC118": "The Nexus", "MLOC119": "Paradox Site", "MLOC121": "Lodestone Cave", "MLOC123": "Necropolis Gardens", "MLOC124": "Necropolis", "MLOC125": "Amazon Halls",
    "MLOC126": "Toothed Cave", "MLOC128": "Zamaron", "MLOC129": "The Maze", "MLOC131": "Black Lantern Cave", "MLOC132": "Black Lantern Lair", "MLOC136": "Atlantis", "MLOC139": "Prison", "MLOC140": "Prison 2",
    "MARE107": "Chemical Arena", "MARE108": "Maximum Security Arena", "MARE109": "Batcave Arena", "MARE115": "Batcave Arena 2", "MARE116": "Batcave Arena 3", "MARE117": "Batcave Arena 4", "MARE110": "Alien Lab Arena",
    "MARE111": "Crystal Arena", "MARE114": "Bank Vault Arena", "MHDT0110": "Penthouse", "MHDT0120": "League Hall", "MHDT0122": "League Hall 2", "MHDT0126": "Mansion with a Cave", "MHDT0129": "Silver Rock",
    "MPYR0105": "Night Club", "MPYR0113": "Waterfront Crates", "MPYR0116": "Symphony Hall", "MPYR0118": "Broken Beams", "MPYR0121": "Old Street", "MPYR0124": "Abandoned Office", "MPYR0128": "Basement", "MPYR0134": "Taproom",
    "MPYR0153": "Front Desk", "MPYR0154": "Icicle Cave", "MPYR0161": "Culvert", "MPYR0166": "Rubble", "MPYR0184": "Rune Hall", "MPYR0190": "Missile Silo", "MPYR0200": "Metro Tunnel", "MPYR0201": "Art Museum",
    "MPYR0212": "Reactor", "MPYR0213": "Medical Wing", "MPYR0216": "Parking Garage", "MPYR0219": "Bone Dungeon", "MPYR0224": "Greenhouse", "MPYR0226": "Crystal Cave", "MPYR0228": "Secret Base", "MPYR0231": "Machine Room",
    "MPYR0233": "Toxic Tanks", "MPYR0234": "Atlantean Hall", "MPYR0235": "Diner", "MPYR0238": "Webbed Manor", "MPYR0239": "Mummy's Tomb", "MPYR0240": "Sludge Stadium", "MPYR0242": "Warehouse", "MPYR0243": "Throne Room",
    "MPYR0247": "Ice Walls", "MPYR0250": "Alien Ship", "MPYR0251": "Limbo Cave", "MPYR0253": "Kandor", "MPYR0254": "Iceberg Lounge", "MPYR0259": "Anniversary Ruins", "MPYR0260": "Atlantean Switches", "MPYR0270": "Sea Garden",
    "MPYR0275": "Cabin", "MPYR0278": "Trench Bridge", "MPYR0282": "Night Club 2", "MPYR0283": "Turbine Station", "MPYR0284": "Helicopter", "MPYR0287": "Glacier", "MPYR0288": "Flower Field", "MPYR0291": "Thanagarian Warship",
    "MPYR0295": "Robot Foundry", "MPYR0302": "Deep Sea", "MPYR0307": "Vine Gate", "MPYR0308": "The Speed Force", "MPYR0314": "Plaza with a Fountain", "MPYR0315": "Rocket Base", "MPYR0322": "Hall of Coins",
    "MPYR0325": "Train", "MPYR0327": "Apokolips", "MPYR0330": "Sunken Street", "MPYR0340": "Clock Tower", "MPYR0342": "Snowy Graves", "MPYR0343": "Cathedral", "MPYR0346": "Dead Trees", "MPYR0350": "Giant Forest Cave",
    "MPYR0357": "Thanagarian Hangar",
}


def value(package, thing, word, pattern):
    """The value of a tagged vector or rotator somewhere inside an object, past the header that things on a map have."""
    names = [name.lower() for name in package.names]
    if word not in names or "structproperty" not in names:
        return None
    at = package.data.find(struct.pack("<4i", names.index(word), 0, names.index("structproperty"), 0), thing.at, thing.at + thing.size)
    return struct.unpack_from(pattern, package.data, at + 32) if at >= 0 else None


def one(path):
    package = Package(path)
    for thing in package.objects:
        if thing.kind == "PlayerStart":
            at, turn = value(package, thing, "location", "<3f"), value(package, thing, "rotation", "<3i")
            if at and all(math.isfinite(v) and abs(v) < 5_000_000 for v in at):
                angle = (turn[1] if turn else 0) * math.pi / 32768
                # The game's files count in centimetres, the server in metres.
                return [round(v / 100, 2) for v in at], [round(math.cos(angle), 4), round(math.sin(angle), 4), 0.0]
    return None


def main():
    paths = []
    for base, _, names in os.walk(ROOT):
        name = os.path.basename(base).upper()
        if name + ".MAP" in (one.upper() for one in names) and name not in RECORDED:
            paths.append(os.path.join(base, name + ".MAP"))
    paths.sort()
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        found = [(path, start) for path, start in zip(paths, pool.map(one, paths, chunksize=8)) if start]
    groups = {title: [] for _, title in GROUPS}
    for path, (at, facing) in found:
        whole = os.path.splitext(os.path.relpath(path, ROOT))[0].upper().replace("\\", "/")
        short, number = whole.split("/")[-1], re.sub(r"\D", "", whole.split("/")[-1])
        title = dict(GROUPS).get(whole.split("/")[0])
        if title and whole.count("/") == 2:
            groups[title].append({"map": whole, "name": NAMES.get(short) or "Map %s" % number, "at": at, "facing": facing})
    for all_of in groups.values():
        all_of.sort(key=lambda one: (one["name"].startswith("Map "), one["name"]))
        if len({one["name"] for one in all_of}) != len(all_of):
            sys.exit("two maps of a group have the same name")
    with open(os.path.join(WORLD, "maps.json"), "w", encoding="utf-8", newline="\n") as out:
        out.write("[\n" + ",\n".join(' ["%s", [\n%s\n ]]' % (title, ",\n".join("  " + json.dumps(one) for one in all_of)) for title, all_of in groups.items() if all_of) + "\n]\n")
    print("%d maps: %s" % (sum(map(len, groups.values())), ", ".join("%s %d" % (title, len(all_of)) for title, all_of in groups.items())))
    print("with a name of their own:", sum(not one["name"].startswith("Map ") for all_of in groups.values() for one in all_of))


if __name__ == "__main__":
    main()
