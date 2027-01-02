"""Makes server/world/movement-styles.json: sets of animations that change how a hero flies, runs or climbs.

    python tools/movement.py

A character can carry extra sets of animations, and an animation in one takes the place of the usual one with the same
name. Many characters of the game have a set with their own way to fly or run. This finds those sets, for people only,
and whose they are. Only names are read.
"""
import collections
import gzip
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import borrowed_sets  # noqa: E402
from package import Package, packages  # noqa: E402

WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
SORTS = {
    "Flight": r"^FLY(IDLE|SLOW|FAST|BOOST|BACK|SIDE[LR]|TAKEOFF|SPAWN|DESPAWN)01$",
    "Skimming": r"^DISCFLY(IDLE|SLOW|SLOWL|SLOWR|BACK|UP|DOWN|BOOST)01$",
    "Super Speed": r"^SUPERSPEED(RUN|BOOST|IDLE|STANDHOLD|STOP)01$",
    "Acrobatics": r"^ACROBATIC(RUN|DASH|JUMP\w*|WALLRUN\w*|GLIDE)01$",
    "On foot": r"^(RUN|WALK|JUMPAPEXPOSE|JUMPSTANDINGTAKEOFFPOSE|JUMPRUNNINGTAKEOFFPOSE)0[1-3]$",
}
# The sets every hero has already, and the ones for bodies of another shape.
EVERYBODYS = re.compile(r"BA101|BA108|BA143")


def main():
    cast = json.loads(gzip.open(os.path.join(WORLD, "baked", "cast.json.gz")).read())
    names = json.load(open(os.path.join(WORLD, "cast-names.json"), encoding="utf-8"))
    who = collections.defaultdict(collections.Counter)
    people = collections.Counter()
    for body in cast["bodies"]:
        said = names.get(str(body[1]))
        sets = {cast["sets"][body[6]].upper()} | {s.upper() for s in cast["seen"].get(str(body[0]), {}).get("sets", []) if s}
        for one in sets:
            if said:
                people[one, said[2]] += 1
                who[one][(said[3], said[0])] += 1
    out, seen = [], set()
    for path in list(packages("CHARACTER")):
        if "ANIM" not in os.path.basename(path).upper() or EVERYBODYS.search(os.path.basename(path).upper()):
            continue
        package = Package(path)
        inside = collections.defaultdict(set)
        for thing in package.objects:
            if thing.kind == "AnimSequence":
                outer = package.refer(thing.outer)
                inside[outer.name if outer else ""].add(str(package.values(thing).get("SequenceName", "")).upper())
        for name, words in inside.items():
            whole = os.path.splitext(os.path.basename(path))[0] + "." + name
            sorts = {sort: sum(1 for word in words if re.match(rule, word)) for sort, rule in SORTS.items()}
            best, count = max(((sort, n) for sort, n in sorts.items() if sort != "On foot"), key=lambda s: s[1])
            if count < 2:
                best, count = "On foot", sorts["On foot"]
            if count < 2 or whole.upper() in seen:
                continue
            key = whole.upper()
            # A set that only animals have would tie a person's limbs into knots.
            if people[key, 0] > people[key, 1]:
                continue
            seen.add(key)
            owner = max(who[key].items(), key=lambda w: (w[0][0], w[1]))[0][1] if who[key] else ""
            out.append({"set": whole, "for": best, "count": count, "also": [s for s, n in sorts.items() if n >= 2 and s != best], "who": owner, "users": people[key, 1]})
    out.sort(key=lambda one: (list(SORTS).index(one["for"]), -one["count"], one["set"]))
    # Ours, made by tools/rebirth_anims.py: animations, and a tree that has a slot for every direction.
    out.insert(0, {"set": "DCHRANIMREB01.CHRANIMREB01_ANIMSET", "tree": "DCHRANIMREB01.ANIMTREE_FLIGHTREBIRTH", "for": "Flight", "count": 16, "also": [], "who": "New Flying Moves", "users": 0})
    # One way to fly is a whole tree of animations instead of a set.
    out.insert(0, {"set": "", "tree": "DCANIMTREE.ANIMTREE_FLIGHTSINESTRO", "for": "Flight", "count": 9, "also": [], "who": "Sinestro", "users": 1})
    # And for skimming a surfboard (tools/surf.py): DCUO's own tree has a slot for each of its moves.
    first = next(n for n, one in enumerate(out) if one["for"] == "Skimming")
    out.insert(first, {"set": "DCHRANIMREB60.CHRANIMREB60_ANIMSET", "for": "Skimming", "count": 8, "also": [], "who": "Silver Surfboard", "users": 0})
    # Crawling on walls, for whoever swings on webs (tools/crawl.py).
    first = next(n for n, one in enumerate(out) if one["for"] == "Acrobatics")
    out.insert(first, {"set": "DCHRANIMREB61.CHRANIMREB61_ANIMSET", "for": "Acrobatics", "count": 5, "also": [], "who": "Web Swinging", "users": 0})
    # Ways to fly and to leap out of other games (tools/borrowed_sets.py), after our own.
    for name, (whole, sort, names) in reversed(borrowed_sets.STYLES.items()):
        first = 1 + max(n for n, one in enumerate(out) if one["for"] == sort and one["who"] in ("New Flying Moves", "Web Swinging"))
        out.insert(first, {"set": whole, **({"tree": "DCHRANIMREB01.ANIMTREE_FLIGHTREBIRTH"} if sort == "Flight" else {}), "for": sort, "count": len(names), "also": [], "who": name, "users": 0})
    number = collections.Counter()
    for one in out:
        # The names of the others stay as they were: heroes keep the one they picked by its name.
        number[one["for"]] += one["who"] not in ("Silver Surfboard", "Web Swinging", *borrowed_sets.STYLES)
        one["name"] = re.sub(r"\s+\d+( [A-Z])?$", "", one["who"]) or "%s Style %d" % ("Running" if one["for"] == "On foot" else one["for"], number[one["for"]])
    # Everybody has a name of its own.
    taken = collections.Counter()
    for one in out:
        taken[one["name"]] += 1
        if taken[one["name"]] > 1:
            one["name"] += " %d" % taken[one["name"]]
    with open(os.path.join(WORLD, "movement-styles.json"), "w", encoding="utf-8", newline="\n") as file:
        file.write("[\n" + ",\n".join(" " + json.dumps(one) for one in out) + "\n]\n")
    for one in out:
        print("%-12s %2d of them, %3d users  %-38s %s  also %s" % (one["for"], one["count"], one["users"], one["name"], one["set"].split(".")[0], ", ".join(one["also"])))


if __name__ == "__main__":
    main()
