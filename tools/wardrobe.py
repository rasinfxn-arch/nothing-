"""Makes server/world/wardrobe.json: every piece of clothing in the installed game that fits one build of body.

    python tools/wardrobe.py [--check]

Reads only the tables of contents of the game's own packages (which objects are in them). No model, texture or other
content is read or copied: the list holds names, and the game loads the pieces from its own files as always.
Numbers of styles the official server is known to use are kept; the others get numbers of our own.
"""
import collections
import json
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORLD = os.path.join(HERE, "rebirth", "server", "world")
GEAR = r"C:\Program Files (x86)\Steam\steamapps\common\DC Universe Online\UNREAL3\DCGAME\COOKEDPC\CHARACTER\GEARGROUP"
# Which place on the body each folder of the game is for.
PLACES = {"HAIR": 3, "HELMET": 5, "FACE": 6, "SHOULDERS": 8, "EMBLEM": 9, "HANDS": 10, "WAIST": 11, "FEET": 12, "SHIRT": 14, "PANTS": 15, "BACK": 16, "WINGS": 16, "SKIN": 19, "TRINKETS": 7}
# The build of the hero: male, the size the game calls Striker. Its pieces end like this; other builds end otherwise.
FITS = re.compile(r"(MALESTRIKER|STRIKERMALE|MALSTR|STRMAL|STKMALE|STKMAL|STRKMAL|STRKM|MALSTK|STRIKER|STRK|STK|STR)$")
OTHERS = re.compile(r"(FEMMON|MONFEM|FEMMES|MESFEM|FEMSPR|SPRFEM|MALACR|ACRMAL|MALTHG|THGMAL|ACROBAT|ACRO|ACR|SPRITE|SPR|THUG|THG|MONFEMALE|MON|MESMERIZER|MESA|MES|FEMALE|FEM)$")
FIRST_OF_OURS = 1_900_000_000
# The capes of DCUO's own heroes and villains, which every hero can wear too: their packages and names.
FIRST_FAMOUS = 1_940_000_000
FAMOUS = [
    ("SUPERMANREBORN", "Superman's Cape"), ("SUPERMAN", "Superman's Cape (Classic)"), ("SUPERMANEVIL", "Superman's Cape (Evil)"),
    ("BATMAN", "Batman's Cape"), ("CLASSICBATMAN", "Batman's Cape (Classic)"), ("MODERNBATMAN", "Batman's Cape (Modern)"), ("REBIRTHBATMAN", "Batman's Cape (Rebirth)"),
    ("ROBIN", "Robin's Cape"), ("SUPERGIRLSHOW", "Supergirl's Cape"), ("SUPERGIRLBS", "Supergirl's Cape (Short)"), ("BIZARRO", "Bizarro's Cape"), ("ULTRAMAN", "Ultraman's Cape"),
    ("OWLMAN", "Owlman's Cape"), ("RAVEN", "Raven's Cape"), ("ALANSCOTT", "Alan Scott's Cape"), ("FATE", "Doctor Fate's Cape"), ("MISTERMIRACLE", "Mister Miracle's Cape"),
    ("HANKHENSHAW", "Hank Henshaw's Cape"), ("REDTORNADO", "Red Tornado's Cape"), ("ARES", "Ares's Cape"), ("ETRIGAN", "Etrigan's Cape"), ("DOCTORLIGHT", "Doctor Light's Cape"),
]
# Things from the TRINKETS folder that hang on the body instead of glowing around it.
ACCESSORY = 4


def contents(path):
    """The objects of a package: (its kind, its name)."""
    with open(path, "rb") as file:
        head = file.read(125)
        tag, version, size = struct.unpack_from("<III", head)
        if tag != 0x9E2A83C1:
            raise ValueError("not a package")
        at = 12
        length = struct.unpack_from("<i", head, at)[0]
        at += 4 + (length if length >= 0 else -2 * length) + 4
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
    if at != imports_at:
        raise ValueError("names end at %d, not %d" % (at, imports_at))

    def name(index, number):
        return words[index] + ("_%d" % (number - 1) if number > 0 else "")

    kinds = []
    for n in range(imports):
        _, _, _, _, _, index, number = struct.unpack_from("<7i", data, imports_at + 28 * n)
        kinds.append(name(index, number))
    at, found = exports_at, []
    for _ in range(exports):
        kind, _, outer, index, number, _ = struct.unpack_from("<6i", data, at)
        at += 24 + 8 + 4 + 4 + 4
        nets = struct.unpack_from("<i", data, at)[0]
        at += 4 + 4 * nets + 16 + 4
        found.append((kinds[-kind - 1] if kind < 0 else "", name(index, number), outer))
    return found


# Which weapon a file is for, by the words in its name; the first that fits counts. `both`: one for each hand.
WEAPONS = [
    (1479215, "Shield", False, r"SHIELD"),
    (3314, "Bow", False, r"BOW(?!L|IE)|CROSSB1"),
    (3315, "Dual Pistol", True, r"PISTOL|COLT|DPSTL|REVOLVER|SMG|DUALPIS|MACHINEGUN01"),
    (9111, "Rifle", False, r"RIFLE|SHOTGUN|MACHINEGUN|TOMMY|AK47|MINIGUN|LAUNCHER|RAILGUN|SNIPER|GUN$"),
    (503870, "Hand Blast", False, r"HANDBLAST|BLSTR|GAUNTLET|HANDCANNON|BLASTER"),
    (17740, "Brawling", False, r"BRAWL|BRWLR|FIST|KNUCKLE"),
    (2336, "Martial Arts", True, r"MARTIAL|KATAR|CLAW|MARTL|TALON|OPENHAND|MRTL"),
    (4521, "Staff", False, r"STAFF|SPEAR|TRIDENT|SCYTHE|STF|POLE|HALBERD|ROD\d"),
    (3316, "Dual Wield", True, r"DUAL|ESCRIMA|^DW|BATON|SAI|TONFA|KNIFE|DAGGER|SMALL$|SM$"),
    (3312, "Two-Handed", False, r"2H|2HAND|TWOHA|HAMMER|GREAT|MAUL|BATTLEAXE|BIG$|MALLET"),
    (4498, "One-Handed", False, r"1H|ONEHA|SWORD|MACE|AXE|ROD|BAT$|CLUB|WRENCH|CANE|MACHETE"),
]
FIRST_LOOK = 1_950_000_000
BARE_HAND = ["DWEAPONHANDEMPTY.WEAPONHANDEMPTY", "DWEAPONHANDEMPTY.WEAPONHANDEMPTY"]
# What the hero of the creator holds with each weapon.
USUAL = {1479215: "DWEAPONSHIELDEMBLEM", 3314: "DWEAPONBOWVIR", 3315: "DWEAPONCOLT45VIR", 9111: "DWEAPONAK47VIR", 4521: "DWEAPONROBINSTAFFVIR", 3316: "DWEAPONESCRIMASTICKVIR", 3312: "DWEAPON2HAHISAXE001VIR", 4498: "DWEAPON1HAHISAXE003VIR",
         2336: "DWEAPONHANDEMPTY", 17740: "DWEAPONHANDEMPTY", 503870: "DWEAPONHANDEMPTY"}


def weapon_name(plain):
    """A name to read, from the part of the file's name that says which one it is."""
    words = FITS.sub("", re.sub(r"_?(VFX|SMALL|SM)$", "", plain.replace("_", " ")).strip())
    words = re.sub(r"^\dH(?=[A-Z]{3})|BRAWLING|BRWLR|MARTIALARTS?|MARTIAL|[12]?HANDED|DUALWIELD|ONEHAND(ED)?|TWOHAND(ED)?|HANDBLAST(ER)?|BLSTR|BRAWL|WEAPON|WPN|PLAYER|OPENHAND|VIR$", " ", words)
    words = re.sub(r"(SHIELD|STAFF|LONGBOW|CROSSBOW|BOW(?!IE)|PISTOL|SHOTGUN|RIFLE|LAUNCHER|MINIGUN|RAILGUN|SNIPER|SMG|SWORD|HAMMER|BATTLEAXE|(?<!T)AXE|MACE|MALLET|KATAR|CLAW|BATON|DAGGER|KNIFE|SPEAR|TRIDENT|SCYTHE|GAUNTLETS?|MASTERY|ELE$|(?<=[A-Z]{4})TECH|MAGIC|CRYSTAL|\d+)", r" \1 ", words)
    words = re.sub(r"\bELE\b", "Elemental", re.sub(r"\s+", " ", words).strip())
    return " ".join(word.capitalize() for word in words.split())


def weapons(names):
    """What each weapon can look like: [number, weapon, in the one hand, in the other hand, name], the usual one first."""
    found, skipped = {}, []
    for folder in ("WEAPONMELEE", "WEAPONRANGED"):
        for base, _, files in os.walk(os.path.join(GEAR, folder)):
            for file in sorted(files):
                package = os.path.splitext(file)[0]
                upper = package.upper()
                plain = re.sub(r"^D?(GOON)?(WEAPON|WEAPO|WPN|CHRWPN)?(MELEE|RANGED|RNG|MEL)?", "", upper)
                if not file.upper().endswith(".UPK") or OTHERS.search(re.sub(r"(VFX|[_\d])+$", "", upper)) or re.search(r"GLOVESSHIELD|QUIVER|ARROW|EMPTY", upper):
                    continue
                weapon = next((w for w in WEAPONS if re.search(w[3], plain)), None)
                if not weapon:
                    skipped.append(package)
                    continue
                for kind, name, outer in contents(os.path.join(base, file)):
                    if outer == 0 and kind == "DCAppearanceItemDefinition":
                        mesh = package + "." + name
                        found.setdefault(weapon[0], []).append([mesh, mesh if weapon[2] else "", (names.get(upper) or weapon_name(plain) or weapon[1])[:40]])
    out, number = [], FIRST_LOOK
    for weapon, title, both, _ in WEAPONS:
        usual = USUAL[weapon]
        looks = sorted(found.get(weapon, []), key=lambda look: (look[0].split(".")[0].upper() != usual, look[2]))
        if usual == "DWEAPONHANDEMPTY":
            looks.insert(0, BARE_HAND + ["Bare Hands"])
        if weapon == 3314:
            looks = [[bow, "DWEAPONARROW.WEAPONARROW", name] for bow, _, name in looks]
        if looks[0][0].split(".")[0].upper() != usual:
            print("  %s has no usual look" % title)
        for one, other, name in looks:
            out.append([number, weapon, one, other, name])
            number += 1
    count = collections.Counter(look[1] for look in out)
    print("weapon looks:", {title: count[weapon] for weapon, title, _, _ in WEAPONS}, "no weapon for", len(skipped), skipped[:12])
    return out


def famous():
    """The capes of the famous as pieces for the back. The numbers stay as they are: a new one goes to the end of the list."""
    return [[FIRST_FAMOUS + n, PLACES["BACK"], "DICONICBACK%s.ICONICBACK%s" % (name, name), called] for n, (name, called) in enumerate(FAMOUS)]


def pretty(package):
    """A name to read, from the name of the file."""
    words = re.sub(r"^D(?=[A-Z])", "", package.upper())
    words = FITS.sub("", words)
    for start in ("TRINKET", "TRK", "GOON", "HAIR", "HELMET", "HLM", "HELM", "FACE", "SHOULDERS", "SHOULDER", "SHLD", "EMBLEM", "EMB", "HANDS", "GLOVES", "GLOVE", "GLV", "WAIST", "BELT", "BLT", "FEET", "BOOTS", "BOOT", "BTS",
                  "SHIRT", "SHRT", "PANTS", "PNTS", "PANT", "PNT", "BACK", "BCK", "BAK", "CAPE", "SKIN"):
        if words.startswith(start) and len(words) > len(start) + 1:
            words = words[len(start):]
            break
    words = re.sub(r"(BLING|\d+)", r" \1 ", words.replace("_", " "))
    return re.sub(r"\s+", " ", words).strip().title()[:40] or package.title()[:40]


def known():
    """Styles whose number and model the official server is known to use, for this build."""
    creator = json.load(open(os.path.join(WORLD, "baked", "creator.json"), encoding="utf-8"))
    body = next(b for b in creator["bodies"] if b["id"] == BODY)
    out = {}
    for style in creator["styles"]:
        meshes = dict((family, mesh) for family, mesh in style["meshes"])
        mesh = meshes.get(body["family"]) or meshes.get(0xffffffff)
        if mesh:
            out[mesh.upper()] = (style["id"], style["slot"], mesh)
    return body, out


BODY = 1304293


def main():
    body, official = known()
    print("body", body)
    # Styles, names and icons the official server sent for a hero of this build, and the names of the creator's styles.
    sent = json.load(open(os.path.join(WORLD, "wardrobe-official.json"), encoding="utf-8"))
    names, icons = dict(sent["names"]), {}
    for style, slot, mesh, name, icon in sent["styles"]:
        official[mesh.upper()] = (style, slot, mesh)
        if name and "Deprecated" not in name:
            names[str(style)] = name
        if icon:
            icons[style] = icon
    print("known styles for this build:", len(official))
    rows, seen, problems, kinds = [], set(), collections.Counter(), collections.Counter()
    right = wrong = 0
    for folder, place in PLACES.items():
        for base, _, files in os.walk(os.path.join(GEAR, folder)):
            for file in sorted(files):
                package = os.path.splitext(file)[0]
                if not file.upper().endswith(".UPK") or OTHERS.search(package.upper()) or not FITS.search(package.upper()):
                    continue
                try:
                    objects = contents(os.path.join(base, file))
                except Exception as why:
                    problems[str(why)[:40]] += 1
                    continue
                top = [(kind, name) for kind, name, outer in objects if outer == 0]
                kinds.update(kind for kind, _ in top)
                # The game's own word for something to wear. A package can hold more than one.
                pieces = [name for kind, name in top if kind == "DCAppearanceItemDefinition"]
                if not pieces:
                    problems["nothing to wear in it: " + ",".join(sorted({k for k, _ in top}))[:60]] += 1
                    continue
                ours = {(package + "." + name).upper(): package + "." + name for name in pieces}
                for theirs in (m for m in official if m.split(".")[0] == package.upper()):
                    if theirs in ours:
                        right += 1
                    else:
                        wrong += 1
                        if wrong <= 8:
                            print("  differs:", theirs, "ours", list(ours), top[:6])
                for upper, mesh in ours.items():
                    if upper not in seen:
                        seen.add(upper)
                        where = place
                        if place == 7 and not re.search(r"\.MM_|AURA", upper):
                            where = ACCESSORY
                        rows.append((where, mesh, pretty(package) if len(ours) == 1 else pretty(mesh.split(".")[1])))
    print("named as the official server names it: %d, differently: %d" % (right, wrong))
    print("problems:", problems.most_common(8))
    print("kinds of objects:", kinds.most_common(10))
    styles, number = [], FIRST_OF_OURS
    for mesh, (style, slot, written) in official.items():
        if slot in PLACES.values() or slot == ACCESSORY:
            styles.append([style, slot, written, names.get(str(style)) or pretty(written.split(".")[0])] + ([icons[style]] if style in icons else []))
    for place, mesh, name in sorted(rows, key=lambda row: (row[0], row[2])):
        if mesh.upper() not in official:
            styles.append([number, place, mesh, name])
            number += 1
    styles += famous()
    count = collections.Counter(style[1] for style in styles)
    # A piece without an icon of its own gets the one most pieces of its place have.
    common = collections.defaultdict(collections.Counter)
    for style in styles:
        if len(style) == 5:
            common[style[1]][style[4]] += 1
    usual = {place: count.most_common(1)[0][0] for place, count in sorted(common.items())}
    print("usual icons:", usual)
    print("styles by place:", dict(sorted(count.items())), "together", len(styles))
    arms = weapons({mesh.split(".")[0]: names[str(style)] for mesh, (style, slot, _) in official.items() if slot in (13, 17) and names.get(str(style), "Unnamed") != "Unnamed"})
    if "--check" not in sys.argv:
        about = "Every piece of clothing of the installed game that fits this build: [style, place on the body, model, name, icon]. Then what weapons can look like: [look, weapon, in one hand, in the other, name]. Made by tools/wardrobe.py."
        with open(os.path.join(WORLD, "wardrobe.json"), "w", encoding="utf-8", newline="\n") as file:
            file.write('{\n "about": %s,\n "family": %d,\n "icons": %s,\n "styles": [\n' % (json.dumps(about), body["family"], json.dumps(usual)))
            file.write(",\n".join("  " + json.dumps(style) for style in styles))
            file.write('\n ],\n "weapons": [\n')
            file.write(",\n".join("  " + json.dumps(look) for look in arms))
            file.write("\n ]\n}\n")
        print("written")


if __name__ == "__main__":
    main()
