"""How a hero walks, runs and sprints any way: the moves Zenith City walks with (Unreal's Game Animation Sample, tools/unreal_moves.py).

DCUO only has moves for going ahead. Each of ours is one whole round of steps, beginning with the left foot at its highest, so
that going ahead and going aside can be mixed while the hero walks in between (tools/foot_tree.py). Private use only.
"""
import functools
import math

import motion
import moves
from superjump import back, rot

RATE = moves.RATE
# name in the game: (their move, how fast it goes by itself, how fast it counts as, the least and most a round takes)
STEPS = {
    "WALK01": ("M_Neutral_Walk_Loop_F", 200, 200), "REBIRTHWALKBACK": ("M_Neutral_Walk_Loop_B", 150, 165), "REBIRTHWALKLEFT": ("M_Neutral_Walk_Loop_LL", 180, 180), "REBIRTHWALKRIGHT": ("M_Neutral_Walk_Loop_RR", 180, 180),
    "JOG01": ("M_Neutral_Run_Loop_F", 500, 500), "REBIRTHJOGBACK": ("M_Neutral_Run_Loop_B", 300, 370), "REBIRTHJOGLEFT": ("M_Neutral_Run_Loop_LL", 350, 420), "REBIRTHJOGRIGHT": ("M_Neutral_Run_Loop_RR", 350, 420),
    "RUN01": ("M_Neutral_Sprint_Loop_F", 700, 700),
}
# What one round of steps can take, in seconds, for the search of it.
ROUND = {"Walk": (0.75, 1.5), "Run": (0.45, 0.95), "Sprint": (0.4, 0.85), "Crouch": (0.7, 1.6)}


def lifts(poses):
    """How much higher the left foot is than the right one, picture by picture."""
    out = []
    for pose in poses:
        at = moves.placed(pose)
        out.append(at["LEFTANKLE"][1][2] - at["RIGHTANKLE"][1][2])
    return out


def far(a, b):
    """How unlike two poses are."""
    return sum(1 - abs(sum(x * y for x, y in zip(a[bone][0], b[bone][0]))) for bone in a if "HAND" not in bone)


@functools.lru_cache(None)
def one_round(name):
    """The pictures of a single round of steps of a longer move, that end as they begin."""
    low, high = next((times for word, times in ROUND.items() if "_%s_" % word in name), ROUND["Walk"])
    length = moves.length(name)
    poses = [moves.moved(name, n / RATE) for n in range(int(length * RATE) + 1)]
    # A pose and the one a round later are the same: the shortest time for which that is so all along.
    best = None
    for count in range(round(low * RATE), round(high * RATE) + 1):
        if count + 4 >= len(poses):
            break
        unlike = sum(far(poses[n], poses[n + count]) for n in range(0, len(poses) - count, 3)) / len(range(0, len(poses) - count, 3))
        if best is None or unlike < best[0] * 0.97:
            best = (unlike, count)
    count = best[1]
    up = lifts(poses)
    begin = max(range(0, len(poses) - count), key=lambda n: up[n])
    out = []
    # What little is missing between the end and the beginning is spread over the last third.
    for n in range(count):
        t = max(0.0, (n - count * 0.67) / (count * 0.33))
        a = poses[begin + n]
        if t > 0 and begin + n - count >= 0:
            a = mixed(a, poses[begin + n - count], t)
        out.append(a)
    return tuple(out), best[0]


def mixed(a, b, t):
    return {bone: (motion.blend(a[bone][0], b[bone][0], t), motion.slide(a[bone][1], b[bone][1], t) if a[bone][1] is not None else None) for bone in a}


def timed(poses, count):
    """A loop played faster or slower: so many pictures instead."""
    out = []
    for n in range(count):
        x = n * len(poses) / count
        k, t = int(x), x - int(x)
        out.append(mixed(poses[k], poses[(k + 1) % len(poses)], t) if t > 1e-3 else poses[k])
    return out


def centred(poses):
    """The hips over the middle of the hero, whatever way it goes, and the sway of them kept."""
    root = poses[0]["ROOT"][0]
    at = [rot(root, p["HIPS"][1]) for p in poses]
    middle = [sum(p[k] for p in at) / len(at) for k in range(2)]
    return [dict(p, HIPS=(p["HIPS"][0], rot(back(root), (x - middle[0], y - middle[1], z)))) for p, (x, y, z) in zip(poses, at)]


def clip(name):
    theirs, own, counts = STEPS[name]
    poses, _ = one_round(theirs)
    # Played as fast as its neighbours it goes as far as they do.
    return centred(moves.stood(timed(list(poses), max(8, round(len(poses) * own / counts)))))


def speed(name):
    """How fast one goes who walks like that, in cm/s: from how far the move takes its body."""
    place = lambda t: moves.placed(moves.moved(name, t, still=False))["HIPS"][1]  # noqa: E731
    a, b = place(0.0), place(moves.length(name))
    return math.hypot(b[0] - a[0], b[1] - a[1]) / moves.length(name)


def gait(name, whole):
    """A way to walk for playing a role: one round of its steps, or all of a move that does something else on the way."""
    poses = moves.clip(name, loops=True) if whole else list(one_round(name)[0])
    # The tree plays it as it is here for a hero as fast as that slot counts as, and slower for a slower one.
    return centred(moves.stood(timed(poses, max(12, round(len(poses) * speed(name) / STEPS["WALK01"][2])))))


if __name__ == "__main__":
    for name, (theirs, own, counts) in STEPS.items():
        poses, unlike = one_round(theirs)
        ours = clip(name)
        up = lifts(ours)
        print("%-18s %-26s a round of %.2f s (unlike %.4f), ours %.2f s, left foot highest at %.2f, hips at %.0f to %.0f" % (name, theirs, len(poses) / RATE, unlike, len(ours) / RATE, max(range(len(up)), key=lambda n: up[n]) / len(ours), min(moves.placed(p)["HIPS"][1][2] for p in ours), max(moves.placed(p)["HIPS"][1][2] for p in ours)))
