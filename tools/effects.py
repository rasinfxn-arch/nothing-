"""How long DCUO's effects last (rebirth/server/world/effects.json): those that go on until somebody stops them.

    python tools/effects.py        looks at every effect the server's code and lists name
    python tools/effects.py NAME ...     says what these are made of

An effect is a group of parts (DCFXGroup, DCFX). A part with a duration ends by itself, and so does one whose particles come only so
many times; one with neither goes on for ever. The server stops those itself (rebirth/crates/server/src/entity_cast.rs).
"""
import collections
import concurrent.futures
import glob
import gzip
import json
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import COOKED, Package  # noqa: E402

# {effect: [[particle system, seconds or 0, whether its particles go on for ever]]} of packages that stand in no file of their own, as the
# running game has them.
with open(os.path.join(HERE, "effects_elsewhere.json"), encoding="utf-8") as file:
    ELSEWHERE = json.load(file)
ROOT = os.path.join(os.path.dirname(HERE), "rebirth")
WORLD = os.path.join(ROOT, "server", "world")
NAMED = re.compile(r"\b((?:DCFX)?[A-Z][A-Z0-9_]+[0-9A-Z])\.([A-Z][A-Z0-9_]{3,})\b")


def values(package, thing):
    for skip in (4, 8, 0, 12):
        try:
            found = package.tagged(thing.at + skip, thing.at + thing.size)[0]
        except (ValueError, IndexError, struct.error):
            continue
        if found:
            return found
    return {}


def loops(package, system):
    """Whether something of a particle system goes on for ever. None: it is in another package."""
    if system is None:
        return None
    # What belongs to it stands before or after it in the file; every emitter's first level says how often it comes.
    listed = values(package, system).get("Emitters")
    if not isinstance(listed, tuple):
        return None
    for number in struct.unpack_from("<%di" % listed[0], package.data, listed[1]):
        emitter = package.refer(number)
        levels = values(package, emitter).get("LODLevels") if emitter else None
        if not isinstance(levels, tuple) or not levels[0]:
            continue
        level = package.refer(struct.unpack_from("<i", package.data, levels[1])[0])
        level = values(package, level) if level else {}
        needed = values(package, level["RequiredModule"]) if level.get("RequiredModule") else {}
        if level.get("bEnabled", True) and needed.get("EmitterLoops", 0) == 0:
            return True
    return False


def group(package, thing):
    """[(delay, duration or None, whether its particles go on for ever)] of the parts of an effect."""
    listed = values(package, thing).get("FXList")
    if not isinstance(listed, tuple):
        return []
    out = []
    for number in struct.unpack_from("<%di" % listed[0], package.data, listed[1]):
        part = package.refer(number)
        if part is None:
            continue
        said = values(package, part)
        out.append((round(said.get("StartDelay", 0.0), 2), said.get("Duration"), loops(package, said.get("ParticleSystemTemplate"))))
    return out


def look(path, wanted):
    try:
        package = Package(path)
    except Exception:
        return {}
    return {thing.name.upper(): group(package, thing) for thing in package.objects if thing.kind == "DCFXGroup" and (not wanted or thing.name.upper() in wanted)}


def named():
    """{package: the effects of it} that our own code and lists name."""
    out = collections.defaultdict(set)
    for path in glob.glob(os.path.join(ROOT, "crates", "**", "src", "*.rs"), recursive=True) + glob.glob(os.path.join(WORLD, "*.json")) + glob.glob(os.path.join(WORLD, "baked", "area-casts.json.gz")):
        with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8", errors="replace") as file:
            for package, effect in NAMED.findall(file.read().upper()):
                out[package if package.startswith("DCFX") else "DCFX" + package].add(effect)
    return out


def main():
    files = {os.path.basename(path).upper()[:-4]: path for path in glob.glob(os.path.join(COOKED, "DCFXGROUPS", "**", "*.UPK"), recursive=True)}
    wanted = collections.defaultdict(set)
    if sys.argv[1:]:
        for name in sys.argv[1:]:
            package, effect = name.upper().split(".")
            wanted[package if package.startswith("DCFX") else "DCFX" + package].add(effect)
    else:
        wanted = named()
    jobs = [(files[package], effects) for package, effects in wanted.items() if package in files]
    with concurrent.futures.ProcessPoolExecutor(5) as pool:
        found = {(os.path.basename(path).upper()[:-4], effect): parts for (path, _), some in zip(jobs, pool.map(look, *zip(*jobs))) for effect, parts in some.items()}
    elsewhere = {tuple(name.split(".")): [(0.0, part[1] or None, part[2]) for part in parts] for name, parts in ELSEWHERE.items()}
    found.update({one: parts for one, parts in elsewhere.items() if one[1] in wanted.get(one[0], ())})
    never = {}
    for (package, effect), parts in sorted(found.items()):
        # Without a duration it ends when its particles do.
        endless = [part for part in parts if not part[1] and part[2] is not False]
        if sys.argv[1:]:
            print(package, effect, "ENDLESS" if endless else "ends", parts)
        if endless:
            never[package + "." + effect] = 1
    print("%d effects looked at, %d of them go on until they are stopped" % (len(found), len(never)))
    if not sys.argv[1:]:
        with open(os.path.join(WORLD, "effects.json"), "w", encoding="utf-8", newline="\n") as file:
            json.dump(sorted(never), file, indent=1)


if __name__ == "__main__":
    main()
