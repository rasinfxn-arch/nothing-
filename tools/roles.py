"""Everything for playing a role: how a hero hangs in the air and lands, the moves of the page RP Animations, what it does with
chairs and doors, and the user's own picks as iconic abilities for any power.

    python tools/roles.py        writes rebirth/server/world/roles.json and says what is in it

The moves come from the user's downloads, their Fab packs (tools/moves.py) and DCUO itself. tools/rebirth_anims.py makes the files
of them. The game only plays an animation the official server gave a number, so each of ours goes under the name of one that no
hero can have on (`carriers`): the animation of an animal or a machine.
"""
import functools
import glob
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import flight  # noqa: E402
import foot_set  # noqa: E402
import motion  # noqa: E402
import moves  # noqa: E402
import crawl  # noqa: E402
import superjump  # noqa: E402
import swing  # noqa: E402
from superjump import back, rot  # noqa: E402

WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
RATE = moves.RATE
# What goes on is played for at least so many seconds before it is started again.
LASTS = 8
BANE_HIPS = 0.74
STAND = (superjump.BASE, "IDLEOPENHAND01")

# --- in the air ------------------------------------------------------------------------------------------------
# (what it is called, file, animation): each gets a file of its own with just that in it.
HOVERS = [
    ("Style 33", r"ICONIC\DCHRANIMICO248.UPK", "IDLE01"),
    ("General Zod", r"ICONIC\DCHRANIMICO255.UPK", "IDLE01"),
    ("Black Adam", r"ICONIC\DCHRANIMICO247.UPK", "IDLE01"),
]
BLACK_ADAM = (r"ICONIC\DCHRANIMICO247.UPK", "BLACKADAMATTACK01")
# In his attack he is still two meters up in one picture and down on his fist in the next: the forty-fifth.
HITS_THE_GROUND = 45 / 30
LANDINGS = [
    ("Black Adam", [(HITS_THE_GROUND, 1.93, 0.34), (1.93, 2.83, 0.42), (2.83, 3.2, 0.34)]),
]
LANDS_AS = ("JUMPSTANDINGLANDINGBIG01",)
# Ways to walk while strolling: (what it is called, the move, whether all of it goes round or only one round of its steps).
GAITS = [
    ("Relaxed", "M_Relaxed_Walk_Loop_F", False), ("Cheerful", "Walk_02_Cheerful_Loop", True), ("Power Walk", "Walk_13_Power_Walk_Loop", False), ("Texting", "Walk_04_Texting_Loop", True),
    ("Look Around", "Walk_06_Look_Around_Loop", True), ("Listen to Music", "Walk_08_Listen_Music_Loop", True), ("Scared", "SCR_Walk_Scared_Fwd_Look_Left_Loop", True), ("Sneak", "M_Neutral_Crouch_Loop_F", False),
]
# Meters a second: any faster and the game would have it jog.
FASTEST = 2.1
KNOCKED = ["hit_knockback_inplace_anim_only", "roll_inplace_anim_only|0.72|1.47|0.75"]
# DCUO's own moves that ours take the place of: dodging, and being thrown back.
OVER = {"DODGEFORWARD01": ["roll_inplace_anim_only|0|1.4|1.03"], "REACTKNOCKBACK01": KNOCKED, "REACTKNOCKBACK02": KNOCKED}

# --- moves -----------------------------------------------------------------------------------------------------
# A move: (group, name, what it is made of, how it plays). Made of: a move of tools/moves.py or (file, animation) of DCUO, with
# from and to in seconds, and in how many seconds. "once"; "stays": goes on until the hero does something else.
T = "|"
DOWN, UP = "sitting_enter_anim_only", "sitting_enter_anim_only|1.3|0|1.0"
ROLES = [
    ("Sitting", "Sit", [DOWN], ["sitting_idle_loop_anim_only"], [UP]),
    ("Sitting", "Sit and Talk", [DOWN], ["sitting_talking_loop_anim_only"], [UP]),
    ("Sitting", "Sit, Legs Crossed", [DOWN], ["AS_Sit_03"], [UP]),
    ("Sitting", "Sit and Explain", [DOWN], ["AS_Sit_04"], [UP]),
    ("Sitting", "Sit, Tired", [DOWN], ["AS_Sit_02"], [UP]),
    ("Sitting", "Drink a Glass", [DOWN], ["AS_DrinkingWineFromGlass"], [UP]),
    ("Sitting", "Eat at a Table", [DOWN], ["AS_Eats"], [UP]),
    ("Sitting", "Type at a Desk", [DOWN], ["AS_Computer_Keyboard_Typing"], [UP]),
    ("On the Ground", "Serious Crouch", None, [(r"ICONIC\DCHRANIMICO203.UPK", "IDLEOPENHAND01")], None),
    ("On the Ground", "Crouch", None, ["M_Neutral_Crouch_Idle_Loop"], None),
    ("On the Ground", "Take Cover", None, ["anim_CoverDown_Idle_Left"], None),
    ("On the Ground", "Rest on Your Back", None, ["AS_Rest"], None),
    ("On the Ground", "Sleep", None, ["AS_Sleep_04"], None),
    ("On the Ground", "Sleep on Your Side", None, ["AS_Sleep_02"], None),
    ("On the Ground", "Lie Flat", None, ["anim_Prone_Idle"], None),
    ("On the Ground", "Wounded", None, ["anim_Downed_Idle_R"], None),
    ("Talking", "Talk", None, ["AS_Talk"], None),
    ("Talking", "Quiet Chat", None, ["Convo_01_Low_Key_Loop|0|12|12"], None),
    ("Talking", "Listen", None, ["Convo_11_Listening_Loop|0|12|12"], None),
    ("Talking", "Video Call", None, ["AS_WalkingVideoCall"], None),
    ("Talking", "Snack at a Party", None, ["AS_EatingOnParty|0|11|11"], None),
    ("Talking", "Blow a Kiss", ["AS_AirKiss|0|5.0|5.0"], None, None),
    ("Work", "Lock Pick", None, [("DCUO", "EMOTELOCKPICK")], None),
    ("Work", "Mechanical", None, [("DCUO", "EMOTEMECHANICAL")], None),
    ("Work", "Hack", None, ["AS_Hack"], None),
    ("Work", "Press a Button", ["anim_PushButton_R"], None, None),
    ("Work", "Touch a Panel", ["anim_Touch_R|0|4.0|3.2"], None, None),
    ("Work", "First Aid", ["anim_Knocked_Reviver"], None, None),
    ("Hero", "Saint Walker Shield", [("DCUO", "SAINTWALKERSHIELDSUMMON", "", 0, 1.1)], [("DCUO", "SAINTWALKERSHIELDSUMMON", "", 1.2, 1.2)], [("DCUO", "SAINTWALKERSHIELDSUMMON", "", 1.45, 1.88)]),
    ("Hero", "Wonder Woman Block", None, [("DCUO", "WONDERWOMANBLOCK")], None),
    ("Hero", "Defense Block", [("DCUO", "DEFENSEBLOCKMELEE", "", 0, 0.4)], [("DCUO", "DEFENSEBLOCKMELEE", "", 0.5, 0.5)], [("DCUO", "DEFENSEBLOCKMELEE", "", 0.7, 1.0)]),
    ("Hero", "Deathstroke Orbital", [("DCUO", "DEFENSEDEATHSTROKEORBITAL", "", 0, 1.1)], [("DCUO", "DEFENSEDEATHSTROKEORBITAL", "", 1.17, 1.17)], [("DCUO", "DEFENSEDEATHSTROKEORBITAL", "", 1.33, 1.67)]),
    ("Hero", "Meditate (Saint Walker)", [("DCUO", "SAINTWALKERMEDITATION", "START")], [("DCUO", "SAINTWALKERMEDITATION", "LOOP")], [("DCUO", "SAINTWALKERMEDITATION", "END")]),
    ("Hero", "Superhero Landing", [("LANDING", 0)], None, None),
    ("Hero", "Boxing Stance", None, ["AS_FightingIdle"], None),
    ("Hero", "Draw a Weapon", ["AS_TakesOutGun"], None, None),
    ("Hero", "Gather Fire", None, ["AS_LevitatingFireballCharge2"], None),
    ("Moves", "Combat Roll", ["roll_inplace_anim_only|0|1.3|0.85"], None, None),
    ("Moves", "Slide", ["slide_start_inplace_anim_only|0|0.6|0.3", "slide_loop_inplace_anim_only|0|0.5|0.45", "slide_exit_inplace_anim_only|0|0.5|0.4"], None, None),
    ("Moves", "Knocked Down", KNOCKED, None, None),
    ("Moves", "Thrown", None, ["hit_knockback_inplace_anim_only|0.1|0.22|0.7"], None),
    ("Doors", "Open a Door", ["AS_OpenDoor|0|1.07|0.9"], None, None),
    ("Doors", "Kick a Door", ["AS_KickDoor"], None, None),
    ("Doors", "Push Energy Away", [("DCUO", "DEFENSEBLOCKPUSH")], None, None),
]
# Those the layer and the server start by themselves, by what they are for.
FOR = {"sit": "Sit", "open": "Open a Door", "kick": "Kick a Door", "barrier": "Push Energy Away", "roll": "Combat Roll", "slide": "Slide", "knocked": "Knocked Down", "button": "Press a Button", "thrown": "Thrown", "crashed": "Knocked Down", "arrest": "First Aid", "landing Black Adam": "Superhero Landing"}

# --- the user's picks for the bar ----------------------------------------------------------------------------------
# (name, its animations one after the other, as the page Moves calls them), moves of one name are one; or the move of ROLES it is,
# for one that holds its pose until the hero does something else.
ICONIC = [
    ("Giant Combo", ["Giant Combo 1", "Giant Combo 2", "Giant Combo 3"]), ("Ground Pound", ["Ground Pound Left 1", "Ground Pound Right 1"]), ("Shoulder", ["Shoulder 1"]), ("Smash", ["Smash 1"]), ("Spin Ninja", ["Spin Inja 1"]),
    ("Bat Ally Punch", ["Bat Ally Punch Attack 1"]), ("Bite Attack", ["Bite Attack 1"]), ("One Foot Ground Slam", ["One Foot Ground Slam 1"]), ("Two Feet Ground Slam", ["Two Feet Ground Slam 1"]), ("Phasing Multi Hit", ["Phasing Multi Hit 1"]),
    ("Stationary Multi Hit", ["Stationary Multi Hit 1"]), ("Run Charge", ["Run Charge 1"]), ("Saint Walker Meditation", "Meditate (Saint Walker)"), ("Spin Fire Wing", ["Spin Fire Wing Attack 1"]), ("Wonder Woman Block", "Wonder Woman Block"),
    ("Defense Block", "Defense Block"), ("Deathstroke Orbital", "Deathstroke Orbital"), ("Saint Walker Shield", "Saint Walker Shield"), ("Lock Pick", "Lock Pick"), ("Mechanical", "Mechanical"),
]
FIRST_ICONIC = 1_979_100_001
# What came later. These get their carriers after all of the above, so none of those changes its own.
D = lambda name, *part: ("DCUO", name, "", *part)  # noqa: E731
LATER = [
    # What friends do with each other (rebirth/crates/server/src/social.rs): the first four hold somebody, the others are held.
    ("Grab", "Lift Overhead", [D("LIFTSTAND01", 0, 0.4)], [D("LIFTSTAND01", 0.4, 0.4)], [D("LIFTSTAND01", 0.4, 0.8), D("LIFTSTANDDROP01", 0.55, 0.85)]),
    ("Grab", "Throw Away", [D("LIFTSTANDTHROW01")], None, None),
    ("Grab", "Slam Down", [D("LIFTSTANDSMASH01", 0.2, 1.25)], None, None),
    ("Grab", "Hold by the Collar", ["anim_Touch_R|0|1.2|0.45"], ["anim_Touch_R|1.2|1.35|4"], ["anim_Touch_R|3.6|4.8|0.5"]),
    ("Grab", "Dangle", None, [D("REACTROOTSHAKE01", 0.0, 0.0)], None),
    ("Emotes", "Wave", [D("EMOTEWAVE01")], None, None),
    ("Emotes", "Hands Up", [D("LIFTSTAND01", 0, 0.4)], [D("LIFTSTAND01", 0.4, 0.4)], None),
    ("Emotes", "Dance", None, [D("EMOTEDANCE01")], None),
    ("Emotes", "Happy Dance", None, [D("EMOTESNOOPEADANCE01")], None),
    ("Emotes", "Clap", None, [D("EMOTECLAP01")], None),
    ("Emotes", "Cheer", [D("EMOTECHEER01")], None, None),
    ("Emotes", "Laugh", [D("EMOTELAUGH01")], None, None),
    ("Emotes", "Evil Laugh", [D("MANIACALLAUGHINGINTRO01")], [D("MANIACALLAUGHINGLOOP01")], [D("MANIACALLAUGHINGOUTRO01")]),
    ("Emotes", "Flex", [D("EMOTEFLEX01")], None, None),
    ("Emotes", "Bow", [D("EMOTEBOW01")], None, None),
    ("Emotes", "Heroic Pose", [D("EMOTEHEROICPOSE01", 0, 1.2)], [D("EMOTEHEROICPOSE01", 1.2, 1.2)], None),
    ("Emotes", "Cross Your Arms", [D("EMOTECROSSINGARMSSTART01")], [D("EMOTECROSSINGARMSLOOP01")], [D("EMOTECROSSINGARMSEND01")]),
    ("Emotes", "At Ease", [D("EMOTEATEASESTART01")], [D("EMOTEATEASELOOP01")], [D("EMOTEATEASEEND01")]),
    ("Emotes", "Point", [D("EMOTEPOINT01")], None, None),
    ("Emotes", "Cry", None, [D("EMOTEWEEP01")], None),
    ("Emotes", "Beg", None, [D("EMOTEBEGGING01")], None),
    ("Emotes", "Yoga", [D("EMOTEYOGASTART01")], [D("EMOTEYOGALOOP01")], [D("EMOTEYOGAEND01")]),
    ("Emotes", "Kneel", [D("WORSHIPKNEEL01")], [D("WORSHIPKNEEL01", 0.86, 0.86)], [D("WORSHIPRISE01")]),
    ("Emotes", "Taunt", [D("EMOTETAUNT01")], None, None),
    ("Emotes", "Smitten", [D("EMOTESMITTEN01")], None, None),
    ("Emotes", "Take a Picture", [D("EMOTEPICTURE01")], None, None),
    ("Emotes", "Read", None, [D("EMOTEREAD01")], None),
    ("Emotes", "Yell", [D("EMOTEYELLANGRY01")], None, None),
    ("Emotes", "Pound Your Chest", [D("EMOTECHESTPOUND01")], None, None),
    ("Emotes", "On the Phone", None, [D("EMOTECELLPHONE01")], None),
    ("Emotes", "Radio", None, [D("EMOTEWALKIETALKIE01")], None),
    ("Emotes", "Hand Over", [D("EMOTEHANDOFF01")], None, None),
    # Out of a pose that has no end of its own: up on its feet, for everybody who looks on.
    ("Moves", "Stand Up", [("STAND", 0.4)], None, None),
    # On a web (tools/swing.py). The game's layer moves whoever swings (rebirth/crates/ingame/src/swing.rs), so the menu doesn't list these.
    ("Web", "Web Swing 1", [("SWING", 0)], None, None),
    ("Web", "Web Swing 2", [("SWING", 1)], None, None),
    ("Web", "Web Swing 3", [("SWING", 2)], None, None),
    ("Web", "Web Swing 4", [("SWING", 3)], None, None),
    ("Web", "Web Air", None, [("SWING", "air")], None),
    ("Web", "Web Hang", None, [("SWING", "hang")], None),
    ("Web", "Web Wall", [("CRAWL", "ACROBATICWALLJUMPLANDING01")], [("CRAWL", "ACROBATICWALLIDLE01")], None),
    ("Web", "Web Cling", None, [("CRAWL", "ACROBATICWALLIDLE01")], None),
    *[("Web", "Web Crawl %d" % n, None, [("CRAWL", "way%d" % n)], None) for n in range(8)],
    ("Web", "Web Vault", [("CRAWL", "vault")], None, None),
    # On the rope of a grappling hook (rebirth/crates/ingame/src/hook.rs), for how steep that goes up; and where it ends.
    ("Web", "Hook Low", None, [("SWING", "hook-15")], None),
    ("Web", "Hook Mid", None, [("SWING", "hook-42")], None),
    ("Web", "Hook High", None, [("SWING", "hook-74")], None),
    ("Web", "Hook Hang", None, [("SWING", "hooked")], None),
]
FOR.update({"lifts": "Lift Overhead", "throws": "Throw Away", "slams": "Slam Down", "collars": "Hold by the Collar", "dangles": "Dangle", "lies": "Rest on Your Back", "rides": "Sit", "ends": "Stand Up", "gives": "Hand Over"})
FOR.update({"web-1": "Web Swing 1", "web-2": "Web Swing 2", "web-3": "Web Swing 3", "web-4": "Web Swing 4", "web-air": "Web Air", "web-hang": "Web Hang", "web-wall": "Web Wall", "web-lands": "Superhero Landing", "web-rolls": "Combat Roll",
            "hook-low": "Hook Low", "hook-mid": "Hook Mid", "hook-high": "Hook High", "hook-hang": "Hook Hang", "web-clings": "Web Cling", "web-vault": "Web Vault", **{"web-way-%d" % n: "Web Crawl %d" % n for n in range(8)}})
# Names the game takes for another sort of move: nothing is seen of them.
SILENT = {"BITESHAKELOOP01"}


@functools.lru_cache(None)
def lists():
    return json.load(open(os.path.join(WORLD, "animations.json"), encoding="utf-8")), json.load(open(os.path.join(WORLD, "stances.json"), encoding="utf-8"))


@functools.lru_cache(None)
def where():
    """{animation: (its file, its number)} of everything a hero can play."""
    listed, stances = lists()
    out = {}
    for _, group in stances["moves"]:
        for number, _, whole, goes_on, end in group:
            for one in (number, goes_on, end):
                if str(one) in listed["animations"]:
                    out.setdefault(listed["animations"][str(one)]["name"], (whole, one))
    return out


# How a hero blocks, and how it stands while light comes out of its eyes: poses of DCUO, for the animations the game asks for then.
BLOCKS = [
    ("Shield Up", [D("SHIELDBLOCK01")]), ("Amazon Guard", [D("WONDERWOMANBLOCK01")]), ("Brawler", [D("DEFENSEBLOCKMELEE01")]), ("Arms Crossed", [D("EMOTECROSSINGARMSLOOP01")]),
    ("Hands on Hips", [D("EMOTEHEROICPOSE01", 1.2, 1.2)]), ("Hands Behind Back", [D("EMOTEATEASELOOP01")]), ("Down on One Knee", [D("WORSHIPKNEEL01", 0.86, 0.86)]),
]
BLOCKS_AS = ("DEFENSEBLOCKGENERIC01",)
EYES = [
    ("Arms Crossed", [D("EMOTECROSSINGARMSLOOP01")]), ("Hands on Hips", [D("EMOTEHEROICPOSE01", 1.2, 1.2)]), ("Hands Behind Back", [D("EMOTEATEASELOOP01")]), ("Down on One Knee", [D("WORSHIPKNEEL01", 0.86, 0.86)]),
    ("Amazon Guard", [D("WONDERWOMANBLOCK01")]), ("Furious", [D("LIFTSTAND01", 0.4, 0.4)]),
]
# The parts of it, and how long each is in DCUO.
EYES_AS = {"ATTACKHEADCHANNELSTART01": 0.733, "ATTACKHEADCHANNELLOOP01": 0.6, "ATTACKHEADCHANNELEND01": 0.567, "ATTACKHEADCHANNEL01": 1.3}


@functools.lru_cache(None)
def kept(path):
    return motion.Set(path)


@functools.lru_cache(None)
def on_disk():
    """{the name of a file with animations: where it is}. Most of the sets everybody has are in another file, and also in BA101."""
    return {os.path.basename(path).upper().split(".")[0]: path for path in glob.glob(os.path.join(motion.ANIMATIONS, "*", "*.UPK"))}


@functools.lru_cache(None)
def theirs(name):
    """A move of DCUO by its name: from the set the list says, or from any that has it."""
    whole, _ = where().get(name, ("", 0))
    sets = lists()[0]["sets"]
    for one in [whole] + sorted(key for key, names in sets.items() if name in names):
        path = on_disk().get(one.split(".")[0])
        if path and name in kept(path).sequences:
            return kept(path).motion(name)
    raise ValueError("DCUO has no " + name)


@functools.lru_cache(None)
def shown():
    """{what the page Moves calls it: its animations}: one that is cut into a start, a loop and an end has all three."""
    listed, stances = lists()
    out = {}
    for _, group in stances["moves"]:
        for number, title, _, goes_on, end in group:
            out[title.upper().replace(" ", "")] = [listed["animations"][str(n)]["name"] for n in (number, goes_on, end) if str(n) in listed["animations"]]
    return out


def named(word, part=""):
    """The whole name of one of DCUO's moves of which only the word is known."""
    all_of = sorted(name for name in where() if name.startswith(word) and (not part or part in name))
    if not all_of:
        raise ValueError("no animation begins with %s %s" % (word, part))
    return all_of[0]


def pictures(what, loops=False):
    """Pictures of one piece of a move, thirty a second."""
    if isinstance(what, tuple):
        if what[0] == "STAND":
            return [stand()] * round(what[1] * RATE)
        if what[0] == "LANDING":
            return landing(LANDINGS[what[1]][1])
        if what[0] == "CRAWL":
            poses, round_ = crawl.clip(what[1], RATE)
            return poses[:-1] if loops and round_ else poses
        if what[0] == "SWING":
            return swing.pictures(what[1], RATE)
        if what[0] == "DCUO":
            m = theirs(named(what[1], what[2] if len(what) > 2 else ""))
            if len(what) > 4:
                begin, end = what[3], what[4]
                if begin == end:
                    # Frozen, but for breathing.
                    return [flight.alive(m.pose(begin * RATE), n / RATE, 4.0, 0.0, 0.35) for n in range(round(4 * RATE))]
                return [m.pose(min(begin * RATE + n, m.frames - 1)) for n in range(round((end - begin) * RATE) + 1)]
        else:
            m = kept(os.path.join(motion.ANIMATIONS, what[0])).motion(what[1])
        count = m.frames - (1 if loops and m.frames > 2 else 0)
        return [m.pose(n) for n in range(count)]
    name, *more = what.split(T)
    if not more:
        return moves.clip(name, loops=loops)
    begin, end, seconds = (float(v) for v in more)
    return moves.clip(name, begin, end, seconds, loops=loops)


def still(pose):
    """Whether a pose has places for all it needs: DCUO's own only for a few bones."""
    return pose.get("HIPS", (None, None))[1] is not None


def mixed(a, b, t):
    t = superjump.soft(min(max(t, 0.0), 1.0))
    return {bone: (motion.blend(a[bone][0], b[bone][0], t), motion.slide(a[bone][1], b[bone][1], t) if a[bone][1] is not None and b[bone][1] is not None else a[bone][1]) for bone in a if bone in b}


def joined(parts, over=0.16):
    """One piece after the other, each going over into the next while it still moves."""
    out = list(parts[0])
    for part in parts[1:]:
        count = min(round(over * RATE), len(out) // 3, len(part) // 3)
        for n in range(count):
            k = len(out) - count + n
            out[k] = mixed(out[k], part[n], (n + 1) / (count + 1))
        out += part[count:]
    return out


def even(poses, over=0.3):
    """A loop: its end goes over into its beginning. Many already end that way and stay whole."""
    apart = max(1 - abs(sum(x * y for x, y in zip(poses[0][bone][0], poses[-1][bone][0]))) for bone in poses[0])
    if apart < 0.004:
        return poses
    count = min(round(over * RATE), len(poses) // 4)
    if count < 2:
        return poses
    first, body = poses[:count], list(poses[count:])
    for n in range(count):
        k = len(body) - count + n
        body[k] = mixed(body[k], first[n], (n + 1) / (count + 1))
    return body


def grounded(poses):
    """On the ground it stays as high as its lowest point needs: what lies has no feet to stand on."""
    low = min(min(p[1][2] for p in moves.placed(pose).values()) for pose in poses[:: max(1, len(poses) // 10)])
    if -4 < low < 4:
        return poses
    root = poses[0]["ROOT"][0]
    return [dict(p, HIPS=(p["HIPS"][0], tuple(a + b for a, b in zip(p["HIPS"][1], rot(back(root), (0, 0, 1.5 - low)))))) for p in poses]


def stand():
    return kept(os.path.join(motion.ANIMATIONS, STAND[0])).motion(STAND[1]).pose(0)


def made(what, loops):
    parts = [pictures(one, loops and len(what) == 1) for one in what]
    out = joined(parts)
    if not any(isinstance(one, tuple) for one in what):
        # DCUO's own already stand, or float where they should.
        out = grounded(out)
    if not loops:
        return out
    # The server starts it again shortly before it ends (roles.rs), so the end has to be the beginning; and not too often.
    out = even(out)
    return out * max(1, math.ceil(LASTS * RATE / len(out))) + [out[0]]


@functools.lru_cache(None)
def carriers():
    """Numbers and names of animations no hero can have: not those of any set a hero wears, nor of anything a hero plays."""
    listed, stances = lists()
    taken = set(where())
    from stances import EVERYBODYS
    for whole in EVERYBODYS:
        taken.update(listed["sets"].get(whole, []))
    for stance in stances["stances"]:
        taken.update(listed["sets"].get(stance["set"], []))
    own = {"GLUTTONY"}
    out, seen = [], set()
    for number in sorted(listed["animations"], key=int):
        name = listed["animations"][number]["name"]
        # Nothing the game looks for by its name.
        if name in taken or name in seen or any(word in name for word in own | {"IDLE", "WALK", "RUN", "JOG", "FLY", "JUMP", "LAND", "FALL", "ADD_", "LIFT", "SWIM", "SUPERSPEED", "ACROBATIC", "TURN"}):
            continue
        seen.add(name)
        out.append((int(number), name))
    return out


def repeated(parts):
    """The parts of a move on the bar: what goes round in the middle does so a few times."""
    if len(parts) == 3 and "LOOP" in parts[1]:
        return [parts[0]] + [parts[1]] * (4 if "MEDITATION" in parts[1] else 2) + [parts[2]]
    return list(dict.fromkeys(parts))


def plan():
    """[(what it is, group, name, {part: (number, carrier, pictures, loops)})] for all moves and the iconic ones."""
    free, spare, out = iter(carriers()), reversed(carriers()), []

    def part(what, loops):
        if not what:
            return None
        number, name = next(free)
        if name in SILENT:
            number, name = next(spare)
        return number, name, what, loops
    for group, name, first, on, last in ROLES:
        out.append(("role", group, name, {"first": part(first, False), "on": part(on, True), "last": part(last, False)}))
    for name, all_of in ICONIC:
        if isinstance(all_of, str):
            same = next(one[3] for one in out if one[0] == "role" and one[2] == all_of)
            out.append(("iconic", all_of, name, {"first": same["first"] or same["on"]}))
            continue
        out.append(("iconic", "", name, {"first": part([("DCUO", one) for title in all_of for one in repeated(shown()[title.upper().replace(" ", "")])], False)}))
    for group, name, first, on, last in LATER:
        out.append(("role", group, name, {"first": part(first, False), "on": part(on, True), "last": part(last, False)}))
    return out


def clips():
    """{the carrier's name: (pictures, whether it goes round)}."""
    out = {}
    for sort, _, name, parts in plan():
        for one in parts.values():
            if one:
                try:
                    out[one[1]] = (made(one[2], one[3]), False)
                except ValueError as why:
                    raise ValueError("%s: %s" % (name, why))
    out.update((name, (travels(made(what, False), name), False)) for name, what in OVER.items())
    return out


# How much of our move is over when the hero has come as far as DCUO's own takes it.
ARRIVES = 0.72


def travels(poses, name, own=None):
    """DCUO moves a hero by the ground bone of such a move. So ours goes as far as the one it stands for, or it rolls on the spot."""
    m = own or theirs(name)
    way = [m.pose(n)["ROOT"][1] or (0.0, 0.0, 0.0) for n in range(m.frames)]
    if max(abs(v) for at in way for v in at) < 1:
        return poses
    there = next(n for n, at in enumerate(way) if all(abs(a - b) < 2 for a, b in zip(at, way[-1])))
    out = []
    for n, pose in enumerate(poses):
        x = min(n / (ARRIVES * len(poses)), 1.0) * there
        k = min(int(x), len(way) - 2)
        at = tuple(a + (b - a) * (x - k) for a, b in zip(way[k], way[k + 1]))
        out.append(dict(pose, ROOT=(pose["ROOT"][0], at)))
    return out


def hover(file, animation):
    """Standing, but in the air: the hips where DCUO's own hover has them."""
    m = kept(os.path.join(motion.ANIMATIONS, file)).motion(animation)
    poses = [m.pose(n) for n in range(max(m.frames - 1, 1))]
    own = kept(os.path.join(motion.ANIMATIONS, superjump.BASE)).motion("FLYIDLE01")
    middle = [own.pose(n)["HIPS"][1] for n in range(own.frames)]
    middle = tuple(sum(p[k] for p in middle) / len(middle) for k in range(3))
    mean = tuple(sum(pose["HIPS"][1][k] for pose in poses) / len(poses) for k in range(3))
    return [dict(pose, HIPS=(pose["HIPS"][0], tuple(m_ + v - s for m_, v, s in zip(middle, pose["HIPS"][1], mean)))) for pose in poses]


def landing(parts):
    m = kept(os.path.join(motion.ANIMATIONS, BLACK_ADAM[0])).motion(BLACK_ADAM[1])
    poses = []
    for a, b, takes in parts:
        count = round(takes * RATE)
        poses += [m.pose((a + (b - a) * superjump.soft(n / count) if (a, b, takes) == parts[-1] else a + (b - a) * n / count) * RATE) for n in range(count)]
    # Up again: into how a hero stands.
    last, standing, count = poses[-1], stand(), 9
    return poses + [mixed(last, standing, (n + 1) / count) for n in range(count)]


def looks(parts, name, seconds):
    """Standing like that, for as long as the game gives this part of it: into it, on in it, and out of it again."""
    pose, up, count = joined([pictures(one) for one in parts])[0], stand(), round(seconds * RATE) + 1
    goes = lambda n: min(n / 7, 1.0)  # noqa: E731
    share = {"START": goes, "LOOP": lambda n: 1.0, "END": lambda n: 1 - goes(n)}
    how = next((share[word] for word in share if word in name), lambda n: min(goes(n), goes(count - 1 - n)))
    # It breathes a little; in the loop as much at its end as at its beginning.
    alive = lambda n: flight.alive(pose, n / RATE, seconds if "LOOP" in name else 4.0, 0.0, 0.35)  # noqa: E731
    return [mixed(up, alive(n), how(n)) for n in range(count)]


def files():
    """{the set's whole name: {animation: (pictures, whether it goes round)}} for what gets a file of its own."""
    out = {}
    for n, (_, file, animation) in enumerate(HOVERS):
        out["DCHRANIMREB1%d.CHRANIMREB1%d_ANIMSET" % (n, n)] = {"FLYIDLE01": (hover(file, animation), True)}
    for n, (_, parts) in enumerate(LANDINGS):
        out["DCHRANIMREB2%d.CHRANIMREB2%d_ANIMSET" % (n, n)] = {name: (landing(parts), False) for name in LANDS_AS}
    for n, (_, move, whole) in enumerate(GAITS):
        # It jogs and runs as every hero.
        out["DCHRANIMREB3%d.CHRANIMREB3%d_ANIMSET" % (n, n)] = {"WALK01": (foot_set.gait(move, whole), True), "JOG01": (foot_set.clip("JOG01"), True), "RUN01": (foot_set.clip("RUN01"), True)}
    for n, (_, parts) in enumerate(BLOCKS):
        out["DCHRANIMREB4%d.CHRANIMREB4%d_ANIMSET" % (n, n)] = {name: (even(joined([pictures(one) for one in parts])), True) for name in BLOCKS_AS}
    for n, (_, parts) in enumerate(EYES):
        out["DCHRANIMREB5%d.CHRANIMREB5%d_ANIMSET" % (n, n)] = {name: (looks(parts, name, seconds), "LOOP" in name) for name, seconds in EYES_AS.items()}
    return out


def write():
    seconds = lambda poses, loops: round((len(poses) - (0 if loops else 1)) / RATE, 3)  # noqa: E731
    all_clips, groups, iconic = clips(), {}, []
    for sort, group, name, parts in plan():
        said = {word: [one[0], seconds(*all_clips[one[1]])] for word, one in parts.items() if one}
        if sort == "role":
            groups.setdefault(group, []).append({"name": name, **said})
        else:
            iconic.append({"id": FIRST_ICONIC + len(iconic), "name": name, "animation": parts["first"][0], "seconds": said["first"][1], "holds": group})
    picks = lambda all_of, tens: [{"name": one[0], "set": "DCHRANIMREB%d%d.CHRANIMREB%d%d_ANIMSET" % (tens, n, tens, n)} for n, one in enumerate(all_of)]  # noqa: E731
    out = {"hovers": picks(HOVERS, 1), "landings": picks(LANDINGS, 2), "blocks": picks(BLOCKS, 4), "eyes": picks(EYES, 5), "gaits": [dict(pick, speed=min(round(foot_set.speed(one[1]) / 100, 2), FASTEST)) for pick, one in zip(picks(GAITS, 3), GAITS)], "moves": [[group, all_of] for group, all_of in groups.items()], "for": FOR, "iconic": iconic}
    with open(os.path.join(WORLD, "roles.json"), "w", encoding="utf-8", newline="\n") as file:
        file.write("{\n" + ",\n".join(' "%s": %s' % (word, json.dumps(value)) for word, value in out.items()) + "\n}\n")
    return out


if __name__ == "__main__":
    out = write()
    print(len(carriers()), "free names")
    for group, all_of in out["moves"]:
        print("%-14s %s" % (group, "; ".join("%s %s" % (one["name"], "/".join("%.1f" % one[w][1] for w in ("first", "on", "last") if w in one)) for one in all_of)))
    print("iconic:", "; ".join("%s %.1f s" % (one["name"], one["seconds"]) for one in out["iconic"]))
