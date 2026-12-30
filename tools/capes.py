"""What the characters of the game wear besides their body: capes, coat tails, skirts, wings (rebirth/server/world/capes.json).

    python tools/capes.py            looks through DCUO's own files and writes the list
    python tools/capes.py NAME ...   says what characters with that in their name get, and why

The list of bodies the official server sends says nothing of them: it put them on one by one, and the recordings only show four who
wore one. But the files say whose they are. A piece is a DCAppearanceItemDefinition with a mesh; it stands in the file of the
character, or in one of its own (IconicBackRobin) with a mesh that has the character's number (CHRNPCICOHER161_CAPE).
Written are only names. {model: [[piece, a word its look has to have or ""], ...]}, the usual one first.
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

WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
FOLDERS = [r"NPC", r"GEARGROUP\BACK", r"GEARGROUP\WINGS"]
CODE = re.compile(r"CHRNPC(ICOHER|ICOVIL|ICOASC|ICOFAC[A-Z]+|GOONG|PET|CUS)(\d+)")
# What hangs on somebody, and what only burns, shines or is held.
HANGS = ("CAPE", "CLOTH", "SKIRT", "COAT", "TRENCH", "CLOAK", "TAIL", "WING", "DRESS", "LOIN", "BACK", "ROBE", "JACKET", "CHAIN", "SCARF")
NOT = ("AURA", "EYES", "RING", "_FX", "FX_", "FLAME", "TRINKET", "SWORD", "WEAPON", "DAGGER", "BLADE", "WHIP", "GLOVE", "HAIR", "HELMET", "DECAL", "THRUSTER", "GLYPH", "SYMBOL", "CHEST", "HAUNTED", "FACE", "BLACKHOLE")
# Looks that are not the usual one: a piece with such a word is only for a body whose skin or model has it too.
SPECIAL = ("DEEPWATER", "V2", "BLING", "SUPERMAN", "BATMAN", "WW", "EVIL", "NIGHTMARE", "HOLOGRAM", "HOLO", "ILLUSION", "GHOSTLY", "GHOST", "STONE", "STATUE", "SPECTRAL", "METAL", "CURSED", "RED_LANTERN", "BLUE_LANTERN", "VIOLETLIGHT", "VIOLET", "POWERED", "BLOODY", "ZOMBIE", "EMBER", "CONSTRUCT", "GOON", "GIANT", "PURPLE", "WHITE", "BLACK", "RAGE", "UV", "ULTRAVIOLET", "RED", "BLUE", "GREY", "UNDEAD", "BOSS")


# Pieces that only say by their name whose they are, or that several could wear: those of these characters.
THEIRS = {
    "ICOHER101": ["ICONICBACKSUPERMAN", "ICONICBACKSUPERMANEVIL"], "ICOHER111": ["ICONICBACKBATWOMAN"], "ICOVIL113": ["ICONICBACKBATGIRL"], "ICOHER116": ["ICONICBACKETRIGAN"], "ICOHER121": ["ICONICBACKETRIGAN"],
    "ICOHER123": ["ICONICBACKFATE"], "ICOHER159": ["ICONICBACKRAVEN"], "ICOHER161": ["ICONICBACKROBIN", "ICONICBACKROBIN_HOLO"], "ICOHER176": ["ICONICBACKZATANNA"], "ICOHER182": ["ICONICBACKBATMAN", "CHRNPCICOHER182_V2_CAPE", "CHRNPCICOHER182_V2_UV_CAPE"],
    "ICOHER223": ["ICONICBACKCLASSICBATMAN"], "ICOHER226": ["ICONICBACKMODERNBATMAN"], "ICOHER234": ["ICONICBACKREBIRTHBATMAN"], "ICOHER255": ["ICONICBACKSUPERMANREBORN", "ICONICBACKSUPERMANREBORNUV"], "ICOVIL127": ["ICONICBACKDOCTORLIGHT"],
    "ICOVIL125": ["BCKICONICDEATHSTROKESWORD", "BCKICONICDEATHSTROKESWORDHOLOGRAM"], "ICOFACGEN00114": ["DIASPORAN_CAPE"],
    "ICOVIL133": ["GRODD_CAPE", "GRODD_VIOLETLIGHT_CAPE", "GRODD_CAPE_NIGHTMARE"], "ICOVIL169": ["ICONICBACKBIZARRO"], "ICOVIL201": ["RASALGHUL", "RASALGHUL_ILLUSION"], "ICOVIL250": ["ICONICBACKHANKHENSHAW"], "ICOVIL262": ["ICONICBACKARES"],
    "ICOVIL278": ["ICONICBACKOWLMAN"], "ICOVIL281": ["ICONICBACKULTRAMAN"], "ICOVIL285": ["ICONICBACKXADU"],
}


class Whole(Package):
    def refer(self, number):
        return self.imports[-number - 1][0] if number < 0 else super().refer(number)


def meshes(package, thing):
    """The meshes a piece is made of, or the cloth, and whether it is one that blows in the wind."""
    for skip in (4, 8, 0, 12):
        try:
            said = package.tagged(thing.at + skip, thing.at + thing.size)[0]
        except (ValueError, IndexError, struct.error):
            continue
        if said:
            break
    else:
        return [], False
    out = []
    for value in said.values():
        if isinstance(value, tuple) and len(value) == 2 and isinstance(value[1], bytes):
            data = value[1]
            # A structure: name, sort, size and the value of each.
            at = 0
            while at + 24 <= len(data):
                index, number, kind, _, size, _ = struct.unpack_from("<6i", data, at)
                if not 0 <= index < len(package.names) or package.names[index].upper() == "NONE" or not 0 <= kind < len(package.names):
                    break
                if package.names[kind] == "ObjectProperty" and size == 4:
                    out.append(package.refer(struct.unpack_from("<i", data, at + 24)[0]))
                at += 24 + size
        elif not isinstance(value, (int, float, bool, tuple, bytes)):
            out.append(value)
    return sorted({(one if isinstance(one, str) else one.name).upper() for one in out if one is not None and (isinstance(one, str) or one.kind in ("SkeletalMesh", "DCHavokClothSetupData"))}), "ClothData" in said


def look(path):
    try:
        package = Whole(path)
    except Exception:
        return []
    file = os.path.basename(path)[:-4].upper()
    return [(file, thing.name.upper(), *meshes(package, thing)) for thing in package.objects if thing.kind == "DCAppearanceItemDefinition"]


def special(words):
    """The special words in something, the longest first and none inside of another."""
    out = []
    for word in sorted(SPECIAL, key=len, reverse=True):
        if word in words:
            out.append(word)
            words = words.replace(word, "|")
    return out


def main():
    with gzip.open(os.path.join(WORLD, "baked", "cast.json.gz"), "rt", encoding="utf-8") as file:
        cast = json.load(file)
    with open(os.path.join(WORLD, "cast-names.json"), encoding="utf-8") as file:
        names = json.load(file)
    jobs = [path for folder in FOLDERS for path in glob.glob(os.path.join(COOKED, "CHARACTER", folder, "**", "*.UPK"), recursive=True)]
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        pieces = [piece for some in pool.map(look, jobs, chunksize=32) for piece in some]
    everywhere = {name: file for file, name, _, _ in sorted(pieces, reverse=True)}
    of = collections.defaultdict(list)
    for file, name, has, cloth in pieces:
        whose = CODE.search(file)
        shape = [CODE.sub("", mesh) for mesh in has]
        if not cloth and (any(word in name for word in NOT) or not any(word in name for word in HANGS) and not any(word in mesh for mesh in shape for word in HANGS + ("EQPBCK",))):
            continue
        for code in {whose[0]} if whose else {code[0] for code in map(CODE.search, has) if code}:
            of[code].append((file, name))
    out, why = {}, {}
    for number, model in enumerate(cast["models"]):
        code = CODE.search(model.upper())
        if not code or str(number) not in names:
            continue
        some = sorted(set(of.get(code[0], [])))
        known = THEIRS.get(code[0][len("CHRNPC"):])
        if known:
            some = [(everywhere[name], name) for name in known]
        # One of a sort: a cape and a skirt, but never two capes. The usual one first, and those for a special look after it.
        groups = collections.defaultdict(list)
        for file, name in some:
            groups["CAPE" if known else next((word for word in HANGS if word in CODE.sub("", name)), "")].append((file, name))
        chosen = []
        for _, those in sorted(groups.items()):
            words = {name: special(CODE.sub("", name)) for _, name in those}
            those = those if known else sorted(those, key=lambda one: (len(words[one[1]]), len(one[1]), one))
            usual = words[those[0][1]]
            for n, (file, name) in enumerate(those):
                more = [word for word in words[name] if word not in usual]
                if n == 0 or more and more[0] not in [one[1] for one in chosen[-n:]]:
                    chosen.append(["%s.%s" % (file, name), more[0] if n else ""])
        if chosen:
            out[str(number)] = chosen
            why[number] = (names[str(number)][0], model, chosen)
    if sys.argv[1:]:
        for number, (name, model, chosen) in why.items():
            if any(word.lower() in name.lower() or word == str(number) for word in sys.argv[1:]):
                print(number, name, model, chosen)
        return
    with open(os.path.join(WORLD, "capes.json"), "w", encoding="utf-8", newline="\n") as file:
        json.dump(out, file, indent=0)
    print("%d pieces looked at; %d characters wear something" % (len(pieces), len(out)))


if __name__ == "__main__":
    main()
