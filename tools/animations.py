"""Makes server/world/animations.json: for every animation the game knows by a number, when its hits land.

    python tools/animations.py

The numbers and names come from the official server (`dcuo-world bake WORLD cast` writes them to baked/animations.json).
The times are marks the game's artists put into the animations themselves: where a hit lands (IMPACTMARKER), and from when
to when the next button of a combo counts. Only names and times are taken; no animation is copied.
"""
import collections
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import Object, Package, packages  # noqa: E402

WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
MARKS = {"ONCOMBOINPUTWINDOWOPEN": "open", "ONCOMBODOVETAIL": "next", "ONCOMBOINPUTWINDOWCLOSE": "close"}


def read(package, thing):
    values = package.values(thing)
    out = {"length": round(values.get("SequenceLength", 0.0), 3), "hits": []}
    if "Notifies" in values:
        count, at, end = values["Notifies"]
        for _ in range(count):
            one, at = package.tagged(at, end)
            when, notify = round(one.get("Time", 0.0), 3), one.get("Notify")
            word = str(one.get("Comment", "")).upper()
            if isinstance(notify, Object) and notify.kind == "DCAnimNotify_ImpactMarker":
                out["hits"].append(when)
            elif word in MARKS:
                out.setdefault(MARKS[word], when)
    out["hits"].sort()
    return str(values.get("SequenceName", "")).upper(), out


def main():
    numbers = json.load(open(os.path.join(WORLD, "baked", "animations.json"), encoding="utf-8"))
    found, sets, bad = {}, collections.defaultdict(set), collections.Counter()
    # The sets every hero has come first: what they say of a name counts more than a set of one character.
    for path in list(packages("STARTUP")) + list(packages("CHARACTER\\ANIMATION2\\BASE")) + list(packages("CHARACTER")):
        if "ANIM" not in os.path.basename(path).upper():
            continue
        try:
            package = Package(path)
        except Exception as why:
            bad[str(why)[:40]] += 1
            continue
        own = os.path.splitext(os.path.basename(path))[0].upper()
        for thing in package.objects:
            if thing.kind != "AnimSequence":
                continue
            try:
                name, one = read(package, thing)
            except Exception as why:
                bad[str(why)[:24]] += 1
                continue
            outer = package.refer(thing.outer)
            holder = package.refer(outer.outer) if outer else None
            sets[((holder.name if holder else own) + "." + (outer.name if outer else "")).upper()].add(name)
            before = found.get(name)
            if before is None or not before["hits"] and one["hits"]:
                found[name] = one
    out, missing = {}, []
    for number, name in sorted(numbers.items(), key=lambda row: int(row[0])):
        one = found.get(name.upper())
        if one is None:
            missing.append(name)
            continue
        out[number] = {"name": name, **one}
    known = {name.upper() for name in numbers.values()}
    attacks = {key: sorted(n for n in names if n in known) for key, names in sets.items()}
    with open(os.path.join(WORLD, "animations.json"), "w", encoding="utf-8", newline="\n") as file:
        file.write('{\n "about": "Animations by number: how long they are, when their hits land, and when the next button of a combo counts, in seconds. sets: which of them each set has. Made by tools/animations.py.",\n "animations": {\n')
        file.write(",\n".join("  %s: %s" % (json.dumps(k), json.dumps(v)) for k, v in out.items()))
        file.write('\n },\n "sets": {\n')
        file.write(",\n".join("  %s: %s" % (json.dumps(k), json.dumps(v)) for k, v in sorted(attacks.items()) if v))
        file.write("\n }\n}\n")
    hits = sum(1 for one in out.values() if one["hits"])
    print("%d animations have a number, %d of them are in the files, %d say when they hit; %d sets; problems %s" % (len(numbers), len(out), hits, len(attacks), bad.most_common(4)))
    print("not in the files:", len(missing), missing[:20])


if __name__ == "__main__":
    main()
