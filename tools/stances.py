"""Makes server/world/stances.json: how characters stand, walk and run, and every animation a hero can play.

    python tools/stances.py

A hero can carry extra sets of animations, and one in such a set takes the place of the usual one with the same name.
stances: sets that have an idle, a walk or a run, for bodies built like a hero's (the set moves nearly the same bones).
moves: every animation the game has a number for, by group: [number, name, set, how it goes on, how it ends], no set for
those every hero has already. One that is cut into a start, a loop and an end is a single line here.
Names of sets come from tools/cast.py and from the names inside the set's own file. Only names are read.
"""
import collections
import concurrent.futures
import gzip
import json
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import Package, base_sets, packages  # noqa: E402

WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
# The sets every hero has, as the game's own settings say.
EVERYBODYS = base_sets()
NONE = 0xFFFFFFFF
# Shorter than this and by itself, nobody sees it.
SEEN = 0.15
# Who a set belongs to, as names inside its file say it.
WHO = {
    "CATWOM": "Catwoman", "HARLEY": "Harley Quinn", "PENGUIN": "The Penguin", "TWOFACE": "Two-Face", "CHEETAH": "Cheetah", "GRODD": "Gorilla Grodd", "TRIGON": "Trigon", "JOKER": "The Joker",
    "LAUGHS": "The Batman Who Laughs", "BATMAN": "Batman", "BLACKADAM": "Black Adam", "ZOD": "General Zod", "ZATANNA": "Zatanna", "CONSTANTINE": "John Constantine", "WONDER": "Wonder Woman",
    "SUPERM": "Superman", "DEATHSTR": "Deathstroke", "DARKSEID": "Darkseid", "CYBORG": "Cyborg", "AQUAMAN": "Aquaman", "LEX": "Lex Luthor", "FREEZE": "Mr. Freeze", "IVY": "Poison Ivy",
}
# Big bodies share one set, Bane's among them (his name is in its file).
KNOWN = {"BO103": "Big Bruiser (Bane)", "BO120": "Pistol Ready", "BO104": "Citizen", "BO101": "Goon"}
IDLES = ("IDLEOPENHAND01", "IDLEHEAD01", "IDLE01")
GROUPS = [
    ("Emotes and Dances", r"^(EMOTE|DANCE|SIT|STAND|MANIACAL|DRINK|EAT|SLEEP)"), ("Poses and Idles", r"IDLE|POSE"), ("Punches and Kicks", r"^ATTACKOPENHAND"), ("Hero Strength", r"^ATTACKHEAD"),
    ("Casting", r"CAST|SUMMON|CONJURE|ABILITYSELF|RAINOFFIRE|ENCASE|^ATTACKRING|^DEFENSE|CHANNEL"), ("Water", r"^ATTACKWATER"), ("Shield", r"SHIELD"), ("Hand Blasters", r"HANDBLAST"), ("Two-Handed", r"TWOHAND"),
    ("One-Handed", r"ONEHAND"), ("Dual Wield", r"DUALWIELD"), ("Staff", r"STAFF"), ("Bow", r"BOW"), ("Pistols and Rifles", r"PISTOL|RIFLE|GUN"), ("Throwing", r"THROW"), ("Whip", r"WHIP|LASSO"),
    ("Flying", r"^FLY"), ("Super Speed and Acrobatics", r"^(SUPERSPEED|ACROBATIC)"), ("Lifting", r"^LIFT"), ("Getting Hit", r"^(REACT|DEATH|KNOCK)"),
]
WORDS = """abilityself ability self attack open hand hands handed one two dual wield pistol pistols rifle bow staff shield ring head thrown throw throwing whip lasso water device basic special melee ranged heavy light medium
combo finisher finish channel start loop end charge launch lunge spinning spin punch punches kick flurry tornado windmill cartwheel elbow drop knee back front forward backward left right up down upper cut uppercut slam stomp clap
haymaker backhand punt projectile aoe blast blaster both alt into out of tell react knock knockback knockdown knockup stun dazed despawn spawn rally root roots rooted defense block emote dance idle fidget run walk jog jump
standing landing takeoff pose apex fly slow fast boost whirlwind summon cast spell multi energy encase ice breakout super speed dash phase dodge acrobatic wall glide lift stand grab pull push smash hammer hold big small
rain fire shazam wolvie plinker scissor hand spring leaping stab overhead plate footed foot feet ground pound hit over side arm down ward cross slash up slashes sticky bomb eye beam eyes laser krypto spider crawl tail bite
claw swipe roar howl taunt salute cheer wave sleep sleeping sitting sit talk talking laugh maniacal death fall falling catch swing swings heal buff scorpion living devi demon lord dog cat wonder woman superman boss gun turret
rapid shot flip front volley arrow cone mortar grenade chop chops double triple long short range focus narrow kneel kneeling charging charged release intro outro passive active serve bat toss juggle boomerang batarang mount
rush aqua lance riptide ebb flow scourge spout undertow mace call deep dehydrate mist blessing mend sooth tempest secure conjure ball power explode explosion fear injured throne sarcastic menace repose agree agreement
bow begging blow kiss cell phone check watch chest puff choking coquette drugged absorb observe disagreement throat turn special seperation robot magic mage star fish sweep sweeping orbital flat tilted
downward upward spinner thrower flamethrower fireball handblast laughing hovering hover healing implant club worship rise steal quick mid air helicopter machine hydrant rocket lunges sidearm umbrella penguin donnatroy
raven starfire harley catwoman joker cheetah blood sacrifice nekron starro zod darkseid black adam batman robin nightwing grodd trigon typhon mantis deathstroke mera aquaman reverse hex curse ritual pray bless point
command order shrug nod look around listen search read book flame crossed arms fold cross whisper sneak hide hidden crouch prone rise teleport vanish appear transform grow shrink""".split()
VOCABULARY = {word.upper() for word in WORDS} | {"A", "I"}


def words(name):
    """ATTACKOPENHANDSPINNINGPUNCH01 as words: the split with the fewest letters that belong to no word."""
    letters, number = re.match(r"(.*?)(\d*)$", name).groups()
    best = [(0, 0, [])]
    for end in range(1, len(letters) + 1):
        options = []
        for start in range(max(0, end - 14), end):
            piece, before = letters[start:end], best[start]
            known = piece in VOCABULARY and len(piece) > 1
            options.append((before[0] + (0 if known else len(piece) * 2 + 1), before[1] + 1, before[2] + [piece]))
        best.append(min(options, key=lambda option: option[:2]))
    pieces = best[-1][2]
    if pieces and pieces[0] in ("ATTACK", "EMOTE") and len(pieces) > 1:
        pieces = pieces[1:]
    return (" ".join(piece.capitalize() for piece in pieces) + (" " + str(int(number)) if number else "")).replace("Aoe", "Area").strip()


def one(path):
    package, out = Package(path), {}
    for thing in package.objects:
        if thing.kind not in ("AnimSequence", "AnimSet"):
            continue
        values = package.values(thing)
        if thing.kind == "AnimSequence":
            outer = package.refer(thing.outer)
            out.setdefault(outer.name if outer else "", [set(), set()])[0].add(str(values.get("SequenceName", "")).upper())
        elif isinstance(values.get("TrackBoneNames"), tuple):
            count, at, _ = values["TrackBoneNames"]
            out.setdefault(thing.name, [set(), set()])[1].update(package.name(*struct.unpack_from("<2i", package.data, at + 8 * n)).upper() for n in range(count))
    return os.path.splitext(os.path.basename(path))[0], out, {name.upper() for name in package.names}


def main():
    paths = [path for path in packages("CHARACTER") if re.match(r"DCHRANIM(BA|BO|CC|ICO)", os.path.basename(path).upper())]
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        files = list(pool.map(one, paths, chunksize=8))
    cast = json.loads(gzip.open(os.path.join(WORLD, "baked", "cast.json.gz")).read())
    names = json.load(open(os.path.join(WORLD, "cast-names.json"), encoding="utf-8"))
    who, common = collections.defaultdict(collections.Counter), collections.Counter(name for _, _, inside in files for name in inside)
    for body in cast["bodies"]:
        said = names.get(str(body[1]))
        if said and said[2]:
            for one_set in {cast["sets"][body[6]].upper()} | {s.upper() for s in cast["seen"].get(str(body[0]), {}).get("sets", []) if s}:
                who[one_set][re.sub(r"\s+\d+( [A-Z])?$", "", said[0])] += 1 if said[3] else 0
    hero = next(bones for file, sets, _ in files if file.upper().endswith("BA101") for _, bones in sets.values() if bones)
    known = json.load(open(os.path.join(WORLD, "animations.json"), encoding="utf-8"))
    listed = known["animations"]
    number = {}
    for key in sorted(listed, key=int, reverse=True):
        number[listed[key]["name"]] = int(key)

    stances, moves, taken = [], {}, collections.Counter()
    # Some of everybody's sets are kept somewhere else.
    for whole in EVERYBODYS:
        moves.update({sequence: "" for sequence in known["sets"].get(whole, []) if sequence in number})
    for file, sets, inside in sorted(files):
        short = file.upper().replace("DCHRANIM", "")
        for name, (sequences, bones) in sets.items():
            # A set for a body of another shape would tie a hero's limbs into knots.
            if not bones or len(bones & hero) < 0.9 * len(hero):
                continue
            whole = file + "." + name
            everybodys = whole.upper() in EVERYBODYS
            for sequence in sequences:
                if sequence in number:
                    moves.setdefault(sequence, "" if everybodys else whole)
            if everybodys:
                continue
            idle = next((one for one in IDLES if one in sequences), None) or next((one for one in sorted(sequences) if re.match(r"IDLE\w+01$", one) and "FIDGET" not in one and "INTO" not in one), "")
            walk, run = "WALK01" in sequences, bool({"RUN01", "JOG01"} & sequences)
            if not (idle or walk or run):
                continue
            hints = collections.Counter(nice for word, nice in WHO.items() for said in inside if common[said] <= 6 and word in said)
            people = [person for person, count in who[whole.upper()].most_common(1) if count]
            title = KNOWN.get(short) or (hints.most_common(1)[0][0] if hints and hints.most_common(1)[0][1] >= 2 else "") or (people[0] if people else "") or (hints.most_common(1)[0][0] if hints else "") or "Style"
            taken[title] += 1
            label = title if taken[title] == 1 and title != "Style" else "%s %d" % (title, taken[title])
            idles = sorted(one for one in sequences if re.match(r"IDLE\w*01$", one) and "FIDGET" not in one and "INTO" not in one)
            stances.append({"name": label, "set": whole, "idle": idle, "idles": idles, "walk": walk, "run": run})
    stances.sort(key=lambda s: (s["name"].startswith("Style"), s["name"] != KNOWN["BO103"], re.sub(r"\d+", lambda n: n.group(0).zfill(3), s["name"])))
    groups = {title: [] for title, _ in GROUPS}
    groups["Signature Moves"] = []
    whole_ones, parts, dropped = {}, set(), 0
    for sequence, whole in moves.items():
        # START, LOOP and END of one move, in the same set.
        if "LOOP" not in sequence:
            continue
        start, end = (sequence.replace("LOOP", part) for part in ("START", "END"))
        has = [part in moves and moves[part] == whole and part != sequence for part in (start, end)]
        first = start if has[0] else sequence
        whole_ones[first] = (number[sequence], number[end] if has[1] else NONE, sequence.replace("LOOP", ""))
        parts.update({sequence} | ({start} if has[0] else set()) | ({end} if has[1] else set()))
    for sequence, whole in sorted(moves.items()):
        loop, end, called = whole_ones.get(sequence, (NONE, NONE, sequence))
        if sequence in parts and sequence not in whole_ones:
            continue
        if loop == NONE and listed[str(number[sequence])]["length"] < SEEN:
            dropped += 1
            continue
        title = next((title for title, rule in GROUPS if re.search(rule, sequence)), "Signature Moves")
        groups[title].append([number[sequence], words(called), whole, loop, end])
    with open(os.path.join(WORLD, "stances.json"), "w", encoding="utf-8", newline="\n") as out:
        json.dump({"stances": stances, "moves": [[title, all_of] for title, all_of in groups.items() if all_of]}, out, indent=0, ensure_ascii=False)
        out.write("\n")
    print("%d stances: %d ways to stand, %d to walk, %d to run" % (len(stances), sum(bool(s["idle"]) for s in stances), sum(s["walk"] for s in stances), sum(s["run"] for s in stances)))
    print("  ".join(s["name"] for s in stances))
    every = [move for all_of in groups.values() for move in all_of]
    print("%d animations to play, %d of them in sets a hero gets when it plays one, %d in several parts; %d are too short to see" % (len(every), sum(bool(m[2]) for m in every), sum(m[3] != NONE for m in every), dropped))
    for title, all_of in groups.items():
        print("%-28s %4d  %s" % (title, len(all_of), "; ".join(m[1] for m in all_of[:: max(1, len(all_of) // 6)][:7])))


if __name__ == "__main__":
    main()
