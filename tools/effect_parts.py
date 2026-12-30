"""What the effects of the heroes' abilities are made of (rebirth/server/world/effect-parts.json): the names of their particle systems.

    python tools/effect_parts.py            after own-powers.json or the baked area-casts.json.gz has changed
    python tools/effect_parts.py NAME ...   says it of these

When an ability is over, some of what it showed would hang there for up to ten more seconds. The server says which particles that
are, by these names, and the game's layer puts them out (rebirth/crates/ingame/src/embers.rs).
"""
import collections
import concurrent.futures
import glob
import gzip
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from effects import ELSEWHERE, NAMED, WORLD, values  # noqa: E402
from package import COOKED, Package  # noqa: E402


class Elsewhere(str):
    """The name of something in another package."""


class Whole(Package):
    def refer(self, number):
        return Elsewhere(self.imports[-number - 1][0]) if number < 0 else super().refer(number)


def systems(package, thing, deep=0):
    """All particle systems in an effect, also in effects it is made of."""
    out, listed = [], values(package, thing).get("FXList")
    if isinstance(listed, tuple):
        for number in struct.unpack_from("<%di" % listed[0], package.data, listed[1]):
            part = package.refer(number)
            if part is None or isinstance(part, Elsewhere):
                continue
            system = values(package, part).get("ParticleSystemTemplate")
            if system is not None:
                out.append((system if isinstance(system, str) else system.name).upper())
            elif deep < 3:
                out += systems(package, part, deep + 1)
    return out


def look(path, wanted):
    try:
        package = Whole(path)
    except Exception:
        return {}
    return {thing.name.upper(): sorted(set(systems(package, thing))) for thing in package.objects if thing.kind == "DCFXGroup" and thing.name.upper() in wanted}


def main():
    files = {os.path.basename(path).upper()[:-4]: path for path in glob.glob(os.path.join(COOKED, "DCFXGROUPS", "**", "*.UPK"), recursive=True)}
    wanted = collections.defaultdict(set)
    if sys.argv[1:]:
        said = " ".join(sys.argv[1:]).upper()
    else:
        with open(os.path.join(WORLD, "own-powers.json"), encoding="utf-8") as own, gzip.open(os.path.join(WORLD, "baked", "area-casts.json.gz"), "rt", encoding="utf-8") as casts:
            said = (own.read() + casts.read()).upper()
    for package, effect in NAMED.findall(said):
        wanted[package if package.startswith("DCFX") else "DCFX" + package].add(effect)
    jobs = [(files[package], effects) for package, effects in wanted.items() if package in files]
    with concurrent.futures.ProcessPoolExecutor(5) as pool:
        out = {os.path.basename(path).upper()[:-4] + "." + effect: names for (path, _), some in zip(jobs, pool.map(look, *zip(*jobs))) for effect, names in some.items() if names}
    out.update({name: sorted({part[0] for part in parts}) for name, parts in ELSEWHERE.items() if name.split(".")[1] in wanted.get(name.split(".")[0], ())})
    if sys.argv[1:]:
        print("\n".join("%s: %s" % one for one in sorted(out.items())))
        return
    with open(os.path.join(WORLD, "effect-parts.json"), "w", encoding="utf-8", newline="\n") as file:
        json.dump(dict(sorted(out.items())), file, indent=0)
    print("%d effects, %d particle systems" % (len(out), len({name for names in out.values() for name in names})))


if __name__ == "__main__":
    main()
