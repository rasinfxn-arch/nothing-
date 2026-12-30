"""Makes server/world/materials.json: every material of the installed game that can be put on clothes and skin ("vinyl" in the
game's own files), with a name to read.

    python tools/materials.py

Only names are read. Each line: [number, file and object, name, icon]. The numbers are the server's own: the official ones
never showed in a recording. The names follow the few that did ("Red Royal Chroma 1").
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import COOKED, Package  # noqa: E402

FOLDER = os.path.join(COOKED, "CHARACTER", "GEARGROUP", "VINYL")
WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
FIRST = 1_981_000_001
# What the official server showed for items that are materials; the first is the usual one.
ICON, FIRST_OF_THREE = "DUIICONSLIBS102/UIICONSLIBS102#236", "DUIICONSLIBS102/UIICONSLIBS102#078"
SAID = {
    "BLK": "Black", "BLCK": "Black", "BLU": "Blue", "GRN": "Green", "ORAN": "Orange", "PURP": "Purple", "YEL": "Yellow", "YLLW": "Yellow", "YELLO": "Yellow", "PNK": "Pink", "AMYTHEST": "Amethyst",
    "COBOLT": "Cobalt", "TOONSHADED": "Toon Shaded", "STPATTYS": "Emerald Pride", "STPAT": "Emerald Pride", "SHADOWBENDER": "Shadowbender", "HOTPINK": "Hot Pink", "ROSEGOLD": "Rose Gold", "HOLO": "Holo",
    "HOLGRAPHIC": "Holographic", "NTH": "Nth", "BLCKFABRIC": "Black Fabric", "WHITEK": "White", "EXLIFE": "Extra Life", "CP": "", "AGOLD": "Antique Gold", "GUNM": "Gunmetal", "ANTIMATTER": "Anti-Matter",
    "ANTIMONITOR": "Anti-Monitor", "WW": "Wonder Woman", "FALLYLLW": "Fall Yellow", "KELLYGREEN": "Kelly Green", "SOULTAKER": "Captured Souls", "TINTABLE": "Tintable", "NOMOVE": "Still", "CL": "Bright", "VM": "", "TC33": "",
    "AMAZO": "Amazo", "GOODBAD": "", "BB28": "", "RESURGE17": "", "RESURGE": "", "19": "", "2024": "2024", "2026": "2026", "17": "", "W": "White", "FULLBODY": "Full Body", "ANNIV": "Anniversary", "RIDDLE": "Riddle",
    "SILVR": "Silver", "COP": "Copper", "COSMICALT": "Cosmic Alternate", "LASTSON": "Last Son", "LASTSUN": "Last Sun", "LIGHTMARBLE": "Light Marble", "REDALERT": "Red Alert", "OILSLICK": "Oil Slick", "SOURCEWALL": "Source Wall",
    "DARKSTONE": "Dark Stone", "LIGHTSTONE": "Light Stone", "DEADWATER": "Dead Water", "PLAYER": "Player", "FOOLS": "Fool's", "01": "", "02": "2", "AMAZOEARTHA": "Amazo Earth",
}
WORDS = """ABSOLUTE AMAZO AMBER ANCIENT ANGELIC ANNIV ANTIMATTER ANTIMONITOR ANTIQUE AQUAMAN ARCTIC ATOM ATOMIC AURORA BATMAN BATS BEACH BIG BARDA BLACK BLCK BLK BLEED BLESSED BLU BLUE BOTTLED BRAIN BRAINIAC BRIGHT BRONZE BUTTERFLY
CAMO CANDY CARBON CAREGIVERS CELESTIAL CHARCOAL CHARGE CHEETAH CHROMA CHROMATIC CHROME CITY CLAY CLOVERS CL COBOLT COMIC CONSTRUCT COOL COP COPPER CORAL COSMIC COSMICALT ALT CRACKED CRAWL CRIMSON CRITICAL CURSED CYAN DABOOM DAMASCUS DARK DAWN
BREAKER DAWNBREAKER DEAD DEADWATER DIAMOND DIGITIZED DIMENSION DIMENSIONAL DISCO BALL DISRUPTION DRACHMA DRONE EARTH EBON EGYPTIAN ELECTRIC ELECTRICITY EMBER EMBERFALLEN ENERGY ETHEREAL EXLIFE EXTRA LIFE FABRIC FALL FALLEN FEAR FIBER FIRE FLASH FLOW
FOIL FOOLS FORCEFIELD FRIDAY FROST FULLBODY FURIOUS GADGETS GALVANIZED GEM GENTLEMAN GHOST GIFTWRAP GLORIOUS GLOWING GOLD GOO GOODBAD GREEN GREY GRN GUNMETAL HACKER HAMMER HAMMERED HARLEY HEALING HEARTS HEATED HEAVENLY HECATE HIBISCUS HIVE
HOLGRAPHIC HOLO HOLOGRAM HOLOGRAPHIC HONEYCOMB HOTPINK ICE IKON SUIT IRIDESCENT IVY JOKER KELLYGREEN KRYPTONITE LANTERN LAST SON SUN LASTSON LASTSUN LAVA LAVENDER LEATHER LEMON LEX LUTHOR LIGHT LIQUID LUMEN LUMOS MAGMA MAGNETIC MARBLE MASTER MATERIAL
MATTE MEDUSA MENTAL METAL METALLIC METALS MINT MONOCHROMATIC MOONSTONE MUNITIONS MYSTERY NATURE NEBULA NEGATIVE NEON NIGHTMARE NIGHTWING NOIR NOMOVE NTH OBSIDIAN OCEAN OIL SLICK OILSLICK OR ORAN ORANGE PAINT PASTEL PATINA PEACOCK PEARL PHOENIX PINEAPPLE PINK
PITTED PIZZA PNK POISON POLISHED POLYMER POPPY POSITIVE POWER PRINT PROJECT PULSE PUMPKIN PURP PURPLE QUANTUM RAGE RAID RAINBOW RED REDALERT RESURGE17 RESURGE RETRO RIDDLE RIDDLER ROBIN ROSEGOLD ROUGH RUBY SAND SAPPHIRE SCALE SEQUINS SHADE SHADOW SHADOWBENDER
SHERBERT SHIMMER SILVER SINISTER SMOKE SORCERY SOURCE SOURCEWALL WALL SPARKLE SPIDERWEB SPRING STARRY STATUE STEEL STEWART STONE STPAT STPATTYS STREAM SUNRISE SUNSET SUPERMAN SWEATER TARTAN TC33 TEAL TENTH TERRIFIC TEST THORIUM TIME TIN TINT TINTABLE TOOL TOON
TORN TOXIC TREASURE ULTRAVIOLET UNICORN PARTY URBAN VENOM VERTIGO VINYL VM W WARM WATER WATERMELON WEBBY WEBBED WET WHITE WHITEK WICKED WING WINGS WINTER WONDER WOMAN WOOD WORLD WW YEL YELLOW YELLO YLLW ZEUS SOUL TAKER 17 19 2024 2026 6 EP37 BB28 CP
DARKSTONE LIGHTSTONE LIGHTMARBLE SILVR LAZARUS NULLIFIED STEALTH AMYTHEST PLAYER ALERT GLOW KNEON CARPET BLOOD SWORD ORB""".split()
WORDS = sorted(set(WORDS), key=len, reverse=True)
# Whole names the pieces would not give.
WHOLE = {
    "SOUL_TAKER": "Captured Souls", "6DIMENSIONAL": "6th Dimensional", "BLACKOILVINYL": "Black Oil", "BLUESMOKE": "Blue Smoke", "COMIC": "Shaded Comic", "WETPAINT_TINT": "Wet Paint", "_TOON_TINTABLE": "Chromatic Toon Shaded",
    "ONEWHOLAUGHSDARKNESS": "One Who Laughs Darkness", "ONEWHOLAUGHSDARKNESS_02": "One Who Laughs Darkness 2", "AMAZOEARTHA": "Amazo Earth", "DVINYLWETPAINTNOMOVE_CHROMA_A_FIXED": "Wet Paint Still Fixed", "TIMETORNGOLD": "Time-Torn Gold",
    "TIMETORNGREEN": "Time-Torn Green", "TIMETORNRED": "Time-Torn Red",
    "ATOMMETALTHORIUM": "Atom Metal Thorium", "NEGATIVECHARGE": "Negative Speed Force", "POSITIVECHARGE": "Positive Speed Force", "FORCEFIELDYELLOW": "Yellow Forcefield", "_SAND": "Beach Sand", "TIMETORN": "Time-Torn",
}


def split(word, unknown):
    """The words that were glued together: the longest known one first, and back where that leads nowhere."""
    if not word:
        return []
    for known in WORDS:
        if word.startswith(known):
            rest = split(word[len(known):], None)
            if rest is not None:
                return [known] + rest
    if unknown is not None:
        unknown.add(word)
        return [word]
    return None


def named(thing, unknown):
    """(name, which of its chroma, 0 for none)"""
    plain = re.sub(r"^VINYL?", "", thing.upper())
    if plain in WHOLE:
        return WHOLE[plain], 0
    plain = re.sub(r"_(MATERIAL|MAT)$", "", plain)
    chroma = re.search(r"(?:_CHROMA|_NEON|CHROMA|)_?([ABCD])$", plain) if re.search(r"(_[ABCD]|CHROMA[ABCD]|CHROMA\w+[ABCD]|GOODBADA)$", plain) and not plain.endswith(("PHOENIX", "SLOWA")) else None
    number = 0
    if chroma:
        number = "ABCD".index(chroma.group(1)) + 1
        plain = plain[:chroma.start(1)].rstrip("_")
        neon = plain.endswith("NEON")
        plain = re.sub(r"_?(CHROMA|NEON)$", "", plain)
        plain = re.sub(r"^CHROMA_?(?!TIC)", "", plain) + ("_NEON" if neon else "")
    words = [one for part in plain.split("_") for one in split(part, unknown)]
    said = " ".join(filter(None, (SAID.get(word, word.capitalize()) for word in words)))
    # As the official server names them.
    if words[:1] == ["GOLD"] and len(words) > 1 and number:
        said = said[5:] + " Royal"
    if words[:1] == ["POLYMER"]:
        said = said[8:] + " Textured Polymer"
    if words[:1] in (["CHROME"], ["METALLIC"], ["SHIMMER"], ["SPARKLE"], ["KRYPTONITE"], ["LANTERN"], ["DISRUPTION"], ["DIGITIZED"], ["STATUE"], ["POWER"]) and len(words) > 1 and words[1] != "NEON":
        first, _, rest = said.partition(" ")
        said = rest + " " + first
    return " ".join(said.split()), number


def main():
    rows, unknown, seen = [], set(), set()
    for file in sorted(os.listdir(FOLDER)):
        package = Package(os.path.join(FOLDER, file))
        things = [one for one in package.objects if one.kind == "DCAppearanceItemDefinition" and package.values(one).get("SwapMaterial") is not None]
        for thing in things:
            # Some files have others inside that have a file of their own.
            if len(things) > 1 and thing.name.upper() != file.upper()[1:-4] and os.path.isfile(os.path.join(FOLDER, "D" + thing.name.upper() + ".UPK")) or thing.name.upper() in seen:
                continue
            seen.add(thing.name.upper())
            name, chroma = named(thing.name, unknown)
            rows.append((name, chroma, "%s.%s" % (file[:-4], thing.name)))
    rows.sort(key=lambda row: (row[0].upper(), row[1], row[2]))
    # A name stands for one material only.
    out, taken = [], {}
    for number, (name, chroma, whole) in enumerate(rows, FIRST):
        name = "%s Chroma %d" % (name, chroma) if chroma else name
        taken[name] = taken.get(name, 0) + 1
        out.append([number, whole, name + (" %s" % "ABCDEFGH"[taken[name] - 1] if taken[name] > 1 else ""), FIRST_OF_THREE if chroma == 1 else ICON])
    with open(os.path.join(WORLD, "materials.json"), "w", encoding="utf-8", newline="\n") as target:
        target.write("[\n" + ",\n".join(" " + json.dumps(row) for row in out) + "\n]\n")
    print("%d materials, %d names; words nobody knows: %s" % (len(out), len({row[2] for row in out}), sorted(unknown)))
    return out


if __name__ == "__main__":
    main()
