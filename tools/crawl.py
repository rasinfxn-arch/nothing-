"""Crawling on walls like a spider: low to the wall, knees and elbows out, hands and toes planted, head first wherever it goes. And how he waits
there: one arm comes off the wall and hangs, and he looks back over that shoulder. And how he waits on his web when a swing has died down: head
down, the knees far out, the soles together on the line (`hangs`).

Everything is posed on a wall WALL ahead of the body's middle, where DCUO has it for whoever climbs with acrobatics (measured on its own moves:
palms at 64 and ankles at 52 to 58). The moves take the place of DCUO's climbing (`NAMES`), so the game itself keeps the body on the wall, and
every other player sees it. What goes up is turned around the wall's own way out for every other way.

    python tools/crawl.py        says where hands and feet are, and how far any wrist is bent
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import motion  # noqa: E402
import moves  # noqa: E402
import swing  # noqa: E402
from flight import back, mul, rot, skeleton, spun  # noqa: E402
from surf import BENDS, TURNS, X, Y, Z, add, cross, dot, framed, long, palm, rest, split, unit  # noqa: E402

WALL = 69.0
# How far a wrist is off the wall with the palm on it, and an ankle with only the ball of the foot there.
PALM, BALL = 5.5, 14.5
# The body turns around this height, so that its middle stays where it is.
MIDDLE = 106.0
SPREAD = (-10, 9, 7, 9, 12)
HANGS = (12, 20, 30, 38, 44)
SIDES = (("LEFT", 1), ("RIGHT", -1))


def soft(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * x * (x * (6 * x - 15) + 10)


def reached(hips, p, hands, feet):
    """All bones, for where the hips, the wrists and the ankles are. `hands`: {side: (wrist, elbow points, fingers point or None, what the fingers
    do)}; a hand that points is flat on the wall. `feet`: {side: (ankle, knee points, toes point)}."""
    middle, body, p = (0.0, 0.0, 100.0), skeleton()[0], dict(p, wall=True)
    lengths = {}
    for side, out in SIDES:
        for limb, (a, b, c) in (("", ("SHOULDER", "ELBOW", "WRIST")), (" leg", ("HIP", "KNEE", "ANKLE"))):
            lengths[side.lower() + limb] = long(add(rest(side + b)[1], rest(side + a)[1], -1)) + long(add(rest(side + c)[1], rest(side + b)[1], -1))
        p["by " + side.lower()], p[side.lower() + " wrist"], p[side.lower() + " hand"] = (1.0,), (0, 0), hands[side][3]
        p.setdefault(side.lower(), ((0.5, 0.5, 0.5), 0.8, (1, 0, 0)))
        p.setdefault(side.lower() + " leg", ((0.5, 0.5, -0.5), 0.7, (1, 0, 0)))
    flip = lambda v, out: (v[0] * out, v[1], v[2])  # noqa: E731
    moved = lambda v: add(add(v, hips, -1), middle)  # noqa: E731
    # A shoulder goes along with its arm, so where the arm begins is known only when it is there: three times is enough.
    for _ in range(4):
        pose = swing.pose(p)
        now = moves.placed(pose)
        turned = mul(now["HIPS"][0], back(rest("HIPS")[0]))
        for side, out in SIDES:
            at, elbow, points, _ = hands[side]
            way = add(moved(at), now[side + "SHOULDER"][1], -1)
            p[side.lower()] = (flip(unit(way), out), long(way) / lengths[side.lower()], flip(elbow, out))
            at, knee, _ = feet[side]
            way = add(moved(at), now[side + "HIP"][1], -1)
            p[side.lower() + " leg"] = (flip(rot(back(turned), unit(way)), out), long(way) / lengths[side.lower() + " leg"], flip(rot(back(turned), knee), out))
            if points:
                # How the forearm has to turn for that hand: the game's bone for it turns along.
                p[side.lower() + " wrist"] = (0, flat(now, side, points)[1] * out)
    out_ = dict(pose)
    for side, out in SIDES:
        _, _, points, _ = hands[side]
        if points:
            hand = flat(now, side, points)[0]
            out_[side + "WRIST"] = (motion.unit(mul(back(now[side + "ELBOW"][0]), hand)), None)
        toes = feet[side][2]
        # The toes lie on the wall, the heel stands off it.
        foot = mul(framed(unit(toes), unit(cross(unit(toes), X if abs(toes[0]) < 0.9 else Z))), back(framed(Y, cross(Y, X))))
        foot = upright(now, side, unit(toes)) or foot
        ankle = mul(foot, rest(side + "ANKLE")[0])
        out_[side + "ANKLE"] = (motion.unit(mul(back(now[side + "KNEE"][0]), ankle)), None)
        ball = mul(mul(foot, spun(X, 38)), rest(side + "FOOT")[0])
        out_[side + "FOOT"] = (motion.unit(mul(back(ankle), ball)), None)
    root = out_["ROOT"][0]
    out_["HIPS"] = (out_["HIPS"][0], rot(back(root), hips))
    return out_


def flat(now, side, points):
    """A hand flat on the wall, its fingers that way: how it is turned in the world, and how much of that is around the forearm. No further than a
    wrist goes: what is too much, the palm comes off the wall."""
    along, looks = palm(side)
    lower = mul(now[side + "ELBOW"][0], back(rest(side + "ELBOW")[0]))
    hand = mul(framed(unit(points), Y), back(framed(along, looks)))
    axis = unit(add(rest(side + "WRIST")[1], rest(side + "ELBOW")[1], -1))
    bend, degrees = split(mul(back(lower), hand), axis)
    angle = 2 * math.degrees(math.acos(min(abs(bend[3]), 1.0)))
    if angle > BENDS + 12:
        bend = motion.blend((0.0, 0.0, 0.0, 1.0), bend, (BENDS + 12) / angle)
    degrees_ = min(max(degrees, -TURNS), TURNS)
    return mul(mul(mul(lower, bend), spun(axis, degrees_)), rest(side + "WRIST")[0]), degrees_


def upright(now, side, toes):
    """A foot whose toes point that way, turned around that as its shin has it."""
    lower = mul(now[side + "KNEE"][0], back(rest(side + "KNEE")[0]))
    up = rot(lower, Z)
    if abs(dot(up, toes)) > 0.97:
        return None
    return mul(framed(toes, up), back(framed(Y, Z)))


def turned(pose, degrees):
    """The same, turned around the way out of the wall: 0 up, 90 to the left, 180 head down."""
    q, root = spun(Y, degrees), pose["ROOT"][0]
    hips, at = mul(root, pose["HIPS"][0]), rot(root, pose["HIPS"][1])
    at = add(rot(q, add(at, (0, 0, MIDDLE), -1)), (0, 0, MIDDLE))
    return dict(pose, HIPS=(motion.unit(mul(back(root), mul(q, hips))), rot(back(root), at)))


# ---- on its way up: one hand and the other foot at a time

# For how much of a round a hand or a foot holds, and how far it comes in that.
HOLDS, STRIDE, STEP = 0.56, 74.0, 64.0


def track(u, far, lifts):
    """One hand or foot: how far up it is, and how far off the wall."""
    u %= 1.0
    if u < HOLDS:
        return far * (0.5 - u / HOLDS), 0.0
    s = (u - HOLDS) / (1 - HOLDS)
    # It snaps up and is there a little early.
    k = soft(min(s / 0.86, 1.0))
    return far * (k - 0.5), lifts * math.sin(math.pi * min(s / 0.9, 1.0)) ** 0.8


def crawl(u):
    """A round of crawling up, `u` from 0 to 1. The right hand lets go at the same time as the left foot, the back winds from one to the other."""
    wave = lambda off: math.sin(2 * math.pi * (u + off))  # noqa: E731
    hands, feet = {}, {}
    for side, out in SIDES:
        late = 0.0 if side == "RIGHT" else 0.5
        up, off = track(u + late, STRIDE, 15)
        # A reaching hand comes in over the head, a pushing one goes out at the ribs.
        wide = 37 - 7 * (up / STRIDE) + 4 * (off / 15)
        hands[side] = ((out * wide, WALL - PALM - off, 166 + up), (out * 1.0, -0.62, -0.55), (out * (0.30 - 0.1 * up / STRIDE), 0.0, 1.0), SPREAD if off < 6 else (4, 16, 20, 24, 28))
        up, off = track(u + late + 0.46, STEP, 13)
        # The knee comes far out and up to the elbow.
        folds = 0.5 + up / STEP
        feet[side] = ((out * (40 + 9 * folds), WALL - BALL - off, 62 + up), (out * 1.0, -0.42 - 0.2 * folds, 0.25 + 0.75 * folds), (out * 0.74, 0.58, 0.40 - 0.2 * (1 - folds)))
    # When the right hand is high the chest leans to the left and the hips go to the right: a lizard's back.
    side = wave(0.18)
    p = {"pelvis": (-15 * side, 16 + 4 * wave(0.5), 17 * wave(0.10)), "chest": (17 * side, 4 - 5 * wave(0.25), -18 * wave(0.14)), "look": (10 * wave(0.05), 52 + 4 * abs(wave(0)), 7 * side), "toes": (0, 0), "feet": (0, 0, 0, 0)}
    hips = (-6.5 * wave(0.10), 33 + 2.2 * math.cos(4 * math.pi * u), MIDDLE - 2 + 3.0 * math.cos(4 * math.pi * (u + 0.1)))
    return reached(hips, p, hands, feet)


# ---- waiting on the wall

def over(t, *keys):
    """A number, or a few, that go from one key to the next and rest there: (when it gets going, when it is there, what)."""
    value = keys[0]
    for begins, ends, to in keys[1:]:
        s = soft((t - begins) / (ends - begins))
        value = tuple(a + (b - a) * s for a, b in zip(value, to)) if isinstance(to, tuple) else value + (to - value) * s
    return value


WAITS = 8.0


def spring(t, begins, fast, dies):
    """What is left of a swing that began then."""
    return math.exp(-dies * (t - begins)) * math.sin(2 * math.pi * fast * (t - begins)) if t > begins else 0.0


def wait(t):
    """Low on the wall with both knees out. Then the right arm comes off, and he opens like a door: he hangs from the long left arm with that hip at
    the wall, the right shoulder and the right knee come out into the street, and he looks over that shoulder, where nothing is in the way: down,
    along the street, and up. Then he turns to the wall once more. 8 seconds, round and round."""
    t %= WAITS
    w = 2 * math.pi / WAITS
    breath = math.sin(w * 3 * t)
    # When each part goes: the head first, the chest pulls the arm off, and the arm swings on for a while.
    off, home = 0.55, 6.5
    leans = over(t, 0.0, (off, off + 0.70, 1.0), (home + 0.05, home + 0.8, 0.0))
    arm = over(t, 0.0, (off + 0.08, off + 0.72, 1.0), (home + 0.12, home + 0.74, 0.0))
    # Turned to the right, which is where the arm came off; the neck does the last of it, never more than seventy degrees from the chest.
    look = over(t, (-4.0, 34.0, 0.0), (off - 0.35, off + 0.35, (58.0, 4.0, 6.0)), (off + 0.35, off + 0.95, (112.0, -20.0, 8.0)), (2.7, 3.4, (126.0, 2.0, 0.0)), (4.3, 4.9, (98.0, 24.0, -8.0)), (5.5, 5.9, (104.0, -8.0, 4.0)),
                (home - 0.25, home + 0.5, (-8.0, 44.0, 4.0)), (7.45, 7.98, (-4.0, 34.0, 0.0)))
    loose = 11 * spring(t, off + 0.55, 0.85, 1.0) + 3.5 * math.sin(w * 4 * t + 1) * arm
    sways = math.sin(w * 2 * t) * leans
    p = {"pelvis": (8 + 24 * leans + 1.5 * sways, 12 - 6 * leans, -5 - 5 * leans + 1.2 * breath), "chest": (4 + 54 * leans + 2.5 * sways + 0.05 * loose, 5 - 14 * leans + 1.8 * breath, 6 + 9 * leans - 0.12 * loose),
         "look": (look[0] + 1.5 * math.sin(w * 5 * t), look[1] + 1.2 * breath, look[2]), "toes": (0, 0), "feet": (0, 0, 0, 0)}
    hips = (1 + 9 * leans + 1.0 * sways, 35 - 5 * leans - 1.2 * breath, 90 - 5 * leans - 1.3 * breath)
    on, free = (-30.0, WALL - PALM, 160.0), (-25.0 - 0.35 * loose, -27.0 - 0.9 * loose, 80.0 + 0.10 * abs(loose))
    # Off the wall it makes a bow past the ribs, not a straight line through them.
    bow = 20 * math.sin(math.pi * min(max(arm, 0), 1))
    right = tuple(a + (b - a) * arm for a, b in zip(on, free))
    right = (right[0] - bow, right[1] - 0.4 * bow, right[2])
    hand = tuple(a + (b - a) * arm for a, b in zip(SPREAD, HANGS))
    hands = {"LEFT": ((29.0 - 3 * leans, WALL - PALM, 176.0), (1.0, -0.7 + 0.2 * leans, -0.35 - 0.3 * leans), (0.14, 0.0, 1.0), SPREAD), "RIGHT": (right, (-1.0, -0.75 - 0.5 * arm, -0.5 + 0.35 * arm), (-0.3, 0.0, 1.0) if arm < 0.12 else None, hand)}
    feet = {"LEFT": ((36.0, WALL - BALL, 62.0), (1.0, -0.42, 0.66), (0.72, 0.58, 0.40)), "RIGHT": ((-31.0, WALL - BALL + 1, 38.0), (-1.0, -0.62 - 0.35 * leans, 0.30), (-0.70, 0.62, 0.34))}
    return reached(hips, p, hands, feet)


def lands(t, takes):
    """Onto the wall: it takes him with all fours, the back gives in, and he is where he waits."""
    s = soft(t / takes)
    hands = {side: ((out * (46 - (17 if side == "LEFT" else 16) * s), WALL - PALM, 176 - (0 if side == "LEFT" else 16) * s), (out, -0.7, -0.4), (out * 0.3, 0, 1), SPREAD) for side, out in SIDES}
    feet = {"LEFT": ((46 - 10 * s, WALL - BALL, 78 - 16 * s), (1.0, -0.42, 0.66), (0.72, 0.58, 0.40)), "RIGHT": ((-46 + 15 * s, WALL - BALL, 72 - 34 * s), (-1.0, -0.62, 0.30), (-0.70, 0.62, 0.34))}
    p = {"pelvis": (8 * s, 20 - 8 * s, -5 * s), "chest": (4 * s, 16 - 11 * s, 6 * s), "look": (-4 * s, 30 + 4 * s, 0), "toes": (0, 0), "feet": (0, 0, 0, 0)}
    return reached((1 * s, 22 + 13 * s + 6 * math.sin(math.pi * s), 112 - 22 * s), p, hands, feet)


# ---- waiting on the web

# So far before his hips the line comes down, and how high the hips are.
LINE, HIGH = 15.0, 112.0


def hangs(t):
    """Head down on the web, the soles together on it and both hands below them; it turns him a little, this way and that. Then one hand lets go, the
    arm hangs past his head, and he has a look around. 8 seconds, round and round."""
    t %= WAITS
    w = 2 * math.pi / WAITS
    breath = math.sin(w * 3 * t)
    off, home = 2.0, 6.3
    free = over(t, 0.0, (off, off + 0.75, 1.0), (home, home + 0.7, 0.0))
    look = over(t, (0.0, -6.0, 0.0), (off + 0.15, off + 0.75, (48.0, 10.0, -8.0)), (off + 2.0, off + 2.6, (-40.0, 4.0, 10.0)), (home - 0.1, home + 0.6, (0.0, -6.0, 0.0)))
    loose = 9 * spring(t, off + 0.6, 0.8, 0.9) + 3.5 * math.sin(w * 4 * t + 0.6) * free
    p = {"rolls": (180, 180), "pelvis": (5 * free, 20 + 1.5 * breath, 3 * math.sin(w * t)), "chest": (16 * free + 0.2 * loose, 30 - 12 * free + 2.5 * breath, 9 * free + 0.3 * loose), "look": (look[0], look[1] + breath, look[2] + 0.3 * loose), "toes": (0, 0), "feet": (0, 0, 0, 0)}
    hips = (0.0, 0.0, HIGH + 0.8 * breath)
    grip = {"LEFT": (-2.5, LINE, HIGH - 9), "RIGHT": (2.5, LINE, HIGH + 1)}
    down = (33 + 0.5 * loose, 12 + loose, HIGH - 101 + 0.05 * loose * loose)
    bow = 22 * math.sin(math.pi * min(max(free, 0), 1))
    right = tuple(a + (b - a) * free for a, b in zip(grip["RIGHT"], down))
    right = (right[0] + bow, right[1] + 0.5 * bow, right[2])
    hand = tuple(a + (b - a) * min(1, 2.2 * free) for a, b in zip(swing.GRIP, HANGS))
    hands = {"LEFT": (grip["LEFT"], (-1.0, -0.15, -0.25), None, swing.GRIP), "RIGHT": (right, (1.0, -0.15 - 0.4 * free, -0.25 + 0.6 * free), None, hand)}
    feet = {side: ((-out * 6.5, LINE - 1, HIGH + 47 + (3 if out > 0 else 0)), (-out * 1.0, 0.42, 0.10 + 0.03 * breath), (-out * 0.42, 0.18, 0.88)) for side, out in SIDES}
    pose, root = reached(hips, p, hands, feet), (0.0, 0.0, 0.0, 1.0)
    # The line turns him, and he swings on it a little.
    q = mul(mul(spun(X, 2.4 * math.sin(w * 2 * t)), spun(Y, 1.8 * math.sin(w * t + 1))), spun(Z, 17 * math.sin(w * t) + 6 * math.sin(w * 2 * t + 0.5)))
    top, root = (0.0, LINE, HIGH + 60), pose["ROOT"][0]
    at = add(rot(q, add(rot(root, pose["HIPS"][1]), top, -1)), top)
    return dict(pose, HIPS=(motion.unit(mul(back(root), mul(q, mul(root, pose["HIPS"][0])))), rot(back(root), at)))


# How long it takes over the edge, as `ROUNDS` in the game's layer has it, and until it stands.
VAULT = 0.84


def vault(t):
    """Over the edge of a roof: both hands take it, he shoots up, the knees come through between the arms, and he is down on both feet."""
    c = lambda *keys: over(t, *keys)  # noqa: E731
    lean = c(8.0, (0.04, 0.24, 46.0), (0.30, 0.52, 14.0), (0.52, 0.66, 40.0), (0.66, VAULT, 6.0))
    hips = (0.0, c(33.0, (0.02, 0.22, 14.0), (0.24, 0.46, 2.0), (0.46, 0.60, -14.0), (0.62, VAULT, 0.0)), c(104.0, (0.0, 0.20, 116.0), (0.24, 0.42, 110.0), (0.44, 0.62, 62.0), (0.64, VAULT, 96.0)))
    p = {"pelvis": (0, lean * 0.55, 0), "chest": (c(0.0, (0.10, 0.34, 9.0), (0.40, 0.66, 0.0)), lean * 0.75, 0), "look": (0, c(34.0, (0.1, 0.4, 6.0), (0.55, VAULT, 0.0)), 0), "toes": (0, 0), "feet": (0, 0, 0, 0)}
    hands, feet = {}, {}
    for side, out in SIDES:
        late = 0.0 if side == "LEFT" else 0.035
        k = lambda *keys: over(t - late, *keys)  # noqa: B023, E731
        at = k((out * 31.0, 62.0, 188.0), (0.02, 0.20, (out * 33.0, 50.0, 92.0)), (0.22, 0.40, (out * 36.0, 2.0, 62.0)), (0.42, 0.58, (out * 50.0, -12.0, 80.0)), (0.62, VAULT - late, (out * 35.0, 7.0, 84.0)))
        hands[side] = (at, (out * 1.0, -0.8, k(-0.4, (0.0, 0.2, 0.25), (0.42, 0.6, -0.2))), (out * 0.15, 0.85, 0.35) if 0.10 < t < 0.36 else None, k(SPREAD, (0.36, 0.55, (10, 16, 24, 30, 36))))
        down = 9.5 if side == "LEFT" else 10.0
        at = k((out * 36.0, WALL - BALL, 50.0), (0.02, 0.18, (out * 27.0, 40.0, 50.0)), (0.18, 0.36, (out * 17.0, 46.0, 74.0)), (0.38, 0.55, (out * 17.0, 8.0 + 7 * out, down)))
        feet[side] = (at, (out * k(0.95, (0.1, 0.3, 0.25), (0.45, 0.6, 0.42)), 1.0, k(0.5, (0.1, 0.35, 0.7), (0.4, 0.6, 0.15))), (out * 0.2, 1.0, k(0.2, (0.0, 0.2, -0.5), (0.3, 0.5, -0.02))))
    return reached(hips, p, hands, feet)


# The eight ways on a wall, for the game's layer: pictures of a round, and how far each is turned. To the side the head stays a little up.
WAYS = 17
TURNED = (0, -40, -80, -132, -180, 132, 80, 40)


# DCUO's names: how many pictures, and which way it goes. Its tree plays the way aside for both sides, for the left one in a mirror.
ROUND = 14
NAMES = {"ACROBATICWALLIDLE01": None, "ACROBATICWALLRUNUP01": 0, "ACROBATICWALLRUNDOWN01": 180, "ACROBATICWALLRUNSIDE01": -78, "ACROBATICWALLJUMPLANDING01": None}


def clip(name, rate=30):
    """(the pictures of a move, whether it goes round): the last like the first if it does."""
    if name == "vault":
        return [vault(n / rate) for n in range(round(VAULT * rate) + 1)], False
    if name.startswith("way"):
        return [turned(crawl(n / WAYS), TURNED[int(name[3:])]) for n in range(WAYS + 1)], True
    if name == "ACROBATICWALLIDLE01":
        return [wait(n / rate) for n in range(round(WAITS * rate) + 1)], True
    if name == "ACROBATICWALLJUMPLANDING01":
        return [lands(n / rate, 7 / rate) for n in range(8)], False
    return [turned(crawl(n / ROUND), NAMES[name]) for n in range(ROUND + 1)], True


if __name__ == "__main__":
    for name in [*NAMES, "vault"] + ["way%d" % n for n in range(8)]:
        poses = clip(name)[0]
        worst, through = 0.0, 0.0
        for pose in poses:
            now = moves.placed(pose)
            for side, _ in SIDES:
                worst = max(worst, 2 * math.degrees(math.acos(min(abs(mul(back(mul(now[side + "ELBOW"][0], back(rest(side + "ELBOW")[0]))), mul(now[side + "WRIST"][0], back(rest(side + "WRIST")[0])))[3]), 1))))
            through = max(through, max(place[1] for _, place in now.values()))
        print("%-28s %3d pictures, a wrist at most %3.0f degrees, the furthest bone at %.0f of %.0f" % (name, len(poses), worst, through, WALL))
