"""Ways to fly and to leap made of other games' moves (tools/borrowed.py): which of them goes where DCUO has one.

Nothing in here is posed by hand. Where a hero of theirs has no move for a direction, DCUO's own stays: for a set that has a tree of ours
(tools/flight_tree.py) it is copied in, as the tree only looks there.
"""
import functools

import numpy as np

import borrowed
import motion
import roles
import superjump

RATE = borrowed.RATE
OWN = "DCUO"
# {name of the style: (its set, what it is for, {DCUO's name: (source, clip, more)})}
# The dive with both fists ahead out of an attack in the air, held still: that is how the Human Torch flies.
DIVE = ("torch", "AirAttack", {"loops": True, "still": 0.33, "ahead": True})
# The same with both hands closed.
CLOSED = (*DIVE[:2], {**DIVE[2], "hands": 1.0})
HAMMER = {"hands": 0.95, "ahead": True}


def flying(idle, slow, fast, up, down, stop):
    """All sixteen of a way to fly; aside and back as DCUO has them."""
    own = lambda name: (OWN, name, {"loops": True})  # noqa: E731
    return {"FLYIDLE01": idle, "FLYSLOW01": slow, "FLYBOOST01": fast, "FLYBACK01": own("FLYBACK01"), "FLYSIDEL01": own("FLYSIDEL01"), "FLYSIDER01": own("FLYSIDER01"),
            "REBIRTHCRUISE": slow, "REBIRTHLEANLEFT": slow, "REBIRTHLEANRIGHT": slow, "REBIRTHBANKLEFT": fast, "REBIRTHBANKRIGHT": fast, "REBIRTHUP": up, "REBIRTHDIVE": down, "REBIRTHBRAKE": stop}


STYLES = {
    "Human Torch": ("DCHRANIMREB70.CHRANIMREB70_ANIMSET", "Flight", flying(
        ("torch", "FlyIdle", {"loops": True}), DIVE, DIVE, ("torch", "FlyUp", {"loops": True}), ("torch", "FlyDown", {"loops": True}), ("rivals", "101731_FlowFlame_End_F", {"seconds": 0.95}))),
    "Thor": ("DCHRANIMREB71.CHRANIMREB71_ANIMSET", "Flight", flying(
        ("thor", "fly_idle", {"loops": True, **HAMMER}), ("thor", "fly_slow", {"loops": True, **HAMMER}), ("thor", "fly_fast", {"loops": True, **HAMMER}),
        ("thor", "fly_slow", {"loops": True, **HAMMER}), ("thor", "fly_fast", {"loops": True, **HAMMER}), ("thor", "fly_idle", {"end": 0.9, **HAMMER}))),
    "Iron Man": ("DCHRANIMREB74.CHRANIMREB74_ANIMSET", "Flight", flying(
        ("ironman", "fly_idle", {"loops": True, "hands": borrowed.OPEN}), DIVE, DIVE,
        ("ironman", "fly_slow", {"loops": True, "ahead": True}), ("ironman", "fly_fast", {"loops": True, "ahead": True}), ("ironman", "fly_idle", {"end": 0.9, "hands": borrowed.OPEN}))),
    "Storm": ("DCHRANIMREB75.CHRANIMREB75_ANIMSET", "Flight", flying(
        ("storm", "fly_idle", {"loops": True}), CLOSED, CLOSED,
        ("storm", "fly_slow", {"loops": True, "ahead": True}), ("storm", "fly_fast", {"loops": True, "ahead": True}), ("storm", "fly_idle", {"end": 0.9}))),
    "Advanced Acrobatics": ("DCHRANIMREB72.CHRANIMREB72_ANIMSET", "Acrobatics", {
        "ACROBATICIDLE01": ("spidermua", "idle", {"loops": True}), "ACROBATICRUN01": ("spider", "Spiderman_Run", {"loops": True}),
        "ACROBATICDASH01": ("daredevil", "DodgeForward", {"seconds": 0.65}), "DODGEFORWARD01": ("spider", "Spiderman_DodgeForward", {"seconds": 1.05}),
        "ACROBATICBOOSTENTER01": ("daredevil", "SuperJump", {"end": 0.66}), "ACROBATICBOOSTENTER02": ("spider", "Spiderman_SuperVerticalJump", {"end": 1.0}),
        "ACROBATICJUMPDOUBLE01": ("spider", "Spiderman_RunJump", {}), "ACROBATICJUMPRUNNINGLANDINGBIG01": ("spider", "Spiderman_RunLand", {"seconds": 0.8}),
        "JUMPSTANDINGLANDINGBIG01": ("spider", "Spiderman_SuperLand", {}), "ACROBATICRANGEDLUNGEBACK01": ("spider", "Spiderman_DodgeBack", {}),
        "ACROBATICWALLRUNUP01": ("daredevil", "WallRunUp", {"loops": True, "round": (0.3, 1.3), "wall": 50, "like": "ACROBATICWALLRUNUP01"}),
        "ACROBATICWALLRUNSIDE01": ("daredevil", "WallRunLeft", {"loops": True, "round": (0.15, 1.0), "turn": 90.0, "wall": 50, "like": "ACROBATICWALLRUNSIDE01"}),
        # The second jump is another flip each time: the one above, then these (`game.rs`).
        "ATTACKFLIPUP01": ("spider", "Spiderman_RunJump", {"end": 1.1, "seconds": 0.7}), "ATTACKTHROWNBACKFLIP01": ("spider", "Spiderman_SuperVerticalJump", {"begin": 0.3, "end": 1.5, "seconds": 0.75}),
        "ATTACKOPENHANDDODGELEFT01": ("daredevil", "DodgeLeft", {}), "ATTACKOPENHANDDODGERIGHT01": ("daredevil", "DodgeRight", {})}),
}
# What a blow does to anybody: DCUO plays these one after the other, in the air, on the floor and up again.
REACTIONS = {
    "REACTKNOCKBACK01": ("daredevil", "HugeReactAirLoop", {"loops": True}), "REACTKNOCKBACK02": ("daredevil", "HugeReactLoop3", {"loops": True}),
    "REACTKNOCKBACKJUGGLE01": ("daredevil", "AirReactLarge", {"end": 0.5}), "REACTKNOCKBACKEND01": ("daredevil", "HugeReactFloor", {}),
    "REACTKNOCKBACKENDLOOP01": ("daredevil", "ProneIdle", {"loops": True}), "REACTKNOCKBACKGETUP01": ("daredevil", "ProneGetup", {}),
    "TUMBLE01": ("daredevil", "HugeReactLoop5", {"loops": True}),
}


@functools.lru_cache(None)
def source(name):
    return borrowed.Source(name)


def around(whole, what, first, last):
    """(from, to) of one round in a move that isn't made to go round: where its last picture is most like its first."""
    rows = np.stack([whole.opened(whole.raw[what])[part][0] for part in ("LEFTKNEE", "RIGHTKNEE", "LEFTANKLE", "RIGHTANKLE", "LEFTWRIST", "RIGHTWRIST", "PELVIS", "NECK")], 1)
    rows = rows[:, :-2] - rows[:, 6:7]
    speed = np.gradient(rows, axis=0) * 4
    off = lambda a, b: float(np.abs(rows[a] - rows[b]).sum() + np.abs(speed[a] - speed[b]).sum())  # noqa: E731
    low, high = int(first * RATE), int(last * RATE)
    return tuple(n / RATE for n in min(((a, b) for a in range(low, high) for b in range(a + 11, min(a + 26, high + 1))), key=lambda ab: off(*ab)))


def borrowed_clip(whose, what, more):
    """Its pictures on our body, and whether it goes round."""
    whole, loops = source(whose), bool(more.get("loops"))
    begin, end = around(whole, what, *more["round"]) if "round" in more else (more.get("begin", 0.0), more.get("end"))
    if "still" in more:
        rows = whole.rows(what, more["still"], more["still"] + 1 / RATE, loops=True)[:1]
        poses = whole.posed(np.repeat(rows, 8, 0), hands=more.get("hands"), ahead=2 if more.get("ahead") else 0)
    else:
        poses = whole.clip(what, begin, end, more.get("seconds"), loops, hands=more.get("hands"), ahead=bool(more.get("ahead")), turn=more.get("turn", 0.0))
    if "wall" in more:
        # Nothing of the body is in the wall, and what reaches farthest is on it.
        import moves
        # Theirs climbs or runs on while it plays. The game moves the hero, so here it stays in one place: or it slides and snaps back each round.
        hips = np.array([pose["HIPS"][1] for pose in poses], float)
        on = (hips[-1] - hips[0]) / (len(hips) - 1)
        hips = hips - np.arange(len(hips))[:, None] * on + on * (len(hips) - 1) / 2
        own = motion.Set(superjump.BASE).motion(more["like"])
        theirs = np.mean([own.pose(n)["HIPS"][1] for n in range(own.frames)], 0)
        hips[:, [0, 2]] += (theirs - hips.mean(0))[[0, 2]]
        poses = [dict(pose, HIPS=(pose["HIPS"][0], tuple(map(float, at)))) for pose, at in zip(poses, hips)]
        far = max(spot[1][1] for pose in poses for spot in moves.placed(pose).values())
        poses = [dict(pose, HIPS=(pose["HIPS"][0], tuple(v + d for v, d in zip(pose["HIPS"][1], (0, more["wall"] - far, 0))))) for pose in poses]
    return poses, loops


def clip(name, style):
    """(the pictures of one of them, whether it goes round)"""
    import rebirth_anims
    whose, what, more = STYLES[style][2][name]
    if whose == OWN:
        move = motion.Set(superjump.BASE).motion(what)
        return [move.pose(n) for n in range(max(move.frames - 1, 1))], True
    poses, loops = borrowed_clip(whose, what, more)
    if STYLES[style][1] == "Flight":
        # Where DCUO's hips are in the one it stands for: ours have names of their own.
        like = {"REBIRTHUP": "FLYIDLE01", "REBIRTHDIVE": "FLYBOOST01", "REBIRTHBRAKE": "FLYIDLE01"}.get(name, "FLYSLOW01" if name.startswith("REBIRTH") else name)
        return rebirth_anims.placed(like, poses), loops
    # Flips DCUO has in other files stand for its second jump.
    own = motion.Set(superjump.BASE).motion("ACROBATICDASH01" if name in ("ATTACKFLIPUP01", "ATTACKTHROWNBACKFLIP01") else name)
    return roles.travels([dict({"ROOT": own.pose(0)["ROOT"]}, **pose) for pose in poses], name, own), loops


def reactions():
    """{name: (pictures, whether it goes round)}"""
    import rebirth_anims
    out = {}
    for name, one in REACTIONS.items():
        poses, loops = borrowed_clip(*one)
        out[name] = (rebirth_anims.placed("REACTKNOCKBACK01" if name == "TUMBLE01" else name, poses) if loops and "ENDLOOP" not in name else poses), loops
    return out


def files():
    return {whole: {name: clip(name, style) for name in names} for style, (whole, _, names) in STYLES.items()}


def trimmed():
    """Out of everything those models can do (the folder `full`), only what is used here: that is what friends get."""
    import os
    wanted = {}
    for _, _, names in STYLES.values():
        for whose, what, _ in names.values():
            wanted.setdefault(whose, set(borrowed.STANDS)).add(what)
    for whose, what, _ in REACTIONS.values():
        wanted.setdefault(whose, set(borrowed.STANDS)).add(what)
    import borrowed_fights
    for whose, those in borrowed_fights.wanted().items():
        wanted.setdefault(whose, set(borrowed.STANDS)).update(those)
    for name in sorted(set(wanted) - {OWN}):
        with np.load(os.path.join(borrowed.FOLDER, "full", name + ".npz")) as all_of:
            kept = {key: all_of[key] for key in all_of.files if not key.startswith("clip ") or key[5:] in wanted[name]}
        path = os.path.join(borrowed.FOLDER, name + ".npz")
        np.savez_compressed(path, **kept)
        print("%s: %d moves, %.1f MB" % (name, sum(key.startswith("clip ") for key in kept), os.path.getsize(path) / 1e6))


if __name__ == "__main__":
    trimmed()
