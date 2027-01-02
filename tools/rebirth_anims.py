"""Makes the animation files of ours that DCUO loads beside its own (tools/anim_file.py writes them).

    python tools/rebirth_anims.py [CONTENT-FOLDER]        usually %APPDATA%/dcuo-rebirth/content, where the launcher looks

DCHRANIMREB01: flying (tools/flight_set.py), under the names the game flies with and some of our own, and the tree that says
which of them plays when (tools/flight_tree.py). DCHRANIMREB02: moves of the power Atomic
Re Imagined and the super jump. The game only plays what the official server gave a number, so these stand under names of
moves one boss had (Gluttony), or under their own when they are only cut. Made of DCUO's poses on this computer: not shared.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import anim_file  # noqa: E402
import borrowed_fights  # noqa: E402
import borrowed_sets  # noqa: E402
import crawl  # noqa: E402
import flight_set  # noqa: E402
import flight_tree  # noqa: E402
import foot_set  # noqa: E402
import foot_tree  # noqa: E402
import motion  # noqa: E402
import roles  # noqa: E402
import superjump  # noqa: E402
import surf  # noqa: E402

RATE = anim_file.RATE
FLIGHT, MOVES, FOOT = "DCHRANIMREB01.CHRANIMREB01_ANIMSET", "DCHRANIMREB02.CHRANIMREB02_ANIMSET", "DCHRANIMREB03.CHRANIMREB03_ANIMSET"
SURF = "DCHRANIMREB60.CHRANIMREB60_ANIMSET"
WEB = "DCHRANIMREB61.CHRANIMREB61_ANIMSET"
FLYING = {"FLYIDLE01": "Hover", "FLYSLOW01": "Cruise", "FLYBOOST01": "Boost", "FLYBACK01": "Back", "FLYSIDEL01": "Side Left", "FLYSIDER01": "Side Right"}
# Those only our tree plays: (move, which of DCUO's has the hips where this one needs them).
MORE = {"REBIRTHCRUISE": ("Cruise", "FLYSLOW01"), "REBIRTHLEANLEFT": ("Lean Left", "FLYSLOW01"), "REBIRTHLEANRIGHT": ("Lean Right", "FLYSLOW01"), "REBIRTHBANKLEFT": ("Boost Left", "FLYSLOW01"),
        "REBIRTHBANKRIGHT": ("Boost Right", "FLYSLOW01"), "REBIRTHUP": ("Up", "FLYIDLE01"), "REBIRTHDIVE": ("Dive", "FLYIDLE01")}
BRAKE = "REBIRTHBRAKE"
# Supersonic: DCUO plays the first once, then the second for as long as it goes on.
WINDS_UP, SHOOTS = "ACROBATICINTERCEPTCHARGE01", "ACROBATICINTERCEPTLOOP01"
# The moves of which DCUO's own version is of the whole body, and those that need it.
WHOLE = {"ATTACKCOMBOPARTC01", "ATTACKXADUSPECIAL01", "MEGABLASTATTACK01", "GLUTTONYGOOTHROW01"}
BANE_HIPS = 0.74

# name in the game: (file, move, height of the hips, [(from second, to second, takes so many seconds)], when it does something)
CUTS = {
    # The wind-up at its own speed, the long hang in the air much shorter.
    "ATTACKCOMBOPARTC01": (r"ICONIC\DCHRANIMICO110.UPK", "ATTACKCOMBOPARTC01", 1, [(0, 0.72, 0.72), (0.72, 1.27, 0.26), (1.27, 1.8, 0.47)], [0.6]),
    # The arm stays out for as long as it drains.
    "ATTACKSHORTHANDHELDSPECIAL01": (r"BODY\DCHRANIMBO110.UPK", "ATTACKSHORTHANDHELDSPECIAL01", 1, [(0, 0.58, 0.5), (0.58, 1.3, 0.95), (1.3, 1.95, 0.5)], [0.52, 0.85, 1.18]),
    # Pulls it in, then opens up.
    "ATTACKTELL01": (r"ICONIC\DCHRANIMICO257.UPK", "ATTACKTELL01", 1, [(0, 0.3, 0.42), (0.3, 0.8, 0.4), (0.8, 1.3, 0.55)], [0.6]),
    # Up, arms raised while the hero glows, and all of it down into the ground.
    "ATTACKXADUSPECIAL01": (r"ICONIC\DCHRANIMICO209.UPK", "ATTACKXADUSPECIAL01", 1, [(0, 0.4, 0.45), (0.4, 0.93, 1.25), (0.93, 1.2, 0.24), (1.2, 2.06, 0.8)], [1.93]),
    # Rises, pulls it together before the chest, throws the arms open: that is the blast.
    "MEGABLASTATTACK01": (r"ICONIC\DCHRANIMICO277.UPK", "MEGABLASTATTACK01", 1, [(0.3, 1.2, 0.5), (1.2, 2.1, 0.5), (2.1, 3.05, 0.55), (3.05, 3.6, 0.3), (3.6, 4.8, 0.75), (4.8, 6.05, 0.8)], [1.83]),
    # Bane's: stomps and roars. Under another name, or every hero would do it while standing around.
    "GLUTTONYGOOTHROW01": (r"BODY\DCHRANIMBO103.UPK", "IDLEFIDGET01", BANE_HIPS, [(0, 0.5, 0.42), (0.5, 0.7, 0.16), (0.7, 1.7, 0.8), (1.7, 2.1, 0.35)], [0.58]),
}
CHARGE, LAUNCH, CALM = "GLUTTONYMELEECOMBO01", "GLUTTONYMELEECOMBO02", "GLUTTONYMELEECOMBO03"


def cut(name):
    file, move, hips, parts, _ = CUTS[name]
    m, times = motion.Set(file).motion(move), []
    for a, b, takes in parts:
        count = max(1, round(takes * RATE))
        times += [a + (b - a) * n / count for n in range(count)]
    times.append(parts[-1][1])
    # Where one speed goes over into another it would jerk: the times themselves are smoothed.
    smooth = [sum(times[min(max(n + k, 0), len(times) - 1)] * w for k, w in zip(range(-2, 3), (1, 2, 3, 2, 1))) / 9 for n in range(len(times))]
    smooth[0], smooth[-1] = times[0], times[-1]
    poses = []
    for t in smooth:
        pose = m.pose(min(t * RATE, m.frames - 1))
        if hips != 1:
            pose = dict(pose, HIPS=(pose["HIPS"][0], tuple(v * hips for v in pose["HIPS"][1])))
        poses.append(pose)
    return anim_file.Clip(poses, blend=0.12, whole=name in WHOLE)


def jump():
    """What the hero does while jump is held, when it goes off, and when it is let go too early."""
    hold, end = superjump.HOLD, superjump.LENGTH
    charge = [superjump.pose(n / RATE) for n in range(int((hold - 0.05) * RATE))]
    charge += [charge[-1]] * 12
    launch = [superjump.pose(hold + n / RATE) for n in range(int((end - hold - 0.5) * RATE))]
    hover = superjump.pose(end - 0.1)
    calm = [superjump.mixed(superjump.pose(1.2), hover, superjump.soft(n / 11)) for n in range(12)]
    return {CHARGE: anim_file.Clip(charge, blend=0.1, whole=True), LAUNCH: anim_file.Clip(launch, blend=0.05, whole=True), CALM: anim_file.Clip(calm, blend=0.1, whole=True)}


def placed(name, poses):
    """The poses with the hips where DCUO's own move of that name has them, and our sway on top. Flying ahead they are over a
    meter behind the middle, so that the chest is in it: else the hero sticks in walls, and jumps ahead as it sets off."""
    own = motion.Set(superjump.BASE).motion(name)
    middle = [own.pose(n)["HIPS"][1] for n in range(own.frames)]
    middle = tuple(sum(p[k] for p in middle) / len(middle) for k in range(3))
    still = tuple(sum(pose["HIPS"][1][k] for pose in poses) / len(poses) for k in range(3))
    return [dict(pose, HIPS=(pose["HIPS"][0], tuple(m + v - s for m, v, s in zip(middle, pose["HIPS"][1], still)))) for pose in poses]


def brake():
    """From flying ahead into the air brake, a moment of leaning against it, and upright again. Once."""
    ahead = placed("FLYSLOW01", [flight_set.pose("Cruise", 0)])[0]
    against = placed("FLYIDLE01", [flight_set.pose("Air Brake", 0)])[0]
    calm = placed("FLYIDLE01", [flight_set.pose("Hover", 0)])[0]

    def between(a, b, t):
        pose, t = flight_set.mixed(a, b, t), superjump.soft(min(max(t, 0), 1))
        return dict(pose, HIPS=(flight_set.mixed(a, b, t)["HIPS"][0], tuple(p + (q - p) * t for p, q in zip(a["HIPS"][1], b["HIPS"][1]))))
    poses = []
    for n in range(28):
        t = n / RATE
        poses.append(between(ahead, against, t / 0.2) if t < 0.36 else between(against, calm, (t - 0.36) / 0.5))
    return anim_file.Clip(poses, blend=0.1, whole=True)


def boost():
    """The wind-up into the boost: from the air brake, held for a blink, into both fists ahead."""
    brake, fists, count = flight_set.pose("Air Brake", 0), flight_set.pose("Boost", 0), 14
    poses = [flight_set.mixed(brake, fists, superjump.soft((n - 6) / 7)) for n in range(count)]
    poses = [dict(pose, HIPS=(pose["HIPS"][0], brake["HIPS"][1])) for pose in poses]
    return anim_file.Clip(poses, blend=0.12, whole=True)


def lengths():
    """{name: (seconds, when it does something)} for the server's lists."""
    out = {name: (round(sum(part[2] for part in parts), 3), hits) for name, (_, _, _, parts, hits) in CUTS.items()}
    out.update({CHARGE: (3.35, []), LAUNCH: (round(superjump.LENGTH - superjump.HOLD - 0.5, 3), []), CALM: (0.4, [])})
    return out


def main():
    content = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.environ["APPDATA"], "dcuo-rebirth", "content")
    folder = os.path.join(content, "DCGAME", "COOKEDPC", "CHARACTER", "ANIMATION2", "REBIRTH")
    flying = {name: anim_file.Clip(placed(name, flight_set.clip(which, RATE)[:-1]), loops=True, blend=0.2, whole=True) for name, which in FLYING.items()}
    for name, (which, like) in MORE.items():
        flying[name] = anim_file.Clip(placed(like, flight_set.clip(which, RATE)[:-1]), loops=True, blend=0.2, whole=True)
    flying[BRAKE] = brake()
    flying[SHOOTS] = anim_file.Clip(placed(SHOOTS, flight_set.clip("Boost", RATE)[:-1]), loops=True, blend=0.15, whole=True)
    flying[WINDS_UP] = anim_file.Clip(placed(WINDS_UP, boost().poses), blend=0.12, whole=True)
    moves = {**{name: cut(name) for name in CUTS}, **jump()}
    # Going aside and back stays whoever the hero walks like: only the moves for going ahead are in a file of their own.
    walking = {name: anim_file.Clip(foot_set.clip(name), loops=True, blend=0.15) for name in foot_set.STEPS}
    ahead = {name: walking.pop(name) for name in ("WALK01", "JOG01", "RUN01")}
    acting = {name: anim_file.Clip(poses, loops=loops, blend=0.2, whole=True) for name, (poses, loops) in roles.clips().items()}
    single = [(whole, {name: anim_file.Clip(poses, loops=loops, blend=0.2 if loops else 0.05, whole=not loops) for name, (poses, loops) in all_of.items()}, ((), ())) for whole, all_of in {**roles.files(), **borrowed_sets.files()}.items()]
    # Weapons made of other games' moves: with the marks that DCUO's own blows have.
    single += [(whole, {name: anim_file.Clip(poses, blend=0.07, whole=True, marks=marks) for name, (poses, marks) in all_of.items()}, ((), ())) for whole, all_of in borrowed_fights.files().items()]
    thrown = {name: anim_file.Clip(poses, loops=loops, blend=0.12, whole=True) for name, (poses, loops) in borrowed_sets.reactions().items()}
    # Its board is at the height of the root of the body, where DCUO has the feet of whoever skims.
    single.append((SURF, {name: anim_file.Clip(surf.clip(which, RATE)[:-1], loops=True, blend=0.28, whole=True) for name, which in surf.NAMES.items()}, ((), ())))
    # Crawling on walls, in the places of DCUO's climbing.
    single.append((WEB, {name: anim_file.Clip(poses[:-1] if loops else poses, loops=loops, blend=0.16, whole=True) for name, (poses, loops) in ((name, crawl.clip(name, RATE)) for name in crawl.NAMES)}, ((), ())))
    for whole, clips, (tree, others) in [(FLIGHT, flying, (flight_tree.pieces(), ())), (MOVES, {**moves, **walking, **acting, **thrown}, foot_tree.pieces()), (FOOT, ahead, ((), ()))] + single:
        path = os.path.join(folder, whole.split(".")[0] + ".UPK")
        worst, far = anim_file.write(path, whole, clips, tree, others)
        print("%s: %d animations; read back within %.2f degrees and %.4f units" % (whole, len(clips), worst, far))
        for name, clip in clips.items():
            print("   %-32s %.2f s" % (name, len(clip.poses) / RATE))
        if whole == FLIGHT:
            slots = flight_tree.check(path, tree, clips)
            print("the tree %s.%s: %d slots play something" % (whole.split(".")[0], flight_tree.NAME, slots))


if __name__ == "__main__":
    main()
