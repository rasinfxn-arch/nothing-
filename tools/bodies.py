"""Makes server/world/wardrobe-bodies.json: which file of the game each style of wardrobe.json is for the other bodies.

    python tools/bodies.py

The game has nearly every piece once for each of its six builds, in files whose names end differently. wardrobe.json has
the male Striker's. For each other build: how its files end, the pieces that are named in some other way, and the ones it
does not have. Reads only tables of contents, like tools/wardrobe.py.
"""
import collections
import concurrent.futures
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from wardrobe import GEAR, PLACES, WORLD, contents  # noqa: E402

# The number of each build in the creator, how its files usually end, and how else they do.
BUILDS = {
    25006: ("THG", r"MALETHUG|THUGMALE|MALTHG|THGMAL|THUG|THG"), 25010: ("ACR", r"MALEACROBAT|ACROBATMALE|MALACR|ACRMAL|ACROBAT|ACRO|ACR"),
    29328: ("MON", r"FEMALEMONARCH|MONARCHFEMALE|FEMMON|MONFEM|MONARCH|MON"), 103709: ("SPR", r"FEMALESPRITE|SPRITEFEMALE|FEMSPR|SPRFEM|SPRITE|SPR"),
    103710: ("MES", r"FEMALEMESA|MESAFEMALE|FEMMES|MESFEM|MESMERIZER|MESA|MES"),
}
STRIKER = r"MALESTRIKER|STRIKERMALE|MALSTR|STRMAL|STKMALE|STKMAL|STRKMAL|STRKM|MALSTK|STRIKER|STRK|STK|STR"


def base(name, ends):
    """The file's name without the part that says for whom it is; numbers after that part stay."""
    found = re.match(r"(.*?)(?:%s)(\d*)$" % ends, name)
    return found.group(1) + "#" + found.group(2) if found else None


def piece(path):
    """What there is to wear in a file: the names of its pieces."""
    try:
        return [name for kind, name, outer in contents(path) if outer == 0 and kind == "DCAppearanceItemDefinition"]
    except (ValueError, OSError):
        return []


def main():
    styles = json.load(open(os.path.join(WORLD, "wardrobe.json"), encoding="utf-8"))["styles"]
    files = {}
    for folder in PLACES:
        for place, _, names in os.walk(os.path.join(GEAR, folder)):
            for name in names:
                if name.upper().endswith(".UPK"):
                    files[os.path.splitext(name)[0].upper()] = os.path.join(place, name)
    wanted = {}
    for family, (_, ends) in BUILDS.items():
        index = {}
        for name in files:
            key = base(name, ends)
            if key:
                index.setdefault(key, name)
        for style in styles:
            key = base(style[2].split(".")[0].upper(), STRIKER)
            if key and key in index:
                wanted[family, style[0]] = index[key]
    paths = sorted(set(wanted.values()))
    with concurrent.futures.ProcessPoolExecutor(6) as pool:
        inside = dict(zip(paths, pool.map(piece, (files[name] for name in paths), chunksize=200)))
    out = {}
    for family, (end, _) in BUILDS.items():
        differs, lacks, everybodys = {}, [], 0
        for style in styles:
            package, _, name = style[2].partition(".")
            there = wanted.get((family, style[0]))
            pieces = inside.get(there, [])
            if not there and base(package.upper(), STRIKER) is None:
                everybodys += 1             # nothing in its name says that it is a Striker's
                continue
            if not pieces:
                lacks.append(style[0])
                continue
            usual = (re.sub("(?i)STK$", end, package) + "." + re.sub("(?i)STK$", end, name)).upper()
            mesh = os.path.splitext(os.path.basename(files[there]))[0] + "." + next((one for one in pieces if (there + "." + one).upper() == usual), pieces[0])
            if mesh.upper() != usual:
                differs[str(style[0])] = mesh
        out[str(family)] = {"end": end, "differs": differs, "lacks": lacks}
        print("%s: %d pieces by rule, %d named differently, %d not there, %d for everybody" % (end, len(styles) - len(differs) - len(lacks) - everybodys, len(differs), len(lacks), everybodys))
        print("   like", list(differs.values())[:4], "lacks", [style[2].split(".")[0] for style in styles if style[0] in set(lacks[:400])][:6])
    with open(os.path.join(WORLD, "wardrobe-bodies.json"), "w", encoding="utf-8", newline="\n") as file:
        json.dump(out, file, indent=0)
        file.write("\n")


if __name__ == "__main__":
    main()
