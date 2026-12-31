"""Riding a surfboard, for a hero who skims: every way of it is a move of our own, posed here joint by joint.

"Ahead" is the pose of the surfer the crew picked, measured on that model: the hips far over a deep front knee, the leg behind long with its heel
up, the pelvis sideways while the upper back curls over the toes, both arms out, the hand ahead bent up. The others are ways people really
surf: they sit back into a turn on the heels, draw a hand through the water on the toes, grab the rail going up, drop in, stall on the tail.
The feet stand on the board and stay there, whatever the body does: legs and arms are bent for it (`bent`). Left foot ahead.

`SET` says how each way looks; DCUO asks for them by the names in `NAMES` (its tree for skimming has a slot for each).

    python tools/surf_film.py OUT-FOLDER [stills]      a film of all of them in Blender
"""
import math

import motion
from flight import back, mul, rot, skeleton, spun

NAMES = {"DISCFLYIDLE01": "Idle", "DISCFLYSLOW01": "Ahead", "DISCFLYBOOST01": "Fast", "DISCFLYSLOWL01": "Left", "DISCFLYSLOWR01": "Right", "DISCFLYBACK01": "Back", "DISCFLYUP01": "Up", "DISCFLYDOWN01": "Down"}
# How high an ankle is over the sole.
ANKLE = 12.1
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)


def add(a, b, much=1.0):
    return tuple(x + y * much for x, y in zip(a, b))


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def long(a):
    return math.sqrt(dot(a, a))


def unit(a):
    n = long(a) or 1.0
    return tuple(x / n for x in a)


def framed(along, aside):
    """The turn that brings x onto `along` and y as near to `aside` as that allows."""
    x = unit(along)
    y = unit(add(aside, x, -dot(aside, x)))
    z = cross(x, y)
    m = [[x[i], y[i], z[i]] for i in range(3)]
    t = m[0][0] + m[1][1] + m[2][2]
    if t > 0:
        s = math.sqrt(t + 1) * 2
        return motion.unit(((m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s, s / 4))
    i = max(range(3), key=lambda k: m[k][k])
    j, k = (i + 1) % 3, (i + 2) % 3
    s = math.sqrt(max(1 + m[i][i] - m[j][j] - m[k][k], 1e-9)) * 2
    v = [0.0] * 4
    v[i], v[j], v[k], v[3] = s / 4, (m[j][i] + m[i][j]) / s, (m[k][i] + m[i][k]) / s, (m[k][j] - m[j][k]) / s
    return motion.unit(tuple(v))


# x is to the left, y ahead, z up. Angles in degrees, lengths in centimeters. A turn counts to the right; a lean over the toes, which are on the
# right, counts up.
STILL = {
    # The board: its nose up, and over to the left.
    "nose": 0, "tilt": 0,
    # Where the feet stand along the board, how far each is turned to the right of straight ahead, and how far each heel is up.
    "feet": (50, -50), "toes": (14, 88), "heels": (0, 22),
    # Where the knees point.
    "knees": ((-0.15, 1, 0.25), (-1, 0.25, 0.4)),
    # The hips over the board. The turn, the lean ahead and the lean over the toes of the hips and of the chest; and where the head looks: to
    # the right, up, and how far it lies on its side.
    "hips": (5, 31, 70), "pelvis": (88, 2, 4), "chest": (72, 20, 48), "look": (2, 3, -8),
    # Each arm: which way the hand is from its shoulder, how much of its length that is, where the elbow points. Here, as measured, along the
    # board, with which way the fingers point and where the palm looks. All others are told from the chest (`arms`): away from the body, to the
    # front, up; and the hands from the forearm (`wrists`): how far they are bent up, and turned. That way no arm ever goes where none can.
    "left": ((-0.14, 0.97, -0.18), 0.955, (1, 0, 0.15)), "left hand": ((-0.22, 0.72, 0.66), (0.05, 0.62, -0.78)),
    "right": ((-0.20, -0.97, 0.05), 0.925, (1, -0.1, 0.25)), "right hand": ((-0.72, -0.68, -0.08), (0.05, -0.35, -0.93)),
    # How far the fingers of each hand are curled, a joint: open hands, never fists.
    "curls": (9, 13),
    # How much of the board's tilt the body goes along with.
    "with": 0.55,
    # What lives in it: how long it takes to come round, bumps it rides over (when, how hard), and how much it sways, breathes and trembles.
    "takes": 4.2, "bumps": ((1.1, 0.8), (3.0, 1.0)), "sway": 1.0, "breath": 1.0, "wind": 0.5,
}
SET = {
    # Floating on the spot: tall, at ease, the weight on the leg behind, open hands.
    "Idle": {"feet": (30, -30), "toes": (34, 84), "heels": (0, 0), "knees": ((-0.35, 1, 0), (-1, 0.35, 0)), "hips": (3, -5, 100), "pelvis": (64, -3, 1), "chest": (36, -4, 1), "look": (-2, 2, 0),
             "arms": (((0.24, 0.06, -0.97), 0.985, (0.35, -1, 0)), ((0.28, 0.12, -0.95), 0.98, (0.35, -1, 0))), "wrists": ((4, 12), (6, 16)),
             "curls": (17, 19), "bumps": ((2.6, 0.25),), "sway": 1.3, "breath": 2.2, "wind": 0.05, "takes": 5.6},
    # As the surfer rides.
    "Ahead": {},
    # A boost: the lunge of a sprinter, as measured on the second surfer the crew picked. The chest is far down over the front knee, the leg behind
    # one line with the back, on the ball of its foot; one arm ahead and bent, the other one thrown back. Open hands, though that surfer has a fist.
    "Fast": {"nose": -2, "feet": (36, -57), "toes": (2, 28), "heels": (0, 46), "knees": ((-0.03, 1, -0.08), (-0.6, 0.6, -0.5)), "hips": (-3, 32, 65), "pelvis": (7, 50, -9), "chest": (-6, 63, -12), "look": (0, 1, 2),
             "arms": (((0.48, -0.58, -0.66), 0.965, (0.15, -0.5, 0.85)), ((0.46, 0.72, 0.30), 0.836, (0.55, -0.35, -0.75))), "wrists": ((-4, 6), (6, 4)),
             "curls": (8, 17), "with": 0.8, "bumps": ((0.5, 0.45), (1.5, 0.6), (2.2, 0.35)), "sway": 0.45, "breath": 0.4, "wind": 1.5, "takes": 2.8},
    # Into the turn on the heels: it sits down behind the board as on a chair, the hand ahead leads into the turn, the other one holds against it.
    "Left": {"tilt": 34, "feet": (42, -44), "toes": (30, 86), "heels": (0, 0), "knees": ((-0.55, 0.9, 0.3), (-1, 0.2, 0.5)), "hips": (24, -2, 57), "pelvis": (80, 4, 22), "chest": (52, 14, 34), "look": (-34, 2, 14),
             "arms": (((0.88, 0.40, -0.26), 0.94, (0.1, -0.7, -0.7)), ((0.95, 0.16, 0.04), 0.925, (0, -0.75, -0.65))), "wrists": ((24, 14), (18, -10)),
             "with": 0.80, "bumps": ((1.6, 0.7),), "sway": 0.8, "wind": 0.8, "takes": 3.6},
    # And on the toes, a bottom turn: deep down over the knees, the hand behind holds the rail, the other one shows where to.
    "Right": {"tilt": -34, "feet": (44, -48), "toes": (26, 80), "heels": (4, 26), "knees": ((-0.7, 0.9, 0), (-1, 0.6, -0.1)), "hips": (3, 2, 45), "pelvis": (78, 6, 30), "chest": (56, 20, 58), "look": (28, 10, -14), "grabs": (-33, -14),
              "arms": (((0.84, 0.52, 0.10), 0.93, (0.1, -0.6, -0.8)), ((0.40, 0.55, -0.73), 0.95, (0.6, -0.8, 0))), "wrists": ((20, 8), (-8, 24)),
              "with": 0.62, "bumps": ((1.5, 0.7),), "sway": 0.8, "wind": 0.8, "takes": 3.6},
    # It goes backward: the weight on the tail, the nose up, and it looks over its shoulder to where it goes, that arm ahead of it.
    "Back": {"nose": 18, "feet": (46, -40), "toes": (40, 96), "heels": (0, 0), "knees": ((-0.5, 1, 0.2), (-1, -0.35, 0.2)), "hips": (6, -24, 62), "pelvis": (94, -16, 6), "chest": (112, -18, 20), "look": (128, -4, 6),
             "arms": (((0.86, 0.50, -0.04), 0.92, (0.1, -0.6, -0.8)), ((0.95, 0.18, -0.24), 0.95, (0, -0.8, -0.6))), "wrists": ((16, 6), (28, 6)),
             "with": 0.30, "bumps": ((1.9, 0.6),), "sway": 1.0, "wind": 0.4, "takes": 4.0},
    # Up a wall of air: the front knee at the chest, one line from the hand that reaches up to the one that trails behind.
    "Up": {"nose": 42, "feet": (40, -46), "toes": (24, 84), "heels": (0, 10), "knees": ((-0.35, 1, 0.5), (-1, 0.3, 0)), "hips": (4, 12, 52), "pelvis": (78, 10, 20), "chest": (44, 34, 44), "look": (-4, 30, -6),
           "arms": (((0.66, 0.62, 0.42), 0.955, (0.5, -0.5, -0.7)), ((0.74, -0.06, -0.67), 0.95, (0.3, -0.9, -0.2))), "wrists": ((10, 0), (14, 10)),
           "with": 0.70, "bumps": ((1.2, 0.5),), "sway": 0.6, "wind": 1.0, "takes": 3.2},
    # And down it, a drop, as measured on the third: the nose down, the leg ahead long, the knee behind far out, one line from the hand that
    # points down along the board to the one high up behind.
    "Down": {"nose": -28, "tilt": -12, "feet": (62, -76), "toes": (62, 114), "heels": (0, 8), "knees": ((-0.36, 0.48, 0.8), (-0.98, 0.05, 0.22)), "hips": (15, -27, 55), "pelvis": (74, 14, -26), "chest": (86, 18, -31), "look": (12, -16, 0),
             "arms": (((0.93, 0.29, -0.22), 0.975, (0.22, -0.93, -0.29)), ((0.98, -0.19, -0.05), 0.95, (-0.15, -0.93, -0.3))), "wrists": ((8, 6), (22, -6)),
             "curls": (12, 15), "with": 0.62, "bumps": ((0.9, 0.6), (2.3, 0.4)), "sway": 0.6, "wind": 1.3, "takes": 3.2},
}


def said(name):
    return {**STILL, **SET[name]}


def hit(p, t):
    """How far the knees give at that time: down at once when the board hits a bump, and back up slowly."""
    out = 0.0
    for when, hard in p["bumps"]:
        x = (t - when) % p["takes"]
        out += hard * (x / 0.13 * math.exp(1 - x / 0.13)) if x < 1.6 else 0.0
    return out


def swings(p, t):
    """The slow way it balances, never quite even: begins and ends alike."""
    s = 2 * math.pi * t / p["takes"]
    return 0.72 * math.sin(s + 0.35 * math.sin(s + 0.8)) + 0.28 * math.sin(2 * s + 1.9)


def trembles(p, t, off):
    s = 2 * math.pi * t / p["takes"]
    n = round(p["takes"] * 4.3)
    return p["wind"] * (0.6 * math.sin(n * s + off) + 0.4 * math.sin((2 * n - 1) * s + 2.3 * off))


# Each finger is curled more than the one before it, and comes a little later.
FINGERS = {"THUMB": (0.45, 0.0), "INDEX": (0.62, 0.02), "MIDDLE": (0.95, 0.05), "RING": (1.25, 0.09), "PINKY": (1.5, 0.13)}


def arm(one, by, shakes, less):
    """An arm that goes along with the balance: higher when it counts up, and bent when it is pressed down."""
    way, reach, elbow = one
    return (add(way, (0.02 * shakes, 0, by)), reach - less, elbow)


def alive(p, t):
    """The same with life in it. What hangs on something else comes a little later: the board, the hips, the chest, the arms, the hands."""
    out, sway = dict(p), p["sway"]
    board, hips, chest, arms, hands = (swings(p, t - late) * sway for late in (0.0, 0.10, 0.22, 0.34, 0.50))
    bump, after, last = hit(p, t), hit(p, t - 0.09), hit(p, t - 0.20)
    breath = p["breath"] * math.sin(2 * math.pi * t / p["takes"] * max(1, round(p["takes"] / 2.8)))
    out["tilt"] = p["tilt"] + 3.4 * board + 0.5 * trembles(p, t, 0)
    out["nose"] = p["nose"] + 3.0 * (bump - after) + 1.3 * swings(p, t + 0.4) * sway + 0.3 * trembles(p, t, 1)
    x, y, z = p["hips"]
    out["hips"] = (x - 2.6 * hips, y + 1.4 * chest, z - 7.5 * bump + 0.7 * breath + 0.25 * trembles(p, t, 2))
    turn, ahead, aside = p["pelvis"]
    out["pelvis"] = (turn + 1.6 * hips, ahead + 2.0 * after, aside + 2.4 * hips + 2.0 * after)
    turn, ahead, aside = p["chest"]
    out["chest"] = (turn + 3.6 * chest, ahead + 4.5 * after - 0.9 * breath, aside + 2.6 * chest + 3.0 * after)
    turn, up, lies = p["look"]
    out["look"] = (turn + 1.4 * arms, up + 1.6 * (after - last) + 0.3 * trembles(p, t, 3), lies - 1.5 * hips)
    out["left"] = arm(p["left"], 0.10 * arms - 0.13 * last, trembles(p, t, 4), 0.02 * last)
    out["right"] = arm(p["right"], -0.10 * arms - 0.13 * last, trembles(p, t, 5), 0.02 * last)
    # The fingers are the last to hear of it: they close a little as the hand goes up, and spread when a bump goes through.
    out["fingers"] = [{finger: p["curls"][k] * much + 6.5 * sway * (1 if k == 0 else -1) * swings(p, t - 0.58 - late) - 7.0 * hit(p, t - 0.24 - late) + 1.6 * trembles(p, t, 8 + 3 * k + 20 * late) for finger, (much, late) in FINGERS.items()} for k in (0, 1)]
    if "arms" in p:
        out["arms"] = (arm(p["arms"][0], 0.09 * arms - 0.10 * last, trembles(p, t, 4), 0.02 * last), arm(p["arms"][1], -0.09 * arms - 0.10 * last, trembles(p, t, 5), 0.02 * last))
        out["wrists"] = tuple((bend + 7 * sway * (1 if k == 0 else -1) * hands + 12 * (last - after) + 1.5 * trembles(p, t, 6 + k), turns + 4 * sway * hands) for k, (bend, turns) in enumerate(p["wrists"]))
    for k, side in enumerate(("left hand", "right hand")):
        fingers, palm = p[side]
        out[side] = (add(fingers, (0, 0, (0.13 if k == 0 else -0.13) * hands + 0.30 * (last - after) + 0.03 * trembles(p, t, 6 + k))), palm)
    return out


def rest(name):
    return skeleton()[1][name]


def bent(turned, places, a, b, c, to, elbow):
    """A limb from `a` over `b` to `c`, which has to be at `to`; `elbow`: where its middle points."""
    a0, b0, c0 = (rest(n)[1] for n in (a, b, c))
    one, two, here = long(add(b0, a0, -1)), long(add(c0, b0, -1)), places[a]
    way = add(to, here, -1)
    far = min(max(long(way), abs(one - two) + 1), (one + two) * 0.997)
    along = unit(way)
    out = unit(add(elbow, along, -dot(elbow, along)))
    share = (one * one + far * far - two * two) / (2 * far)
    middle = add(add(here, along, share), out, math.sqrt(max(one * one - share * share, 0)))
    end = add(here, along, far)
    # Where its middle points when the body just stands there.
    line = unit(add(c0, a0, -1))
    bend = add(add(b0, a0, -1), line, -dot(add(b0, a0, -1), line))
    for bone, was, now in ((a, add(b0, a0, -1), add(middle, here, -1)), (b, add(c0, b0, -1), add(end, middle, -1))):
        turned[bone] = mul(mul(framed(now, out), back(framed(was, bend))), rest(bone)[0])
    places[b], places[c] = middle, end


# What a joint can do, in degrees, as DCUO's own moves have it (nine of ten of their pictures): how far an upper arm or a thigh rolls around
# itself, how far a forearm turns the hand, and how far a wrist bends.
ROLLS, TURNS, BENDS = {"SHOULDER": 40, "HIP": 52}, 66, 46
# Half way down an arm there are bones that only turn: so much of what the bone next to them does.
TWISTS = {"SHOULDER": -0.41, "ELBOW": 0.42}


def split(q, axis):
    """A turn as a bend and what it turns around that axis, in degrees: (bend, degrees)."""
    x, y, z, w = q
    d = dot((x, y, z), axis)
    around = motion.unit((*(v * d for v in axis), w))
    degrees = math.degrees(2 * math.atan2(dot(around[:3], axis), around[3]))
    return mul(q, back(around)), (degrees + 180) % 360 - 180


def natural(turned, above, limb, along, wants):
    """Where the middle of a limb can point: as near to `wants` as a joint goes from where it points by itself."""
    a, b, c = limb
    carried = mul(turned[above], back(rest(above)[0]))
    was, line = unit(add(rest(b)[1], rest(a)[1], -1)), unit(add(rest(c)[1], rest(a)[1], -1))
    bend = add(add(rest(b)[1], rest(a)[1], -1), line, -dot(add(rest(b)[1], rest(a)[1], -1), line))
    was, bend = rot(carried, was), rot(carried, bend)
    # The shortest way from how it hangs to where it goes.
    q = motion.unit((*cross(was, along), 1 + dot(was, along)))
    here = rot(q, bend)
    here, wants = unit(add(here, along, -dot(here, along))), unit(add(wants, along, -dot(wants, along)))
    degrees = math.degrees(math.atan2(dot(cross(here, wants), along), dot(here, wants)))
    most = next(limit for name, limit in ROLLS.items() if a.endswith(name))
    return rot(spun(along, min(max(degrees, -most), most)), here)


def palm(side):
    """Which way the fingers point and the palm looks when the body just stands there."""
    wrist, middle, index, pinky = (rest(side + n)[1] for n in ("WRIST", "HANDMIDDLE1", "HANDINDEX1", "HANDPINKY1"))
    fingers = unit(add(middle, wrist, -1))
    looks = unit(cross(fingers, add(index, pinky, -1)))
    # To the body and down, not away from it.
    inward = (-1 if side == "LEFT" else 1, 0, -0.6)
    return fingers, looks if dot(looks, inward) > 0 else tuple(-v for v in looks)


def pose(p):
    """All bones for what is said of them (`STILL`). The board's middle is under the root of the body, its top at the height of the root."""
    body = skeleton()[0]
    board = mul(spun(X, p["nose"]), spun(Y, p["tilt"]))
    along = mul(spun(X, p["nose"] * p["with"]), spun(Y, p["tilt"] * p["with"]))
    leans = lambda turn, ahead, aside: mul(along, mul(mul(spun(Y, -aside), spun(X, -ahead)), spun(Z, turn)))  # noqa: E731
    turned = {"HIPS": leans(*p["pelvis"])}
    # The back bends more the higher it gets: most of it between the shoulder blades.
    for n, share in (("SPINE1", 0.22), ("SPINE2", 0.58), ("SPINE3", 1.0)):
        turned[n] = leans(*(a + (b - a) * share for a, b in zip(p["pelvis"], p["chest"])))
    turn, up, lies = p["look"]
    # The head stays level, whatever the board does.
    turned["HEAD"] = mul(mul(spun(Z, turn), spun(X, up)), spun(Y, lies))
    turned["NECK"] = motion.blend(turned["SPINE3"], turned["HEAD"], 0.45)
    turned = {n: mul(q, rest(n)[0]) for n, q in turned.items()}
    middle, places, limbs = rot(board, p["hips"]), {}, {}
    for k, side in enumerate(("LEFT", "RIGHT")):
        flat = mul(board, spun(Z, p["toes"][k]))
        # With its heel up the foot stands on its ball, and turns around that.
        lifted, ball = mul(flat, spun(X, -p["heels"][k])), (0, 15.0, -ANKLE)
        ankle = add(add(rot(board, (0, p["feet"][k], 0)), rot(flat, (0, 15.0 - 7.5, 0))), rot(lifted, ball), -1)
        limbs[side + "HIP"] = (side + "KNEE", side + "ANKLE", ankle, rot(along, p["knees"][k]))
        turned[side + "ANKLE"], turned[side + "FOOT"] = mul(lifted, rest(side + "ANKLE")[0]), mul(flat, rest(side + "FOOT")[0])
        way, reach, elbow = p[side.lower()]
        limbs[side + "SHOULDER"] = (side + "ELBOW", side + "WRIST", (rot(along, unit(way)), reach), rot(along, elbow))
        if "arms" in p:
            # From the chest: x is away from the body on both sides.
            chest, (way, reach, elbow) = leans(*p["chest"]), p["arms"][k]
            out_ = lambda v: rot(chest, (v[0] if k == 0 else -v[0], v[1], v[2]))  # noqa: E731, B023
            limbs[side + "SHOULDER"] = (side + "ELBOW", side + "WRIST", (unit(out_(way)), reach), out_(elbow))
    for name, parent, q, at in body.bones:
        above = body.bones[parent][0] if parent >= 0 else None
        if above is None:
            turned[name], places[name] = q, (0.0, 0.0, 0.0)
            continue
        if name == "HIPS":
            places[name] = middle
        elif name not in places:
            places[name] = add(places[above], rot(turned[above], at))
        side = "LEFT" if name.startswith("LEFT") else "RIGHT"
        if name.endswith("CLAVICLE"):
            # A shoulder goes along with its arm: up, ahead or back, a third of the way.
            carried = mul(turned[above], q)
            now = rot(mul(carried, back(rest(name)[0])), unit(add(rest(side + "SHOULDER")[1], rest(name)[1], -1)))
            to = limbs[side + "SHOULDER"][2][0]
            goes = unit(add(now, to, 0.42 if dot(now, to) > -0.2 else 0.30))
            turned[name] = mul(mul(framed(goes, rot(along, Z)), back(framed(now, rot(along, Z)))), carried)
        elif name in limbs:
            b, c, to, elbow = limbs[name]
            if name.endswith("SHOULDER"):
                whole = long(add(rest(b)[1], rest(name)[1], -1)) + long(add(rest(c)[1], rest(b)[1], -1))
                to = add(places[name], to[0], to[1] * whole)
                if side == "RIGHT" and p.get("grabs"):
                    # That hand holds the edge of the board.
                    to = add(rot(board, (p["grabs"][0], p["grabs"][1], 3)), rot(board, (-0.75, 0, 1)), 8)
            bent(turned, places, name, b, c, to, natural(turned, side + "CLAVICLE" if name.endswith("SHOULDER") else "HIPS", (name, b, c), unit(add(to, places[name], -1)), elbow))
            if name.endswith("SHOULDER"):
                # The hand goes as far to where it should as a forearm and a wrist can take it.
                fingers, looks = (rot(along, unit(v)) for v in p[side.lower() + " hand"])
                arm = mul(turned[b], back(rest(b)[0]))
                axis = unit(add(rest(c)[1], rest(b)[1], -1))
                if "arms" in p and not (side == "RIGHT" and p.get("grabs")):
                    up, turns = p["wrists"][0 if side == "LEFT" else 1]
                    points, faces = palm(side)
                    bend, turns = spun(unit(cross(points, faces)), -up), turns if side == "LEFT" else -turns
                else:
                    bend, turns = split(mul(back(arm), mul(framed(fingers, looks), back(framed(*palm(side))))), axis)
                turns = min(max(turns, -TURNS), TURNS)
                x, y, z, w = bend if bend[3] >= 0 else tuple(-v for v in bend)
                much = math.degrees(2 * math.acos(min(w, 1)))
                if much > BENDS:
                    bend = spun(unit((x, y, z)), BENDS)
                turned[c] = mul(mul(mul(arm, bend), spun(axis, turns)), rest(c)[0])
                rolls = split(mul(back(mul(turned[side + "CLAVICLE"], back(rest(side + "CLAVICLE")[0]))), mul(turned[name], back(rest(name)[0]))), unit(add(rest(b)[1], rest(name)[1], -1)))[1]
                for bone, end, degrees in ((name, b, rolls * TWISTS["SHOULDER"]), (b, c, turns * TWISTS["ELBOW"])):
                    axis = unit(add(rest(end)[1], rest(bone)[1], -1))
                    turned[bone + "TWIST"] = mul(mul(mul(turned[bone], back(rest(bone)[0])), spun(axis, degrees)), rest(bone + "TWIST")[0])
        elif name not in turned:
            turned[name] = mul(turned[above], q)
            finger = next((f for f in FINGERS if name.startswith(side + "HAND" + f)), None)
            if finger and "fingers" in p:
                # Around the knuckles: from where the finger points to where the palm looks.
                points, looks = palm(side)
                knuckle = rot(back(rest(name)[0]), unit(cross(points, looks)))
                turned[name] = mul(turned[name], spun(knuckle, p["fingers"][0 if side == "LEFT" else 1][finger]))
    out = {}
    for name, parent, _, _ in body.bones:
        above = turned[body.bones[parent][0]] if parent >= 0 else None
        out[name] = (motion.unit(mul(back(above), turned[name])) if above else turned[name], None)
    root = out["ROOT"][0]
    out["ROOT"], out["HIPS"] = (root, (0.0, 0.0, 0.0)), (out["HIPS"][0], rot(back(root), middle))
    return out


def at(name, t):
    p = said(name)
    return pose(alive(p, t % p["takes"]))


def clip(name, rate):
    """All pictures of a move, the last like the first."""
    return [at(name, n / rate) for n in range(round(said(name)["takes"] * rate) + 1)]


def feet(pose_):
    """Where both feet stand, and which way is up for each: what the game's layer has as well, from the discs under them."""
    body, turned, places = skeleton()[0], {}, {}
    for name, parent, q, p in body.bones:
        q, at_ = (pose_[name][0], pose_[name][1] or p) if name in pose_ else (q, p)
        above = body.bones[parent][0] if parent >= 0 else None
        turned[name] = mul(turned[above], q) if above else q
        places[name] = add(places[above], rot(turned[above], at_)) if above else at_
    out = []
    for side in ("LEFT", "RIGHT"):
        # The ball of the foot is always down.
        up = rot(mul(turned[side + "FOOT"], back(rest(side + "FOOT")[0])), Z)
        out.append((add(places[side + "FOOT"], up, -rest(side + "FOOT")[1][2]), up))
    return out
