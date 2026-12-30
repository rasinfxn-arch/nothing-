"""Makes server/world/cast-names.json: a name to read and a group for every character model of the game, and whether it
is built like a person.

    python tools/cast.py

The game's own list of bodies (which model, skin, size and animations each has) comes from the official server at login;
`dcuo-world bake WORLD cast` writes it to baked/cast.json.gz. Models have numbers instead of names. This reads the tables
of contents of the installed game's packages, whose textures and skins often say who it is. Nothing else is read or copied.
"""
import collections
import gzip
import json
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORLD = os.path.join(HERE, "rebirth", "server", "world")
COOKED = r"C:\Program Files (x86)\Steam\steamapps\common\DC Universe Online\UNREAL3\DCGAME\COOKEDPC"
# What the groups of the game's files are, where the names inside them make it clear.
GROUPS = {
    "ICOHER": "Heroes", "ICOVIL": "Villains", "ICOASC": "Allies and Others", "GOONG": "Goons", "PET": "Pets and Sidekicks",
    "BRAIN": "Brainiac's Army", "AMA": "Amazons", "TRI": "Trigon's Minions", "FOS": "Fortress of Solitude", "RLN": "Red Lanterns", "PAX": "Paradox", "ATL": "Atlantis", "SC": "Sinestro Corps",
    "FEL": "Felines", "GL": "Green Lanterns", "STR": "S.T.A.R. Labs", "CIR": "Circe's Beasts", "GOR": "Gorillas", "WAT": "Watchtower", "HAT": "Mad Hatter", "OOL": "Oolong Island", "THN": "Thanagar",
    "LEX": "LexCorp", "LOA": "League of Assassins", "ACE": "Ace Chemicals", "KAN": "Kahndaq", "MET": "Police", "FRZ": "Freeze's Gang", "STW": "Steelworks", "QWD": "Qward", "SSC": "Star Sapphires",
    "ECP": "Eclipso", "HIV": "H.I.V.E.", "OLN": "Orange Lanterns", "IVY": "Ivy's Plants", "WWII": "World War II", "BAT": "Batcave", "WYN": "Wayne Enterprises", "FOR": "Demons and Dregg", "MOG": "Mogo",
    "BLL": "Blood and Lanterns", "PLAY": "Player Look-Alikes", "ARK": "Arkham",
}
# Who some are, by the number of their file: a cape, a coat or a skin in it is called after them.
WHO = {
    "ICOASC103": "Commissioner Gordon",
    "ICOASC104": "Harvey Bullock",
    "ICOFACAMA148": "Poseidon",
    "ICOFACBLL117": "Black Lantern Voivode",
    "ICOFACBLL118": "Ghost Voivode",
    "ICOFACCIR115": "Reaper",
    "ICOFACGEN00113": "Diasporan Boss",
    "ICOFACGEN00114": "Diasporan",
    "ICOFACRLN107": "Red Lantern Supergirl",
    "ICOHER101": "Superman (Classic)",
    "ICOHER115": "Captain Atom",
    "ICOHER121": "Etrigan",
    "ICOHER123": "Doctor Fate",
    "ICOHER131": "Alan Scott",
    "ICOHER140": "Huntress",
    "ICOHER145": "Martian Manhunter",
    "ICOHER157": "The Question",
    "ICOHER159": "Raven",
    "ICOHER160": "Red Tornado",
    "ICOHER161": "Robin",
    "ICOHER163": "The Spectre",
    "ICOHER168": "Steel",
    "ICOHER174": "Wonder Woman (Classic)",
    "ICOHER176": "Zatanna",
    "ICOHER182": "Batman",
    "ICOHER183": "Batman Illusion",
    "ICOHER188": "Robin Double",
    "ICOHER193": "Aphrodite",
    "ICOHER194": "Krypto",
    "ICOHER222": "Hippolyta",
    "ICOHER223": "Batman (Classic)",
    "ICOHER224": "Mister Miracle",
    "ICOHER226": "Batman (Modern)",
    "ICOHER234": "Batman (Rebirth)",
    "ICOHER246": "Supergirl",
    "ICOHER249": "Supergirl",
    "ICOHER253": "Hippolyta (Wonder Woman)",
    "ICOHER259": "Damian Wayne",
    "ICOHER261": "Red Robin",
    "ICOHER262": "Batwoman",
    "ICOHER263": "Doctor Fate",
    "ICOHER264": "Zatanna",
    "ICOHER265": "Zatanna (Misted)",
    "ICOHER266": "Shazam",
    "ICOHER267": "John Constantine",
    "ICOHER277": "Huntress",
    "ICOHER281": "Static",
    "ICOHER292": "Tempus Fuginaut",
    "ICOHER294": "Martian Manhunter",
    "ICOHER295": "Miss Martian",
    "ICOHER296": "World Forger",
    "ICOHER297": "Superman (6th Dimension)",
    "ICOHER298": "Wonder Woman (Death Metal)",
    "ICOHER299": "Batman (Death Metal)",
    "ICOHER309": "Batgirl",
    "ICOHER312": "Phantom Stranger",
    "ICOHER315": "Big Barda",
    "ICOHER317": "La Voivode",
    "ICOHER318": "Carol Ferris",
    "ICOHER319": "Zombie Voivode",
    "ICOHER320": "Luzia",
    "ICOHER325": "Luzia",
    "ICOHER327": "Supergirl",
    "ICOHER330": "La Voivode",
    "ICOVIL127": "Doctor Light",
    "ICOVIL169": "Bizarro",
    "ICOVIL173": "Circe",
    "ICOVIL197": "Joker (Future)",
    "ICOVIL201": "Ra's al Ghul",
    "ICOVIL202": "General Zod",
    "ICOVIL216": "Krona",
    "ICOVIL217": "Evil Star",
    "ICOVIL221": "Pied Piper",
    "ICOVIL223": "The Trickster",
    "ICOVIL250": "Hank Henshaw",
    "ICOVIL262": "Ares",
    "ICOVIL264": "Granny Goodness",
    "ICOVIL267": "Stompa",
    "ICOVIL269": "Black Hand",
    "ICOVIL275": "Superwoman",
    "ICOVIL278": "Owlman",
    "ICOVIL281": "Ultraman",
    "ICOVIL282": "Corum Rath",
    "ICOVIL285": "Xa-Du",
    "ICOVIL290": "Mordru",
    "ICOVIL296": "The Merciless",
    "ICOVIL297": "The Drowned",
    "ICOVIL298": "Dark Robin",
    "ICOVIL299": "Barbatos",
    "ICOVIL308": "Brimstone",
    "ICOVIL311": "Wonder Woman (Flashpoint)",
    "ICOVIL313": "Emerald Empress",
    "ICOVIL321": "Cheetah",
    "ICOVIL325": "Perpetua",
    "ICOVIL332": "Black Adam",
    "ICOVIL335": "Neron",
    "ICOVIL342": "General Zod (Cape)",
    "ICOVIL343": "Hecate",
    "ICOVIL347": "Bizarro",
    "ICOVIL350": "Reckoning",
    "ICOVIL353": "Lyssa Drak",
    "ICOVIL357": "Reign",
}
NOISE = re.compile(r"^(D|N|O|M|M2|FX|OP|DIFF|DIFFUSE|DIFFHAIR|NORM|NORMAL|OPACITY|OPAC|MASK|MAT|MATA|MIC|INST|SKMESH|SKELMESH|MESH|V\d*|VAR\w?|VARIANTS?|A|B|C|E|F|G|H|I|J|S|T|L|R|HAIR|HAIREYE|HEAD|BODY|FACE|CAPE|EYES?|SKIN|TINT|NOTINT|TINTABLE|"
                   r"TINTED|DESAT|GLOW|RAMP|HOLO|HOL|ILLUSION|GHOSTLY|TEXTURE|TEX|CLOTH|LIQUID|METAL|GOLDEN|HOUR|CUBEMAP\w*|SIDE|EMISSIVE|SPEC|DUOTONE|DNPC\w*|DGOON\w*|PLAYERGEARFX|GEAR\w*|LOD|WINGS?|MAIN|DETAIL|OCCLUSION|AO|CC|GEN|"
                   r"AURA|PLAYER|ORIGINAL|SIZE|PACKED|FLAT|DEFAULT|BLANK|MALE|FEMALE|FEM|BOTH|CHROME|MARBLE|STATUE|INVISIBLE|ALT|ALTREALITY|BASE|NEW|OLD|TEMP|TEST|COPY|NOISE|TILE|SM|MD|LG|ENV|REFLECT\w*|PANTS|SHIRT|SHOES|SHOULDERS|GLOVES|"
                   r"BOOTS|BELT|CHEST|NOSE|LEGS?|ARMS?|HANDS?|TORSO|HELMET|EMBLEM|LOGO|JACKET|SKIRT|CLOTHES|BROWN|TEETH\w*|FXCON|AND|WITH|THE|NONE|PROPERTY|MATERIAL|INSTANCE|CONSTANT|RGB|TRANS|SKINMASK|SKINB|RESKIN|D?CHRNPC\w*|D?CHRPLA\w*|DCHRPRE|DDSG\w*|SIDED|BASELAMBERT|MATVAR|MATB|SKM|NPC|SPARSE|VEIN\w*|FXENV\w*|FXZOM|HAIRFX|HAIRBOB)$")
COLOURS = {"RED", "BLUE", "GREEN", "YELLOW", "WHITE", "BLACK", "PURPLE", "ORANGE", "INDIGO", "VIOLET", "GREY", "GRAY", "PINK", "GOLD", "SILVER"}
CODE = re.compile(r"^D?CHR(NPC|PLA|CREA|WPN|ANIM?)\w*?\d+[A-Z]?$|^D?(ETEX|TEXT?|MIC|CHRPLA|CHRNPC)\w*\d+$|^D?DSG\w*\d+$|^D?E?PRP?\w*\d+$|^\d+$|MATERIALINSTANCE|^MM?$|^MI$|^SK$")
PERSON = {"PELVIS", "SPINE1", "SPINE2", "SPINE3", "LEFTCLAVICLE", "RIGHTCLAVICLE", "LEFTFOREARM", "RIGHTFOREARM", "LEFTHAND", "RIGHTHAND", "LEFTFOOT", "RIGHTFOOT", "HEAD", "NECK"}


def contents(path):
    """The words of a package, and its objects: (its kind, its name)."""
    with open(path, "rb") as file:
        head = file.read(125)
        tag, _, size = struct.unpack_from("<III", head)
        if tag != 0x9E2A83C1:
            raise ValueError("not a package")
        length = struct.unpack_from("<i", head, 12)[0]
        at = 16 + (length if length >= 0 else -2 * length) + 4
        names, names_at, exports, exports_at, imports, imports_at = struct.unpack_from("<6i", head, at)
        file.seek(0)
        data = file.read(size)
    at, words = names_at, []
    for _ in range(names):
        length = struct.unpack_from("<i", data, at)[0]
        at += 4
        if length < 0:
            words.append(data[at:at - 2 * length].decode("utf-16-le").rstrip("\0"))
            at -= 2 * length
        else:
            words.append(data[at:at + length].decode("latin1").rstrip("\0"))
            at += length
        at += 8
    kinds = [words[struct.unpack_from("<7i", data, imports_at + 28 * n)[5]] for n in range(imports)]
    at, found = exports_at, []
    for _ in range(exports):
        kind, _, _, index, _, _ = struct.unpack_from("<6i", data, at)
        nets = struct.unpack_from("<i", data, at + 44)[0]
        at += 48 + 4 * nets + 20
        found.append((kinds[-kind - 1] if kind < 0 else "", words[index]))
    return words, found


def phrase(name):
    """What a name of the game's artists says, without what every name says."""
    words = [w for w in re.split(r"[_\s\-]+", re.sub(r"(?<=[a-z])(?=[A-Z])", "_", name).upper()) if w]
    kept = [re.sub(r"\d+$", "", w) for w in words if not CODE.search(w)]
    kept = [w for w in kept if len(w) > 2 and not NOISE.match(w)]
    return [w for w in kept if w not in COLOURS], [w for w in kept if w in COLOURS]


def nice(words):
    return " ".join(w.capitalize() for w in words)[:34]


def main():
    cast = json.loads(gzip.open(os.path.join(WORLD, "baked", "cast.json.gz")).read())
    seen = cast["seen"]
    files = {}
    for base, _, names in os.walk(COOKED):
        if "\\MAPS" not in base:
            files.update((n[:-4].upper(), os.path.join(base, n)) for n in names if n.upper().endswith(".UPK"))
    # Names the official server gave to bodies in the recordings.
    told = collections.defaultdict(collections.Counter)
    for body in cast["bodies"]:
        for name in seen.get(str(body[0]), {}).get("names", []):
            told[body[1]][name] += 1
    out, missing, count = {}, 0, collections.Counter()
    read = {}
    for index, model in enumerate(cast["models"]):
        package, _, mesh = model.partition(".")
        path = files.get(package.upper())
        if not path:
            missing += 1
            continue
        if package not in read:
            read[package] = contents(path)
        words, objects = read[package]
        code = re.match(r"D?CHRNPCICOFAC([A-Z]+)\d|D?CHRNPC(ICO[A-Z]{3}|GOONG|PET|GEN[A-Z]*|CUS[A-Z]*|ACC)\d|D?CHR(PLASHP|CREA)", package.upper())
        code = next((g for g in code.groups() if g), "") if code else ""
        group = GROUPS.get(code) or {"PLASHP": "Shapeshift Forms", "CREA": "Animals"}.get(code) or ("Townspeople and Staff" if code[:3] in ("GEN", "CUS") else "More Factions" if code else "Machines and Things")
        person = len(PERSON & {w.upper() for w in words}) >= 12
        # The skins and textures vote; the model's own name comes on top.
        votes = collections.Counter()
        for kind, name in objects:
            if kind in ("Texture2D", "MaterialInstanceConstant", "Material"):
                said, _ = phrase(name)
                if said:
                    votes[" ".join(said[:3])] += 1
        own, tint = phrase(mesh)
        number = re.search(r"\d+", package)
        number = number.group().lstrip("0") if number else ""
        who = WHO.get(re.sub(r"^D?CHRNPC", "", package.upper()))
        if told[index]:
            name, sure = told[index].most_common(1)[0][0], 2
        elif who:
            name, sure = who, 2
        elif votes or own:
            # The shortest of the most voted ones is the name; the longer ones say which part of it.
            best = max(votes.items(), key=lambda v: (v[1], -len(v[0])))[0].split() if votes else []
            name, sure = nice(best + [w for w in own if w not in best]), 1
        else:
            name, sure = {"Heroes": "Hero", "Villains": "Villain", "Goons": "Goon", "Pets and Sidekicks": "Pet", "Allies and Others": "Ally"}.get(group, code.capitalize() or package.title()), 0
        extra = nice(tint + [w for w in re.split(r"_", mesh.upper()) if w in ("HOLO", "ILLUSION", "STATUE", "WINGS", "GHOSTLY", "HAIR", "AURA")])
        label = " ".join(x for x in (name, extra, number if sure < 2 else "") if x)
        out[str(index)] = [label[:44], group, int(person), sure]
        count[(group, sure)] += 1
    # Several models can share a name: they get letters.
    same = collections.defaultdict(list)
    for one in out.values():
        same[(one[0], one[1])].append(one)
    for all in same.values():
        for n, one in enumerate(all[1:], 1):
            one[0] += " " + (chr(65 + n) if n < 26 else str(n + 1))
    with open(os.path.join(WORLD, "cast-names.json"), "w", encoding="utf-8", newline="\n") as file:
        file.write("{\n" + ",\n".join(' "%s": %s' % (k, json.dumps(v)) for k, v in out.items()) + "\n}\n")
    print(len(out), "models named,", missing, "have no file here;", sum(v[2] for v in out.values()), "are built like a person")
    for group in sorted({g for g, _ in count}):
        print("  %-26s sure %3d, from files %3d, only a number %3d" % (group, count[group, 2], count[group, 1], count[group, 0]))
    if "--show" in sys.argv:
        names = collections.defaultdict(list)
        for v in out.values():
            names[v[1]].append(v[0])
        for group, all in sorted(names.items()):
            print(group, "|", ", ".join(sorted(all)[::max(1, len(all) // 26)]))


if __name__ == "__main__":
    main()
