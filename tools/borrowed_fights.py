"""Weapons made of other games' moves (tools/borrowed.py): what each button does with them.

    python tools/borrowed_fights.py        writes server/world/borrowed-weapons.json

A weapon here runs as one of DCUO's own (`as`): its skills, its ranged moves and what the hand holds stay. Only its taps, what holding does
after each of them, and the lunge are theirs. Each weapon has a file of its own with them, under names of animations no hero uses; so two
weapons can use the same names, as a hero carries only one. Nothing in here is posed by hand.
"""
import functools
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import borrowed  # noqa: E402

WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
RATE = borrowed.RATE
FIRST = 7_730_001
# {name: (its set, the weapon of DCUO's it runs as, taps, holds, lunge, more for all of them, what the hand holds)}; a move: (source, clip) or (source, clip, more).
WEAPONS = {
    "Advanced Martial Arts": ("DCHRANIMREB80.CHRANIMREB80_ANIMSET", 2336, [
        ("spider", "Spiderman_Attack1"), ("spider", "Spiderman_Attack2_2"), ("daredevil", "Attack1"), ("spidermua", "attack_light1"), ("daredevil", "Attack2"),
        ("spidermua", "attack_light2"), ("spider", "Spiderman_Attack3_2"), ("daredevil", "Attack3"), ("spidermua", "attack_light3"), ("spider", "Spiderman_Attack4")], [
        ("spidermua", "attack_popup1"), ("daredevil", "RiseAttack"), ("spider", "Spiderman_RiseAttack2"), ("daredevil", "SuperAttack1"), ("spider", "Spiderman_SuperAttack2"),
        ("daredevil", "SuperAttack2"), ("spider", "Spiderman_SuperAttack4"), ("daredevil", "SuperAttack3"), ("daredevil", "DodgeExitAttack")],
        ("spidermua", "power_2"), {}),
    # A hammer for one hand, as he has it.
    "Thor's Hammer": ("DCHRANIMREB81.CHRANIMREB81_ANIMSET", 3312, [
        ("thor", "attack_light1"), ("thor", "attack_light2"), ("thor", "attack_light3"), ("thor", "attack_heavy1"), ("thor", "attack_stun1"), ("thor", "attack_knockback2")], [
        ("thor", "attack_popup1"), ("thor", "attack_trip1"), ("thor", "attack_stun2"), ("thor", "power_9"), ("thor", "power_7")],
        ("thor", "power_8"), {}, 1950000724),
    "Hulk Smash": ("DCHRANIMREB82.CHRANIMREB82_ANIMSET", 17740, [
        ("hulk", "hlk_pnch_jab_r"), ("hulk", "hlk_pnch_gut_l"), ("hulk", "hlk_pnch_bck_elbow"), ("hulk", "hlk_pnch_2hnd_upper"), ("hulk", "hlk_pnch_overhead_smash")], [
        ("hulk", "hlk_kick_thrust_l"), ("hulk", "hlk_pnch_air_spike"), ("hulk", "hlk_kick_jump_foot_stomp_land"), ("hulk", "hlk_pnch_jump_g_crusher_land")],
        ("hulk", "hlk_pnch_lunge"), {}),
    "Deadpool": ("DCHRANIMREB83.CHRANIMREB83_ANIMSET", 3316,
        [("deadpool", "attack_light1"), ("deadpool", "attack_light2"), ("deadpool", "attack_light3"), ("deadpool", "attack_stun1"), ("deadpool", "attack_knockback2")],
        [("deadpool", "attack_popup1"), ("deadpool", "attack_stun2"), ("deadpool", "power_3"), ("deadpool", "attack_heavy1")],
        ("deadpool", "power_7"), {}),
    "Wolverine": ("DCHRANIMREB84.CHRANIMREB84_ANIMSET", 17740,
        [("wolverine", "attack_light1"), ("wolverine", "attack_light2"), ("wolverine", "attack_light3"), ("wolverine", "attack_stun1"), ("wolverine", "attack_trip1"), ("wolverine", "attack_knockback2")],
        [("wolverine", "attack_popup1"), ("wolverine", "attack_stun2"), ("wolverine", "power_7"), ("wolverine", "attack_heavy1"), ("wolverine", "ground_attack1")],
        ("wolverine", "power_1"), {}),
    "Captain's Shield": ("DCHRANIMREB85.CHRANIMREB85_ANIMSET", 1479215,
        [("captain", "attack_light1"), ("captain", "attack_light2"), ("captain", "attack_light3"), ("captain", "attack_heavy1"), ("captain", "attack_knockback2")],
        [("captain", "attack_stun2"), ("captain", "power_4"), ("captain", "power_6"), ("captain", "power_3")],
        ("captain", "power_1"), {}),
    "Black Panther": ("DCHRANIMREB86.CHRANIMREB86_ANIMSET", 2336,
        [("panther", "attack_light1"), ("panther", "attack_light2"), ("panther", "attack_light3"), ("panther", "attack_stun1"), ("panther", "attack_heavy1"), ("panther", "attack_knockback2")],
        [("panther", "attack_popup1"), ("panther", "attack_stun2"), ("panther", "power_7"), ("panther", "power_2"), ("panther", "power_6")],
        ("panther", "power_5"), {}),
    "Nightcrawler": ("DCHRANIMREB88.CHRANIMREB88_ANIMSET", 3316,
        [("nightcrawler", "attack_light1"), ("nightcrawler", "attack_light2"), ("nightcrawler", "attack_light3"), ("nightcrawler", "attack_trip1"), ("nightcrawler", "attack_heavy1"), ("nightcrawler", "attack_knockback2")],
        [("nightcrawler", "attack_trip2"), ("nightcrawler", "power_14"), ("nightcrawler", "power_10"), ("nightcrawler", "power_18"), ("nightcrawler", "power_13")],
        ("nightcrawler", "power_15"), {}),
}
# No longer than this, or a fight stands still: taps, holds.
LONGEST = 0.95, 1.7
STRIKES = ("LEFTWRIST", "RIGHTWRIST", "LEFTANKLE", "RIGHTANKLE")


@functools.lru_cache(None)
def places():
    """Names of attacks that only one character of DCUO's has, and no list of ours plays: free for a hero."""
    with open(os.path.join(WORLD, "animations.json"), encoding="utf-8") as file:
        known = json.load(file)
    users = {}
    for whole, names in known["sets"].items():
        for name in names:
            users.setdefault(name, []).append(whole)
    taken = ""
    for name in os.listdir(WORLD):
        if name.endswith(".json") and name not in ("animations.json", "borrowed-weapons.json"):
            with open(os.path.join(WORLD, name), encoding="utf-8") as file:
                taken += file.read().upper()
    for name in ("rebirth_anims.py", "roles.py", "crawl.py", "surf.py"):
        with open(os.path.join(HERE, name), encoding="utf-8") as file:
            taken += file.read().upper()
    free = sorted({one["name"].upper() for one in known["animations"].values() if one["name"].upper().startswith("ATTACK")})
    return [name for name in free if len(users.get(name, [])) == 1 and "DCHRANIMBA" not in users[name][0] and '"%s"' % name not in taken]


@functools.lru_cache(None)
def source(name):
    return borrowed.Source(name)


def parts(name):
    """[(its place among DCUO's names, sort, the move, more)]: taps, holds, and the lunge last."""
    _, _, taps, holds, lunge, also = WEAPONS[name][:6]
    if len(holds) + 1 != len(taps):
        raise ValueError("%s needs one hold less than taps" % name)
    moves = [("melee", one) for one in taps] + [("holds", one) for one in holds] + [("lunge", lunge)]
    free = places()
    if len(free) < len(moves):
        raise ValueError("only %d names are free" % len(free))
    return [(free[n], sort, one[:2], {**also, **(one[2] if len(one) > 2 else {})}) for n, (sort, one) in enumerate(moves)]


# How far each of them takes the hero ahead, as DCUO's own do.
STEPS = {"melee": 145.0, "holds": 180.0, "lunge": 840.0}


# One of DCUO's own moves with each weapon they run as: how the hands hold it. A shield sits the other way around than a sword.
HELD = {1479215: "ATTACKSHIELDMELEEBASIC01", 3312: "ATTACKTWOHANDMELEEBASIC01"}


@functools.lru_cache(None)
def held(weapon):
    """{bone that carries a weapon: (how it is turned, where it is)}"""
    import motion
    import superjump
    if weapon not in HELD:
        return {}
    pose = motion.Set(superjump.BASE).motion(HELD[weapon]).pose(0)
    return {bone: pose[bone] for bone in ("LEFTHOLD", "RIGHTHOLD")}


def steps(poses, hits, far):
    """The ground bone goes ahead: most of the way until the first blow lands, the rest until the last one does."""
    soft = lambda t: min(max(t, 0.0), 1.0) ** 2 * (3 - 2 * min(max(t, 0.0), 1.0))  # noqa: E731
    first, last = max(hits[0], 0.15), max(hits[-1], 0.15)
    most = 0.7 if last - first > 0.1 else 1.0
    at = lambda t: far * (most * soft(t / first) + (1 - most) * (soft((t - first) / (last - first)) if most < 1 else 0))  # noqa: E731
    return [dict(pose, ROOT=(pose["ROOT"][0], (0.0, at(n / RATE), 0.0))) for n, pose in enumerate(poses)]


def strikes(poses):
    """When blows land, in seconds: a hand or a foot is far out from the middle, and has just come there fast."""
    import moves
    spots = [moves.placed(pose) for pose in poses]
    middle = np.array([spot["HIPS"][1] for spot in spots], float)
    out = np.array([[np.linalg.norm((np.array(spot[bone][1], float) - m)[:2]) for bone in STRIKES] for spot, m in zip(spots, middle)])
    speed = np.maximum(np.gradient(out, axis=0), 0)
    strength = np.array([speed[max(0, n - 3):n + 1].max(0) for n in range(len(out))]) * (out - out.min(0))
    best = strength.max(1)
    hits = []
    for n in np.argsort(-best):
        if best[n] < 0.55 * best.max() or len(hits) == 3:
            break
        # How it sets off is no blow yet.
        if n >= 4 and all(abs(n - other) > 6 for other in hits):
            hits.append(int(n))
    hits = hits or [int(np.argmax(best))]
    return [round(min(max(n / RATE, 0.08), (len(poses) - 2) / RATE), 3) for n in sorted(hits)]


@functools.lru_cache(None)
def clip(name, place):
    """(the pictures, [when it lands], when the next button counts)"""
    sort, (whose, what), more = next((sort, one, more) for where, sort, one, more in parts(name) if where == place)
    from_, whole = more.get("begin", 0.0), source(whose)
    long = (more.get("end") or whole.length(what)) - from_
    seconds = more.get("seconds") or min(long, LONGEST[sort != "melee"])
    grip = held(WEAPONS[name][1])
    poses = whole.clip(what, from_, more.get("end"), seconds, hands=more.get("hands"), ahead=more.get("ahead", True))
    hits = more.get("hits") or strikes(poses)
    poses = [{**pose, **grip} for pose in poses]
    return steps(poses, hits, STEPS[sort]), hits, round(min(hits[-1] + (0.16 if sort == "melee" else 0.3), seconds - 0.06), 3)


def marks(name, place):
    """What the game does while one plays: it shows the weapon, steps up to whom it aims at, lands the blow, and takes the next button."""
    poses, hits, after = clip(name, place)
    end = (len(poses) - 1) / RATE
    script = lambda when, what: (when, "AnimNotify_Script", what, {"NotifyName": what})  # noqa: E731
    out = [script(0.0, "onComboInputWindowOpen"), (0.0, "AnimNotify_Sound", "Sound", {}), (0.0, "DCAnimNotify_SocketScript", "doShowWeapon", {"NotifyName": "doShowWeapon"}), script(0.0, "STARTMOTION")]
    out += [(when, "DCAnimNotify_ImpactMarker", "IMPACTMARKER", {}) for when in hits]
    out += [script(round(hits[0] + 0.02, 3), "STOPMOTION"), script(after, "OnComboDovetail"), script(round(end - 0.02, 3), "onComboInputWindowClose")]
    return sorted(out, key=lambda one: one[0])


def files():
    """{set: {name: (pictures, marks)}}"""
    return {WEAPONS[name][0]: {place: (clip(name, place)[0], marks(name, place)) for place, *_ in parts(name)} for name in WEAPONS}


def wanted():
    """{source: its moves that are used here}"""
    out = {}
    for name in WEAPONS:
        for _, _, (whose, what), _ in parts(name):
            out.setdefault(whose, set()).add(what)
    return out


def main():
    weapons = []
    for n, (name, one) in enumerate(WEAPONS.items()):
        all_of = parts(name)
        by = lambda sort: [place for place, its, *_ in all_of if its == sort]  # noqa: E731
        weapons.append({"id": FIRST + n, "name": name, "as": one[1], "set": one[0], "look": one[6] if len(one) > 6 else 0, "melee": by("melee"), "holds": by("holds"), "lunge": by("lunge")[0], "lands": {place: clip(name, place)[1] for place, *_ in all_of}})
        print(name)
        for place, sort, (whose, what), _ in all_of:
            poses, hits, after = clip(name, place)
            print("   %-6s %-44s %-9s %-26s %.2f s, lands %s, next %.2f" % (sort, place, whose, what, (len(poses) - 1) / RATE, hits, after))
    with open(os.path.join(WORLD, "borrowed-weapons.json"), "w", encoding="utf-8", newline="\n") as file:
        file.write('{\n "about": "Weapons made of other games\' moves. as: the weapon of DCUO\'s it runs as. Made by tools/borrowed_fights.py.",\n "weapons": [\n')
        file.write(",\n".join("  " + json.dumps(one) for one in weapons) + "\n ]\n}\n")


if __name__ == "__main__":
    main()
