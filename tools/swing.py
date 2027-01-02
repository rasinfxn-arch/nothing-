"""Swinging on a web: four swings, one hand after the other, no two alike, posed joint by joint.

A swing is a pendulum with a run at it. The body hangs along the line, so it leans ahead on the way in and back on the way out; the arm on the line
is long and carries it. On the way in the legs trail, bent; at the bottom, where it is heaviest, the back curls; on the way out the legs whip up in
front and pull the rest after them. Then the hand lets go, and there is a moment without any weight: a layout, a backflip, a corkscrew, a front
flip into a star. The other hand shoots the next line with its two middle fingers on the palm.

What makes it loose: the legs never do the same, the shoulders turn against the hips, the back is never straight, and what hangs on something
else comes later. `SWINGS` tells each as it is on the right hand; every other one is done in a mirror. All numbers in between lie on a smooth
curve through all of them, all the way round, so nothing ever stops or starts at once.

    python tools/swing_film.py OUT-FOLDER BODY.UPK [stills]
"""
import hashlib
import json
import math
import os
import tempfile

import motion
import moves
import touch
from flight import back, mul, rot, skeleton, spun
from surf import BENDS, FINGERS, TURNS, TWISTS, X, Y, Z, add, bent, cross, dot, framed, long, natural, palm, rest, split, unit

HERE = os.path.dirname(os.path.abspath(__file__))
# How far the line leans ahead when it begins, and back when the hand lets go, in degrees.
IN, OUT = 46.0, -52.0

# Fingers, in degrees a joint: thumb, index, middle, ring, pinky.
GRIP = (44, 80, 84, 86, 88)
SHOOT = (-6, 2, 74, 78, 4)
OPEN = (-4, 3, 8, 13, 17)
LOOSE = (10, 16, 24, 32, 40)
# A fist. The fingers lie apart on the open hand, by so much each, and come together as they close. The thumb lies down over the middle pieces of the
# first two: for each of its joints turns around a way of the hand (where it points, where the palm looks, across it), in degrees.
TOGETHER = (0, -1, -14, -27, -37)
HINGE = (-0.673, 0.583, 0.455)
THUMB = ((((1, 0, 0), -7), ((0, 1, 0), 1), ((0, 0, 1), -22)), ((HINGE, 36), ((1, 0, 0), -24)), ((HINGE, 50),))

# x is out to that side, y ahead, z up; angles in degrees. An arm: where the hand is from its shoulder, how much of its length that is, and where
# the elbow points; `by`: 1 told from the world, as the line is, 0 from the chest. A leg: the same from its hip, told from the hips; `toes`: how
# far they point. A wrist: how far it is bent up, and turned.
def key(pelvis, chest, look, hold, by, free, free_by, legs, toes, hands=(GRIP, OPEN), wrists=((0, 3), (16, 4))):
    """`hold`: the arm on the line, `free`: the other one."""
    return {"pelvis": pelvis, "chest": chest, "look": look, "right": hold, "by right": (by,), "left": free, "by left": (free_by,), "right leg": legs[0], "left leg": legs[1], "toes": toes, "feet": (0, 0, 0, 0),
            "right hand": hands[0], "left hand": hands[1], "right wrist": wrists[0], "left wrist": wrists[1]}


# The arm on the line, as the line leans.
LINES = {0.0: ((0.40, 0.64, 0.66), 0.965, (1, -0.4, -0.2)), 0.36: ((0.41, 0.40, 0.82), 0.985, (1, -0.4, 0)), 0.74: ((0.40, 0.06, 0.92), 0.995, (1, -0.3, 0)), 1.06: ((0.39, -0.20, 0.90), 0.99, (1, 0, 0)),
         1.32: ((0.38, -0.44, 0.81), 0.985, (1, 0.1, 0)), 1.60: ((0.36, -0.60, 0.70), 0.95, (1, 0.2, 0))}
# The next line is shot: the arm points where it goes, the other one is thrown back.
NEXT = lambda pelvis, chest, legs, toes: key(pelvis, chest, (0, 9, -2), ((0.84, -0.50, -0.10), 0.94, (0, -1, 0)), 0, ((0.38, 0.68, 0.62), 0.975, (1, -0.3, -0.4)), 1, legs, toes, (OPEN, SHOOT), ((16, 4), (24, 0)))  # noqa: E731

# Up in the air with the arms swept back like wings, the knees far out and the feet together under him: the pose he is known for. `sweeps`: how far
# back the arms are, 0 to 1; `folds`: how high the knees are.
def wings(turn=0, sweeps=0.5, folds=0.5, lean=0, side=0):
    arm = lambda more: ((0.80 - 0.10 * sweeps, -0.30 - 0.42 * sweeps, 0.16 - 0.34 * sweeps + more), 0.74 + 0.18 * sweeps, (0.35, -0.55, 0.9 - 0.3 * sweeps))  # noqa: E731
    leg = lambda more: ((-0.06, 0.16 + 0.36 * folds + more, -0.95 + 0.22 * folds), 0.56 - 0.08 * folds, (1, 0.50 + 0.25 * folds, 0.10 + 0.55 * folds))  # noqa: E731
    return key((turn * 0.5, 14 + lean, side), (turn, 42 + lean, side * 0.5), (-turn * 0.3, -14, side * 0.4), arm(0.05), 0, arm(-0.06), 0, (leg(0.07), leg(-0.07)), (52, 56), (OPEN, OPEN), ((26, 0), (22, 0)))


# (seconds on the line, until the next one, {when: how}, (degrees over backward, from, to), (degrees around itself, from, to))
SWINGS = [
    # A high kick: strung like a bow on the way down, then one leg goes up over his head, the hips after it. Up there he spreads his wings.
    (1.52, 2.62, {
        0.00: key((12, 54, 14), (26, 34, 20), (4, 6, 6), LINES[0.0], 1, ((0.66, -0.70, -0.28), 0.97, (0.1, -1, 0.1)), 0, (((0.10, -0.44, -0.89), 0.975, (0.25, 1, 0)), ((0.22, -0.74, -0.62), 0.66, (0.4, 1, -0.1))), (54, 60)),
        0.34: key((10, 40, 18), (26, 20, 25), (2, 2, 9), LINES[0.36], 1, ((0.84, -0.54, -0.10), 0.97, (0, -1, -0.1)), 0, (((0.14, -0.38, -0.92), 0.95, (0.35, 1, 0)), ((0.30, -0.72, -0.62), 0.58, (0.5, 1, -0.1))), (52, 60)),
        0.70: key((-4, 4, 20), (12, 26, 24), (-4, -2, 9), LINES[0.74], 1, ((0.97, 0.04, -0.20), 0.90, (0.2, -0.9, -0.4)), 0, (((0.24, 0.66, -0.71), 0.56, (0.5, 1, 0.5)), ((0.44, 0.34, -0.83), 0.50, (0.8, 1, 0.3))), (34, 40), (GRIP, LOOSE)),
        1.00: key((-22, -44, 20), (4, 6, 23), (-8, 0, 6), LINES[1.06], 1, ((0.80, 0.50, 0.34), 0.88, (0.5, -0.6, -0.6)), 0, (((0.12, 0.93, 0.34), 0.975, (0.2, 0.7, 1)), ((0.50, 0.70, -0.50), 0.48, (0.8, 1, 0.6))), (56, 30), (GRIP, LOOSE)),
        1.26: key((-28, -72, 16), (2, -22, 20), (-8, 2, 4), LINES[1.32], 1, ((0.66, 0.64, 0.38), 0.95, (0.6, -0.5, -0.7)), 0, (((0.06, 0.80, 0.60), 0.985, (0.2, 0.5, 1)), ((0.56, 0.60, -0.57), 0.47, (0.8, 1, 0.5))), (60, 26)),
        1.52: key((-16, -66, 6), (10, -30, 8), (-4, 6, 2), LINES[1.60], 1, ((0.70, 0.66, 0.28), 0.96, (0.4, -0.7, -0.6)), 0.2, (((0.14, 0.90, 0.20), 0.96, (0.3, 0.7, 1)), ((0.50, 0.62, -0.60), 0.50, (0.8, 1, 0.5))), (58, 34), (OPEN, OPEN), ((-12, 0), (22, 4))),
        1.84: wings(10, 0.15, 0.55, -18, 6),
        2.20: wings(-8, 1.0, 1.0, 4, -6),
        2.40: NEXT((8, 12, -10), (0, 4, -14), (((0.26, 0.40, -0.88), 0.72, (0.6, 1, 0.3)), ((0.15, -0.26, -0.95), 0.90, (0.4, 1, 0))), (50, 56)),
    }, (0, 1.6, 2.0), (0, 1.6, 2.0)),
    # The frog: both hands on the line, the knees far out and high, and the feet over his head at its end. From there over backward, as small as a
    # ball, and out of it with the arms thrown back.
    (1.56, 2.82, {
        0.00: key((6, 58, 12), (12, 40, 16), (4, 6, 6), LINES[0.0], 1, ((0.34, -0.10, -0.93), 0.90, (0.5, -1, 0.1)), 0, (((0.14, -0.60, -0.79), 0.82, (0.35, 1, 0)), ((0.12, -0.46, -0.88), 0.97, (0.3, 1, 0))), (58, 56), (GRIP, LOOSE)),
        0.34: key((2, 36, 15), (6, 28, 19), (2, 2, 8), LINES[0.36], 1, ((-0.10, 0.50, 0.84), 0.72, (0.9, 0.3, -0.5)), 0.9, (((0.40, -0.30, -0.87), 0.60, (0.8, 1, 0)), ((0.36, -0.42, -0.84), 0.70, (0.7, 1, 0))), (56, 58), (GRIP, OPEN)),
        0.70: key((-2, 4, 14), (2, 30, 18), (0, 2, 8), LINES[0.74], 1, ((-0.24, 0.16, 0.95), 0.78, (0.9, 0.5, -0.2)), 1, (((0.74, 0.34, -0.58), 0.46, (1, 0.7, 0.5)), ((0.74, 0.28, -0.60), 0.46, (1, 0.7, 0.5))), (42, 42), (GRIP, GRIP)),
        1.00: key((-4, -36, 12), (0, 16, 15), (-2, 4, 6), LINES[1.06], 1, ((-0.26, -0.08, 0.96), 0.78, (0.9, 0.5, 0)), 1, (((0.66, 0.74, -0.12), 0.46, (1, 0.8, 0.9)), ((0.62, 0.76, -0.14), 0.45, (1, 0.8, 0.9))), (34, 34), (GRIP, GRIP)),
        1.28: key((-4, -70, 9), (0, -8, 12), (-2, 8, 4), LINES[1.32], 1, ((-0.24, -0.34, 0.91), 0.82, (0.9, 0.5, 0.2)), 1, (((0.52, 0.82, 0.24), 0.54, (1, 0.7, 1)), ((0.56, 0.80, 0.18), 0.50, (1, 0.7, 1))), (40, 36), (GRIP, GRIP)),
        1.56: key((0, -66, 4), (0, -38, 5), (0, 14, 2), LINES[1.60], 1, ((0.05, -0.50, 0.86), 0.92, (0.9, 0.4, 0.2)), 0.7, (((0.34, 0.86, 0.10), 0.82, (0.6, 0.8, 1)), ((0.36, 0.84, 0.02), 0.72, (0.6, 0.8, 1))), (56, 52), (OPEN, OPEN), ((-10, 0), (-10, 0))),
        1.92: key((0, -8, 0), (4, 36, 0), (0, -26, 0), ((0.45, 0.72, -0.52), 0.62, (0.8, -0.5, -0.3)), 0, ((0.45, 0.74, -0.49), 0.60, (0.8, -0.5, -0.3)), 0, (((0.36, 0.92, 0.02), 0.43, (0.7, 1, 0.9)), ((0.36, 0.90, -0.04), 0.45, (0.7, 1, 0.9))), (54, 54), (LOOSE, LOOSE)),
        2.30: wings(-6, 0.95, 0.75, -6, 4),
        2.60: NEXT((4, 16, -10), (-2, 6, -14), (((0.30, 0.16, -0.94), 0.62, (0.6, 1, 0.2)), ((0.13, -0.44, -0.89), 0.96, (0.3, 1, 0))), (50, 56)),
    }, (360, 1.44, 2.34), (0, 1.6, 2.0)),
    # A lunge to the side: one leg long, the other knee at the chest, far over on one side. Then once around itself like a screw, and out of that with
    # one knee high and the arms wide.
    (1.52, 2.58, {
        0.00: key((16, 50, 18), (34, 28, 25), (6, 5, 6), LINES[0.0], 1, ((0.80, -0.58, 0.06), 0.97, (0.1, -1, 0.1)), 0, (((0.12, -0.54, -0.83), 0.84, (0.3, 1, 0)), ((0.34, -0.56, -0.75), 0.96, (0.4, 1, 0))), (54, 60)),
        0.34: key((12, 32, 24), (34, 16, 31), (4, 1, 9), LINES[0.36], 1, ((0.90, -0.40, 0.16), 0.97, (0, -1, -0.1)), 0, (((0.18, -0.10, -0.98), 0.62, (0.4, 1, 0.1)), ((0.56, -0.40, -0.72), 0.95, (0.6, 1, 0))), (48, 60)),
        0.70: key((-4, -4, 29), (24, 16, 36), (0, -1, 11), LINES[0.74], 1, ((0.90, -0.26, 0.34), 0.97, (0, -1, -0.2)), 0, (((0.20, 0.72, -0.66), 0.48, (0.5, 1, 0.6)), ((0.80, 0.12, -0.58), 0.96, (0.8, 1, 0.3))), (36, 60)),
        1.00: key((-26, -36, 28), (12, -2, 36), (-4, 0, 11), LINES[1.06], 1, ((0.86, -0.34, 0.40), 0.97, (0, -1, -0.2)), 0, (((0.22, 0.92, -0.30), 0.44, (0.5, 1, 0.9)), ((0.82, 0.54, -0.12), 0.985, (0.5, 0.5, 1))), (30, 62)),
        1.26: key((-34, -56, 22), (6, -20, 31), (-6, 2, 8), LINES[1.32], 1, ((0.84, -0.38, 0.40), 0.97, (0, -1, -0.2)), 0, (((0.24, 0.92, -0.24), 0.44, (0.5, 1, 0.9)), ((0.72, 0.68, 0.10), 0.985, (0.4, 0.4, 1))), (30, 62)),
        1.52: key((-24, -46, 14), (8, -28, 18), (-4, 8, 4), LINES[1.60], 1, ((0.80, 0.10, 0.60), 0.94, (0.2, -0.9, -0.4)), 0, (((0.24, 0.82, -0.52), 0.48, (0.5, 1, 0.7)), ((0.62, 0.74, -0.24), 0.97, (0.5, 0.6, 1))), (34, 60), (OPEN, OPEN), ((-12, 0), (20, 4))),
        1.84: key((0, -14, 0), (20, 2, 0), (0, 0, 0), ((0.20, 0.86, 0.20), 0.58, (0.9, -0.3, -0.5)), 0, ((0.24, 0.84, -0.10), 0.56, (0.9, -0.3, -0.5)), 0, (((0.16, 0.50, -0.85), 0.66, (0.3, 1, 0.3)), ((0.12, 0.16, -0.98), 0.90, (0.3, 1, 0))), (56, 60), (LOOSE, LOOSE)),
        2.14: key((14, 14, -8), (34, 34, -12), (-10, -16, -6), ((0.84, -0.20, 0.44), 0.78, (0.1, -0.7, 0.5)), 0, ((0.74, -0.66, 0.06), 0.93, (0.1, -0.6, 0.7)), 0, (((0.46, 0.84, -0.24), 0.47, (0.9, 1, 0.8)), ((0.20, -0.24, -0.95), 0.62, (0.7, 1, 0))), (46, 58), (OPEN, OPEN), ((24, 0), (20, 0))),
        2.36: NEXT((6, 16, -10), (-2, 6, -15), (((0.38, 0.36, -0.85), 0.64, (0.7, 1, 0.4)), ((0.14, -0.42, -0.90), 0.88, (0.35, 1, 0))), (48, 56)),
    }, (0, 1.6, 2.0), (360, 1.46, 2.22)),
    # The big leap: a stride through the air on the line, then ahead over himself and open like a star, and the wings once more as he comes down.
    (1.54, 2.98, {
        0.00: key((6, 56, 12), (20, 38, 16), (4, 6, 6), LINES[0.0], 1, ((0.52, -0.82, -0.24), 0.97, (0.1, -1, 0.1)), 0, (((0.14, -0.26, -0.96), 0.93, (0.3, 1, 0)), ((0.16, -0.80, -0.58), 0.80, (0.35, 1, -0.1))), (50, 62)),
        0.34: key((4, 38, 17), (20, 24, 21), (2, 2, 8), LINES[0.36], 1, ((0.58, -0.78, -0.22), 0.96, (0.1, -1, 0)), 0, (((0.20, 0.20, -0.96), 0.68, (0.4, 1, 0.2)), ((0.20, -0.82, -0.54), 0.86, (0.4, 1, -0.1))), (42, 62)),
        0.70: key((-10, 6, 18), (14, 20, 22), (-4, 0, 8), LINES[0.74], 1, ((0.56, -0.44, -0.70), 0.90, (0.4, -1, 0)), 0, (((0.22, 0.86, -0.46), 0.54, (0.5, 1, 0.7)), ((0.22, -0.66, -0.72), 0.95, (0.4, 1, 0))), (34, 62), (GRIP, LOOSE)),
        1.00: key((-20, -26, 17), (8, 0, 20), (-6, 2, 6), LINES[1.06], 1, ((0.44, 0.62, -0.64), 0.82, (0.6, -0.8, -0.3)), 0, (((0.20, 0.98, 0.04), 0.76, (0.45, 1, 0.9)), ((0.24, -0.30, -0.92), 0.88, (0.5, 1, 0))), (42, 62), (GRIP, LOOSE)),
        1.26: key((-20, -52, 14), (4, -18, 17), (-6, 4, 4), LINES[1.32], 1, ((0.38, 0.92, 0.10), 0.95, (0.6, -0.6, -0.6)), 0, (((0.14, 0.95, 0.28), 0.975, (0.3, 0.6, 1)), ((0.34, 0.24, -0.90), 0.60, (0.7, 1, 0.3))), (60, 48)),
        1.54: key((-8, -30, 7), (6, -6, 8), (-2, 0, 2), LINES[1.60], 1, ((0.50, 0.80, 0.34), 0.95, (0.5, -0.7, -0.5)), 0.2, (((0.16, 0.92, -0.34), 0.96, (0.3, 1, 0.8)), ((0.26, -0.20, -0.94), 0.78, (0.5, 1, 0))), (58, 56), (OPEN, OPEN), ((-12, 0), (20, 4))),
        1.88: key((0, 26, 0), (4, 48, 0), (0, -22, 0), ((0.56, 0.74, 0.10), 0.74, (0.6, -0.6, -0.5)), 0, ((0.58, 0.72, 0.14), 0.74, (0.6, -0.6, -0.5)), 0, (((0.30, 0.84, -0.46), 0.60, (0.6, 1, 0.7)), ((0.30, 0.70, -0.64), 0.54, (0.6, 1, 0.5))), (56, 56)),
        2.16: key((12, -14, -4), (24, -22, -8), (0, 2, 0), ((0.96, -0.22, 0.30), 0.98, (0, -1, -0.2)), 0, ((0.92, -0.04, 0.42), 0.97, (0, -1, -0.3)), 0, (((0.76, 0.46, -0.46), 0.975, (0.8, 0.9, 0.6)), ((0.54, -0.60, -0.59), 0.96, (0.5, 1, 0))), (60, 60), (OPEN, OPEN), ((18, 0), (18, 0))),
        2.50: wings(8, 0.9, 0.85, 0, -5),
        2.76: NEXT((4, 18, -10), (0, 7, -14), (((0.30, 0.34, -0.89), 0.62, (0.6, 1, 0.3)), ((0.14, -0.46, -0.88), 0.96, (0.3, 1, 0))), (46, 56)),
    }, (-360, 1.48, 2.36), (0, 1.6, 2.0)),
]
# A line is on its way before the hand gets there: so long before the next swing it is shot, and so long before it sticks.
SHOOTS, STICKS = 0.22, 0.10


def flat(key):
    """One key as a row of numbers, and what stands where."""
    out, where = [], {}
    for name in sorted(key):
        parts = []
        for part in key[name]:
            parts += list(part) if isinstance(part, tuple) else [part]
        where[name] = (len(out), key[name])
        out += parts
    return out, where


def mirrored(key):
    """The same with left and right the other way round. What is told outwards stays as it is."""
    out = {}
    for name, value in key.items():
        if name in ("pelvis", "chest"):
            value = (-value[0], value[1], -value[2])
        elif name == "look":
            value = (-value[0], value[1], -value[2])
        elif name == "toes":
            value = (value[1], value[0])
        elif name == "feet":
            value = (value[1], value[0], value[3], value[2])
        out[name.replace("left", "RIGHT").replace("right", "left").replace("RIGHT", "right")] = value
    return out


BEGINS = [sum(one[1] for one in SWINGS[:n]) for n in range(len(SWINGS) + 1)]
ROUND = BEGINS[-1]
ROW = [(BEGINS[n] + when, flat(mirrored(how) if n % 2 else how)[0]) for n, one in enumerate(SWINGS) for when, how in sorted(one[2].items())]
WHERE = flat(SWINGS[0][2][0.0])[1]


def found(t):
    """Which swing that is, counted on and on, and for how long it goes on already."""
    rounds, t = divmod(t, ROUND)
    n = max(k for k in range(len(SWINGS)) if BEGINS[k] <= t + 1e-9)
    return int(rounds) * len(SWINGS) + n, t - BEGINS[n]


def rolls_(t):
    """How far it is over backward and around itself: only between two lines, slow at first and at the end."""
    n, s = found(t)
    out = []
    for much, begins, ends in SWINGS[n % len(SWINGS)][3:]:
        x = min(max((s - begins) / (ends - begins), 0.0), 1.0)
        out.append(much * x * x * x * (x * (6 * x - 15) + 10))
    # Around itself it goes the other way in the mirror.
    return out[0], -out[1] if n % 2 else out[1]


def curve(t):
    """All numbers at that time, on smooth curves through the keys, round and round."""
    t %= ROUND
    many = len(ROW)
    n = max(k for k in range(many) if ROW[k][0] <= t + 1e-9)

    def key(k):
        return ROW[k % many][0] + ROUND * (k // many), ROW[k % many][1]
    (t0, a), (t1, b), (t2, c), (t3, d) = (key(n + k) for k in (-1, 0, 1, 2))
    s, wide = (t - t1) / (t2 - t1), t2 - t1
    # He snaps from one pose into the next and then drifts in it: it goes slow, fast, slow between two keys, but never stands still.
    s += SNAP * (s * s * s * (s * (6 * s - 15) + 10) - s)
    h1, h2, h3, h4 = 2 * s ** 3 - 3 * s * s + 1, s ** 3 - 2 * s * s + s, -2 * s ** 3 + 3 * s * s, s ** 3 - s * s
    # Its way through each key is the one from the key before to the one after, a little less: nothing swings over.
    return [h1 * y1 + h2 * wide * 0.86 * (y2 - y0) / (t2 - t0) + h3 * y2 + h4 * wide * 0.86 * (y3 - y1) / (t3 - t1) for y0, y1, y2, y3 in zip(a, b, c, d)]


# What hangs loosely follows on a spring: how fast it answers, in swings a second, and how soon that dies down. The smaller the second, the more it
# goes past where it should be and back again.
SPRINGS = {"pelvis": (4.4, 0.55), "chest": (4.0, 0.46), "look": (3.2, 0.50), "leg": (2.7, 0.42), "free": (2.3, 0.38), "wrist": (2.9, 0.27), "toes": (2.5, 0.27), "feet": (2.4, 0.28), "hand": (5.0, 0.6)}
# How much of the way between two poses is a snap.
SNAP = 0.30
# The back: how much more the chest turns, leans and bends against the hips than the keys say, and the most a back can do.
BACK = ((1.45, 58), (1.75, 74), (1.6, 44))
STEPS = 120
_LOOSE = {}


def on_line(t):
    """How much it hangs on a line now, 0 to 1, and on which side: 1 on the right."""
    n, s = found(t)
    holds, whole = SWINGS[n % len(SWINGS)][:2]
    side = 1 if n % 2 == 0 else -1
    x = min(max(s / 0.16, 0.0), 1.0) if s < 0.16 else min(max((holds + 0.10 - s) / 0.22, 0.0), 1.0)
    return x * x * (3 - 2 * x), side, min(max((s - holds) / max(whole - holds, 0.01), 0.0), 1.0), s / holds


def loosely():
    """Every number at every step of the whole round, with springs in it: two rounds, so that the end goes over into the beginning."""
    if _LOOSE:
        return _LOOSE
    many = round(ROUND * STEPS)
    dt = ROUND / many
    plain = [tight(k * dt) for k in range(many)]
    # ---- what a body does by itself, before the springs
    for k, p in enumerate(plain):
        t = k * dt
        hangs, side, air, share = on_line(t)
        heavy = math.exp(-((share - 0.52) / 0.20) ** 2) * hangs
        turn, ahead, aside = p["chest"]
        # Hanging on one arm pulls that shoulder up and leaves the ribs under it long; at the bottom the back gives in.
        # With the line pulling at his hand and the legs still behind, he is strung like a bow; where the legs whip up, he is rolled up; and as
        # the hand lets go, the hips go through and the chest stays behind.
        bow = 26 * math.exp(-((share - 0.14) / 0.15) ** 2) * hangs + 30 * math.exp(-((share - 1.03) / 0.10) ** 2)
        curl = 16 * math.exp(-((share - 0.74) / 0.16) ** 2) * hangs
        chest = (turn, ahead + 13 * heavy - bow + curl, aside - side * 19 * hangs)
        p["chest"] = tuple(h + max(min((c - h) * more, most), -most if n != 1 else -52) for n, (h, c, (more, most)) in enumerate(zip(p["pelvis"], chest, BACK)))
        turn, up, lies = p["look"]
        fly = math.sin(math.pi * air)
        # The eyes go to where the next line will hold, the chin comes down where it is heavy, and the head never sits straight.
        p["look"] = (turn - side * 26 * fly + side * 9 * hangs, up - 15 * heavy + 10 * (1 - share if hangs else 0) * hangs, lies - side * 13 * hangs + side * 12 * fly)
        before, after = plain[k - 1], plain[(k + 1) % many]
        for n, s in enumerate(("right", "left")):
            goes = [(b - a) / (2 * dt) for a, b in zip(before[s + " leg"][0], after[s + " leg"][0])]
            way, reach = unit(p[s + " leg"][0]), p[s + " leg"][1]
            # Each foot does what its own leg does. One that is kicked out has its toes pulled up; one under a folded leg hangs there and rolls
            # inwards; one that trails drags, and turns out. And neither ever does what the other one does.
            kicks = min(max((way[1] - 0.25) / 0.4, 0), 1) * min(max((reach - 0.68) / 0.2, 0), 1)
            folds = min(max((0.74 - reach) / 0.2, 0), 1)
            trails = min(max((0.10 - way[1]) / 0.35, 0), 1) * (1 - folds)
            own = 2 * math.pi * t * (0.83 if n else 0.62) + (2.1 if n else 0.4)
            toes = 12 - 38 * kicks + (4 if n else 22) * folds + 16 * trails + 9 * math.sin(own) + 8 * max(min(goes[1] + 0.6 * goes[2], 3.0), -3.0)
            roll = 6 - 12 * kicks + 26 * folds - 10 * trails + 9 * math.sin(1.7 * own + 1)
            turn = 6 + 16 * kicks - 14 * folds + 24 * trails + 10 * math.sin(1.3 * own + 2)
            p["toes"] = tuple(max(min(toes, 50), -34) if m == n else v for m, v in enumerate(p["toes"]))
            p["feet"] = tuple(roll if m == n else turn if m == n + 2 else v for m, v in enumerate(p["feet"]))
        for s in ("right", "left"):
            goes = [(b - a) / (2 * dt) for a, b in zip(before[s][0], after[s][0])]
            holds = hangs if (s == "right") == (side > 0) else 0.0
            # An arm nobody needs is never stretched out: its elbow gives, now more, now less.
            way, reach, elbow = p[s]
            shot = min(max((air - 0.70) / 0.2, 0.0), 1.0) if (s == "left") == (side > 0) else 0.0
            p[s] = way, reach - (0.13 + 0.07 * math.sin(2 * math.pi * t * 0.53 + (0 if s == "left" else 2.4))) * (1 - max(holds, shot)) * min(max((reach - 0.6) / 0.25, 0), 1), elbow
            bend, turns = p[s + " wrist"]
            drag = max(min(-(goes[2] * 0.9 + goes[1] * 0.45), 3.0), -3.0)
            p[s + " wrist"] = (bend * 1.3 + 15 * drag * (1 - holds) + 10 * math.sin(2 * math.pi * t * 0.61 + (0 if s == "left" else 2)) * (1 - holds), turns + 16 * math.sin(2 * math.pi * t * 0.47 + (1 if s == "left" else 3)) * (1 - holds))
    # ---- what is loose goes where it is pulled, as anybody's would
    for k, (p, pull) in enumerate(zip(plain, pulls(many, dt))):
        t = k * dt
        hangs, side, air, _ = on_line(t)
        over, around = rolls_(t)
        for part, names, much in (("pelvis", ("right leg", "left leg"), 0.24), ("chest", ("right", "left"), 0.30)):
            turn, ahead, aside = p[part]
            q = mul(mul(spun(X, over), mul(mul(spun(Y, -aside), spun(X, -ahead)), spun(Z, turn))), spun(Z, around))
            here = rot(back(q), pull)
            here = tuple(x / max(1.0, long(here) / 2.2) for x in here)
            for name in names:
                out = 1 if name.startswith("left") else -1
                free = 1.0
                if part == "chest":
                    holds = hangs if (name == "right") == (side > 0) else min(max((air - 0.62) / 0.2, 0.0), 1.0)
                    free = (1 - holds) * (1 - p["by " + name][0])
                way, reach, knee = p[name]
                # A limb that is pulled along its own way gets longer, one that is pushed together folds.
                to = (here[0] * out, here[1], here[2])
                longer = 0.05 * much / 0.24 * dot(to, unit(way)) * free
                p[name] = unit(add(unit(way), to, much * free)), min(max(reach + longer, 0.42), 0.98), knee
    # ---- and the springs
    rows = [[] for _ in range(many)]
    for name, shape in ((n, WHERE[n][1]) for n in WHERE):
        parts = [flat({name: p[name]})[0] for p in plain]
        kind = next((k for k in SPRINGS if k in name), "free" if name in ("left", "right") else None)
        if kind:
            speed, dies = SPRINGS[kind]
            w = 2 * math.pi * speed
            at_, goes = list(parts[0]), [0.0] * len(parts[0])
            for k in range(3 * many):
                # An arm on the line is held by it, not by a spring.
                tight_ = 0.0
                if kind == "free":
                    hangs, side, air, _ = on_line(k % many * dt)
                    tight_ = max(hangs if (name == "right") == (side > 0) else 0.0, min(max((air - 0.72) / 0.2, 0), 1) if (name == "left") == (side > 0) else 0.0)
                for m, to in enumerate(parts[k % many]):
                    goes[m] += (w * w * (to - at_[m]) - 2 * dies * w * goes[m]) * dt
                    at_[m] += goes[m] * dt
                    if tight_:
                        at_[m] += (to - at_[m]) * tight_
                if k >= 2 * many:
                    parts[k - 2 * many] = list(at_)
        for k in range(many):
            rows[k].append((name, shape, parts[k]))
    # The back gives like a whip: what the hips and the chest do gets to its middle a little later, and goes past it.
    hips, chests = ([next(part for name, _, part in row if name == n) for row in rows] for n in ("pelvis", "chest"))
    w, waist, goes, waists = 2 * math.pi * 3.0, [0.0] * 3, [0.0] * 3, [None] * many
    for k in range(3 * many):
        for m in range(3):
            to = 0.5 * (hips[k % many][m] + chests[k % many][m])
            goes[m] += (w * w * (to - waist[m]) - 2 * 0.34 * w * goes[m]) * dt
            waist[m] += goes[m] * dt
        waists[k % many] = tuple(waist)
    for k, row in enumerate(rows):
        out = {"waist": waists[k]}
        for name, shape, numbers in row:
            at_, value = 0, []
            for part in shape:
                if isinstance(part, tuple):
                    value.append(tuple(numbers[at_:at_ + len(part)]))
                    at_ += len(part)
                else:
                    value.append(numbers[at_])
                    at_ += 1
            out[name] = tuple(value)
        for s in ("right", "left"):
            # Never quite straight, never folded into itself.
            out[s] = (out[s][0], min(max(out[s][1], 0.42), 0.995), out[s][2])
            out[s + " leg"] = (out[s + " leg"][0], min(max(out[s + " leg"][1], 0.42), 0.985), out[s + " leg"][2])
        _LOOSE[k] = out
    # ---- no arm goes through him
    each, chest = 2, lambda now: mul(now["SPINE3"][0], back(rest("SPINE3")[0]))

    def made(n, push):
        return pose(dict(_LOOSE[n * each], rolls=rolls_(n * each * dt), push=push))
    # It takes half a minute, so it is kept for as long as nothing it comes from changes.
    mark = hashlib.sha256(b"".join(open(os.path.join(HERE, n), "rb").read() for n in ("swing.py", "touch.py", "surf.py", "flight.py"))).hexdigest()[:16]
    kept = os.path.join(tempfile.gettempdir(), "swing-push-%s.json" % mark)
    if os.path.isfile(kept):
        push = json.load(open(kept))
    else:
        push = touch.apart(made, chest, many // each)
        json.dump(push, open(kept, "w"))
    for k in range(many):
        a, b = push[k // each % len(push)], push[(k // each + 1) % len(push)]
        _LOOSE[k]["push"] = {side: tuple(tuple(x + (y - x) * (k % each) / each for x, y in zip(v, w)) for v, w in zip(a[side], b[side])) for side in a}
    return _LOOSE


def said(t):
    """What is said of the body then."""
    all_ = loosely()
    out = dict(all_[round((t % ROUND) / ROUND * len(all_)) % len(all_)])
    out["rolls"] = rolls_(t)
    return out


def tight(t):
    """The same without anything loose. The chest hears of it first, then the hips, the legs, the free hand and the fingers."""
    late = {"pelvis": -0.07, "chest": -0.11, "look": -0.17, "right leg": -0.03, "left leg": 0.03, "toes": 0.05, "left": -0.02, "right": -0.02}
    out, rows = {}, {}
    for name, (at, shape) in WHERE.items():
        by = late.get(name, 0.03 if "wrist" in name else 0.0)
        if name in ("left", "right"):
            # What the springs take from a free arm; the one on the line is right there.
            hangs, side, air, _ = on_line(t)
            by *= 1 - (hangs if (name == "right") == (side > 0) else min(max((air - 0.6) / 0.25, 0.0), 1.0) if air else 0.0)
        row = rows.setdefault(by, curve(t - by))
        # A limb gives from the top down: a thigh goes first and its shin follows, an upper arm pulls the forearm after it.
        after = 0.055 if name.endswith("leg") or name in ("left", "right") and by else 0.0
        later = rows.setdefault(by + after, curve(t - by - after))
        value = []
        for part in shape:
            if isinstance(part, tuple):
                value.append(tuple(row[at:at + len(part)]))
                at += len(part)
            else:
                value.append(later[at])
                at += 1
        out[name] = tuple(value)
    return out


def pulls(many, dt):
    """What pulls at whatever hangs loosely on him, at every step: his weight and how he is flung about, and the wind against him, in g. On the line
    that is down and away from it, two or three times his weight at the bottom; in the air it is next to nothing but the wind."""
    way = swings(3 * len(SWINGS) + 1)
    at_ = [where(way, ROUND + k * dt)[0] for k in range(-1, many + 1)]
    out = []
    for k in range(1, many + 1):
        speed = tuple((c - a) / (2 * dt) for a, c in zip(at_[k - 1], at_[(k + 1) if k + 1 < len(at_) else k]))
        more = tuple((a - 2 * b + c) / dt / dt for a, b, c in zip(at_[k - 1], at_[k], at_[(k + 1) if k + 1 < len(at_) else k]))
        more = more if long(more) < 60 else (0.0, 0.0, 0.0)
        out.append([(-more[n] - (9.81 if n == 2 else 0) - speed[n] * 0.30) / 9.81 for n in range(3)])
    return touch.smooth(out, round(0.07 / dt), True)


def collar(from_, arm_, lies, out):
    """Where a collarbone points, in the chest's space, for where its arm does. `lies`: as it is at rest. In degrees a real one comes some 35 up,
    hardly 6 down, 24 ahead and 20 back."""
    x, y, z = unit(rot(from_, arm_))
    high = math.degrees(math.acos(min(max(-z, -1.0), 1.0)))
    rises = lambda a, b: (lambda s: s * s * (3 - 2 * s))(min(max((high - a) / (b - a), 0.0), 1.0))  # noqa: E731
    # An arm across the body takes its shoulder along too.
    ahead = min(max(y * 22 - x * out * 8 * (1 if x * out < 0 else 0), -18.0), 24.0) * min(1.0, 0.25 + math.hypot(x, y))
    up, turn = math.radians(-3 + 38 * rises(35, 150)) + math.asin(min(max(lies[2], -1.0), 1.0)), math.radians(ahead) + math.atan2(lies[1], lies[0] * out)
    return math.cos(up) * math.cos(turn) * out, math.cos(up) * math.sin(turn), math.sin(up)


# How far behind the chest an upper arm can be (as a part of its length), for how high it points, from straight down to straight up.
BEHIND = ((-1.0, 0.45), (-0.65, 0.72), (-0.2, 0.42), (0.2, 0.30), (0.7, 0.20), (1.0, 0.08))


def human(chest, out, shoulder, to, elbow, upper, lower):
    """Where the hand goes, and the elbow, for a shoulder that only turns as far as a real one: no elbow behind the shoulder blades, or through the chest."""
    way = add(to, shoulder, -1)
    far = min(max(long(way), abs(upper - lower) + 0.5), upper + lower - 0.01)
    way = unit(way)
    side = unit(add(elbow, way, -dot(elbow, way)))
    along = (upper * upper - lower * lower + far * far) / (2 * far)
    points = add(tuple(x * along for x in way), side, math.sqrt(max(upper * upper - along * along, 0.0)))
    x, y, z = unit(rot(back(chest), points))
    near = next(((a, b) for a, b in zip(BEHIND, BEHIND[1:]) if z <= b[0]), BEHIND[-2:])
    least = -(near[0][1] + (near[1][1] - near[0][1]) * (z - near[0][0]) / (near[1][0] - near[0][0]))
    # Across the body only as far as it goes in front of it.
    most = 0.12 + 0.62 * max(y, 0.0)
    if y >= least and x * out >= -most:
        return to, elbow
    y = max(y, least)
    x = max(x * out, -most) * out
    wide, left = math.hypot(x, z), math.sqrt(max(1 - y * y, 0.0))
    points = rot(chest, unit((x * left / max(wide, 1e-6), y, z * left / max(wide, 1e-6))))
    there = add(shoulder, points, upper)
    return add(there, unit(add(to, there, -1)), lower), points


def pose(p):
    """All bones for what is said of them. The root is where the soles would be, the hips a meter over it."""
    body = skeleton()[0]
    over, around = p.get("rolls", (0, 0))
    whole = lambda q: mul(mul(spun(X, over), q), spun(Z, around))  # noqa: E731
    leans = lambda turn, ahead, aside: whole(mul(mul(spun(Y, -aside), spun(X, -ahead)), spun(Z, turn)))  # noqa: E731
    hips, chest = leans(*p["pelvis"]), leans(*p["chest"])
    waist = p.get("waist") or tuple((a + b) / 2 for a, b in zip(p["pelvis"], p["chest"]))
    turned = {"HIPS": hips, "SPINE3": chest, "SPINE1": leans(*(a + (b - a) * 0.62 for a, b in zip(p["pelvis"], waist))), "SPINE2": leans(*(a + (b - a) * 0.42 for a, b in zip(waist, p["chest"])))}
    turn, up, lies = p["look"]
    turned["HEAD"] = whole(mul(mul(spun(Z, turn), spun(X, up)), spun(Y, lies)))
    # The neck leans ahead of the back, and the head sits on it as it wants to.
    turned["NECK"] = mul(motion.blend(turned["SPINE3"], turned["HEAD"], 0.35), spun(X, -20))
    turned = {n: mul(q, rest(n)[0]) for n, q in turned.items()}
    middle, places, limbs = (0.0, 0.0, 100.0), {}, {}
    for k, side in enumerate(("LEFT", "RIGHT")):
        out = lambda v: (v[0] if k == 0 else -v[0], v[1], v[2])  # noqa: E731, B023
        way, reach, knee = p[side.lower() + " leg"]
        limbs[side + "HIP"] = (side + "KNEE", side + "ANKLE", (rot(hips, unit(out(way))), reach), rot(hips, out(knee)))
        way, reach, elbow = p[side.lower()]
        by = min(max(p["by " + side.lower()][0], 0.0), 1.0)
        told = lambda v: unit(add(tuple(x * by for x in out(unit(v))), rot(chest, out(unit(v))), 1 - by))  # noqa: E731, B023
        limbs[side + "SHOULDER"] = (side + "ELBOW", side + "WRIST", (told(way), reach), told(elbow))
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
            # A shoulder goes along with its arm, as far as one can: up when the arm is over the head, ahead when it reaches there, never far down.
            carried = mul(turned[above], q)
            now = rot(mul(carried, back(rest(name)[0])), unit(add(rest(side + "SHOULDER")[1], rest(name)[1], -1)))
            high = rot(chest, Z)
            goes = collar(back(chest), limbs[side + "SHOULDER"][2][0], rot(back(chest), now), 1 if side == "LEFT" else -1)
            turned[name] = mul(mul(framed(rot(chest, goes), high), back(framed(now, high))), carried)
        elif name in limbs:
            b, c, (way, reach), elbow = limbs[name]
            both = long(add(rest(b)[1], rest(name)[1], -1)) + long(add(rest(c)[1], rest(b)[1], -1))
            to = add(places[name], way, min(reach, 0.997) * both)
            arm = name.endswith("SHOULDER")
            if arm and p.get("push"):
                # Out of the body, where it would go through it (touch.py).
                wrist_, elbow_ = p["push"][side]
                to, elbow = add(to, rot(chest, wrist_)), add(unit(elbow), rot(chest, elbow_), 0.09)
                off = add(to, places[name], -1)
                to = add(places[name], unit(off), min(max(long(off), 0.42 * both), 0.997 * both))
            if arm and not p.get("wall"):
                to, elbow = human(chest, 1 if side == "LEFT" else -1, places[name], to, elbow, long(add(rest(b)[1], rest(name)[1], -1)), long(add(rest(c)[1], rest(b)[1], -1)))
            bent(turned, places, name, b, c, to, natural(turned, side + "CLAVICLE" if arm else "HIPS", (name, b, c), unit(add(to, places[name], -1)), elbow))
            lower = mul(turned[b], back(rest(b)[0]))
            if arm:
                up, turns = p[side.lower() + " wrist"]
                axis, (points, faces) = unit(add(rest(c)[1], rest(b)[1], -1)), palm(side)
                turns = min(max(turns, -TURNS), TURNS) * (1 if k_of(side) == 0 else -1)
                turned[c] = mul(mul(mul(lower, spun(unit(cross(points, faces)), -min(max(up, -BENDS), BENDS))), spun(axis, turns)), rest(c)[0])
                rolls = split(mul(back(mul(turned[side + "CLAVICLE"], back(rest(side + "CLAVICLE")[0]))), mul(turned[name], back(rest(name)[0]))), unit(add(rest(b)[1], rest(name)[1], -1)))[1]
                for bone, end, degrees in ((name, b, rolls * TWISTS["SHOULDER"]), (b, c, turns * TWISTS["ELBOW"])):
                    axis = unit(add(rest(end)[1], rest(bone)[1], -1))
                    turned[bone + "TWIST"] = mul(mul(mul(turned[bone], back(rest(bone)[0])), spun(axis, degrees)), rest(bone + "TWIST")[0])
            else:
                # The foot goes on where the shin points.
                n, out = (1, 1) if side == "LEFT" else (0, -1)
                toes, roll, turn_ = p["toes"][n], p["feet"][n], p["feet"][n + 2]
                foot = mul(mul(mul(lower, spun(Z, -out * turn_)), spun(X, -toes)), spun(Y, out * roll))
                # The toes themselves give the other way.
                turned[c], turned[side + "FOOT"] = mul(foot, rest(c)[0]), mul(mul(foot, spun(X, 0.45 * toes - 14)), rest(side + "FOOT")[0])
        elif name not in turned:
            turned[name] = mul(turned[above], q)
            finger = next((n for n, f in enumerate(FINGERS) if name.startswith(side + "HAND" + f)), None)
            if finger is not None:
                points, looks = palm(side)
                ways, hand = (points, looks, cross(points, looks)), 1 if side == "LEFT" else -1
                joint = min(int(name[-1]) if name[-1].isdigit() else 1, 3) - 1
                much = p[side.lower() + " hand"][finger]
                # A finger rolls up from its middle joint, most of all there; a thumb lies down over the others.
                if finger:
                    turns = [((0, 1, 0), TOGETHER[finger] * min(max(much / 80, 0), 1))] * (joint == 0) + [((0, 0, 1), much * (0.9, 1.2, 0.9)[joint])]
                elif much > 0:
                    turns = [(axis, by * much / GRIP[0]) for axis, by in THUMB[joint]]
                else:
                    turns = [((0, 0, 1), much * (0.5, 0.9, 1.2)[joint])]
                for (a, b, c), by in reversed(turns) if finger else turns:
                    # The other hand is this one in a mirror.
                    axis = tuple(hand * (a * ways[0][k] + b * ways[1][k]) + c * ways[2][k] for k in range(3))
                    turned[name] = mul(turned[name], spun(rot(back(rest(name)[0]), unit(axis)), by))
    out = {}
    for name, parent, _, _ in body.bones:
        above = turned[body.bones[parent][0]] if parent >= 0 else None
        out[name] = (motion.unit(mul(back(above), turned[name])) if above else turned[name], None)
    root = out["ROOT"][0]
    out["ROOT"], out["HIPS"] = (root, (0.0, 0.0, 0.0)), (out["HIPS"][0], rot(back(root), middle))
    return out


def k_of(side):
    return 0 if side == "LEFT" else 1


FALLS = 8.0


def falls(t):
    """In the air with no line: the arms swept back like wings, the knees now high and now lower, one leg and then the other let go of for a while, and
    the wind in all of it. 8 seconds, round and round."""
    w = 2 * math.pi / FALLS
    s = lambda k, off=0.0: math.sin(w * k * t + off)  # noqa: E731
    p = wings(13 * s(1), 0.74 + 0.20 * s(2, 1.0), 0.62 + 0.30 * s(1, 2.0), 5 * s(2, 0.5), 8 * s(1, 0.7))
    for n, side in enumerate(("right", "left")):
        # A leg that is let go of swings out behind him and is pulled in again.
        loose = max(s(1, 0.3 + math.pi * n), 0.0) ** 2
        way, reach, knee = p[side + " leg"]
        p[side + " leg"] = (unit(add(unit(way), (0.10, -0.62, -0.30), loose)), reach + 0.30 * loose + 0.02 * s(7, n), knee)
        way, reach, elbow = p[side]
        p[side] = (unit(add(unit(way), (0.06 * s(5, 2 * n), 0.07 * s(6, 1 + 2 * n), 0.10 * s(4, 3 * n)))), reach + 0.03 * s(5, 1 + n), elbow)
        p[side + " wrist"] = (20 + 11 * s(6, 2 * n), 12 * s(5, 1 + n))
    p["toes"] = (30 + 14 * s(4) + 10 * s(1, 0.3), 32 + 14 * s(4, 2) + 10 * s(1, 3.4))
    p["feet"] = (14 + 8 * s(3), 12 + 8 * s(3, 2), 6 + 8 * s(4, 1), 4 + 8 * s(4, 3))
    p["look"] = (p["look"][0] + 9 * s(2, 2), p["look"][1] + 5 * s(3), p["look"][2])
    return p


_FALLS = []


def falling(t, rate=30):
    """The same as bones, with no arm in anything."""
    if not _FALLS:
        chest, many = (lambda now: mul(now["SPINE3"][0], back(rest("SPINE3")[0]))), round(FALLS * rate)
        _FALLS.extend(touch.apart(lambda n, push: pose(dict(falls(n / rate), push=push)), chest, many, True))
    return pose(dict(falls(t), push=_FALLS[round(t * rate) % len(_FALLS)]))


HOOKS = 2.4


def hook(t, steep):
    """Pulled along by the rope of a grappling hook, which goes up by so many degrees: one arm is long and carries all of him, that shoulder comes along,
    the hips and then the legs trail, and the free arm is for balance. 2.4 seconds, round and round."""
    w = 2 * math.pi / HOOKS
    s = lambda k, off=0.0: math.sin(w * k * t + off)  # noqa: E731
    up, lies = math.radians(steep), (90 - steep)
    line = (0.10 + 0.01 * s(3), math.cos(up), math.sin(up))
    high = min(max((steep - 15) / 59, 0), 1)
    p = key((10 + 4 * s(1), 0.80 * lies + 3 * s(2, 0.6), 7 + 3 * s(1, 1)), (26 + 3 * s(1, 0.7), 0.62 * lies - 6 + 3 * s(2, 1.4), 15 + 2 * s(1, 1.5)), (5, 0.42 * steep + 4 + 2 * s(2, 2), 7 + 2 * s(1, 2)),
            (line, 0.985, (1, -0.3, -0.35)), 1, ((0.52 + 0.05 * s(2), -0.62 + 0.08 * s(3, 1), -0.52 - 0.12 * high), 0.84 + 0.03 * s(3), (0.5, -1, 0.15)), 0,
            (((0.12, -0.36 + 0.05 * s(3, 0.4), -0.92), 0.955 + 0.015 * s(3), (0.3, 1, 0)), ((0.24, 0.06 + 0.30 * high + 0.09 * s(2, 1.1), -0.90), 0.68 + 0.04 * s(2, 0.3), (0.45, 1, 0.15))),
            (50 + 7 * s(3, 2), 44 + 8 * s(3, 0.5)), (GRIP, LOOSE), ((0, 3), (14 + 8 * s(3, 1), 8 * s(2, 2))))
    p["feet"] = (8 + 5 * s(2), 12 + 5 * s(2, 2), 6, 10)
    return p


HOOKED = 4.0


def hooked(t):
    """On the rope at a wall he looks at: he hangs on one long arm, the soles on the wall, and breathes. 4 seconds, round and round."""
    w = 2 * math.pi / HOOKED
    s = lambda k, off=0.0: math.sin(w * k * t + off)  # noqa: E731
    p = key((-8 + 2 * s(1), -12 + 1.5 * s(2), 6 + 1.5 * s(1, 1)), (12 + 2 * s(1, 0.5), 8 + 2 * s(2, 0.5), 15 + 1.5 * s(1, 1.3)), (-6 + 9 * s(1, 2), 14 + 3 * s(1, 1), 5),
            ((0.16, 0.20, 0.97), 0.985, (1, -0.3, -0.2)), 1, ((0.62, 0.30 + 0.04 * s(2), -0.74), 0.80 + 0.02 * s(2, 1), (0.6, -1, -0.1)), 0,
            (((0.26, 0.74, -0.62), 0.66 + 0.01 * s(2), (0.6, 1, 0.6)), ((0.20, 0.52, -0.83), 0.84 + 0.01 * s(2, 1), (0.4, 1, 0.4))), (-14 + 2 * s(2), -4 + 2 * s(2, 1)), (GRIP, OPEN), ((0, 3), (22, 6)))
    p["feet"] = (4, 4, 6, 8)
    return p


def loops_of(tell, seconds, rate):
    """Such a loop as bones, with no arm in anything."""
    chest, many = (lambda now: mul(now["SPINE3"][0], back(rest("SPINE3")[0]))), round(seconds * rate)
    push = touch.apart(lambda n, push: pose(dict(tell(n / rate), push=push)), chest, many, True)
    return [pose(dict(tell(n / rate), push=push[n % len(push)])) for n in range(many)]


def pictures(which, rate=30):
    """For the game (tools/roles.py): a swing, 0 to 3, from where its web is shot to where the next one is; "air": falling; "hang": waiting on the web."""
    if which == "hooked":
        return loops_of(hooked, HOOKED, rate)
    if isinstance(which, str) and which.startswith("hook-"):
        return loops_of(lambda t: hook(t, float(which[5:])), HOOKS, rate)
    if which == "air":
        return [falling(n / rate) for n in range(round(FALLS * rate))]
    if which == "hang":
        import crawl
        return [crawl.hangs(n / rate) for n in range(round(crawl.WAITS * rate))]
    begins, many = BEGINS[which] - SHOOTS, round(SWINGS[which][1] * rate)
    return [at(begins + n * SWINGS[which][1] / many) for n in range(many + 1)]


def at(t):
    return pose(said(t))


# ---- the way through the air, for the film: what the game's layer does with real walls

LINE = 23.0
# From the middle of the street to the walls the lines hold on to, and how high it all is.
STREET, HIGH = 11.5, 40.0


def swings(many):
    """Each swing: where it begins and where its line holds on, in meters (x left, y ahead, z up). Right hand first: its wall is on the right."""
    out, at_ = [], (0.0, 0.0, HIGH)
    for n in range(many):
        side, (holds, whole) = -1 if n % 2 == 0 else 1, SWINGS[n % len(SWINGS)][:2]
        a = math.radians(IN)
        one = {"from": at_, "top": (side * STREET, at_[1] + LINE * math.sin(a), at_[2] + LINE * math.cos(a)), "side": side, "holds": holds}
        end, way, gap = held(one, holds), held(one, holds, True), whole - holds
        # It falls as fast as it takes to be as high again when the next line pulls.
        one.update(end=end, way=way, falls=2 * (way[2] * gap - (HIGH - end[2])) / gap ** 2)
        out.append(one)
        at_ = flies(one, gap)
    return out


def flies(one, g):
    return tuple(one["end"][k] + one["way"][k] * g - (one["falls"] * g * g / 2 if k == 2 else 0) for k in range(3))


def angle(s):
    """How far the line leans ahead, for a share of the time on it: slower at both ends, fastest at the bottom."""
    return IN + (OUT - IN) * (s - 0.066 * math.sin(2 * math.pi * s))


def held(one, t, speed=False):
    if speed:
        a, b = held(one, t - 0.01), held(one, t)
        return tuple((y - x) / 0.01 for x, y in zip(a, b))
    s = t / one["holds"]
    a = math.radians(angle(s))
    # It comes toward the wall of its line and away from it again.
    aside = one["side"] * 1.9 * math.sin(math.pi * s) - one["from"][0] * s
    return one["from"][0] + aside, one["top"][1] - LINE * math.sin(a), one["top"][2] - LINE * math.cos(a)


def where(all_, t):
    """Where the hips are then, and the line: (hand, 0 to 1 how far it is out, its far end), or None."""
    n, s = found(t)
    one, whole = all_[n], SWINGS[n % len(SWINGS)][1]
    hand = "RIGHT" if one["side"] < 0 else "LEFT"
    if s <= one["holds"]:
        return held(one, s), (hand, 1.0, one["top"])
    at_ = flies(one, s - one["holds"])
    if s > whole - SHOOTS and n + 1 < len(all_):
        return at_, ("LEFT" if hand == "RIGHT" else "RIGHT", min((s - whole + SHOOTS) / (SHOOTS - STICKS), 1.0), all_[n + 1]["top"])
    return at_, None


# From the bone of the wrist to the skin under it, in cm.
UNDER = 2.7


def wrist(pose_, side, bones=None):
    """Where the web comes out of a wrist in that pose, and where it goes through the palm: from the root."""
    # `bones`: those of the body that is seen, if it isn't a hero's.
    bones, turned, places = bones or skeleton()[0].bones, {}, {}
    for name, parent, q, p in bones:
        q, at_ = (pose_[name][0], pose_[name][1] or p) if name in pose_ else (q, p)
        above = bones[parent][0] if parent >= 0 else None
        turned[name] = mul(turned[above], q) if above else q
        places[name] = add(places[above], rot(turned[above], at_)) if above else at_
    # The web comes out under the wrist, where the veins are, and through the palm.
    faces = rot(mul(turned[side + "WRIST"], back(rest(side + "WRIST")[0])), palm(side)[1])
    a, b = places[side + "WRIST"], places[side + "HANDMIDDLE1"]
    along = unit(add(b, a, -1))
    return add(add(a, faces, UNDER), along, -1.0), add(add(b, faces, 2.4), along, -1.5), places


if __name__ == "__main__":
    worst, many = {}, 330
    for n in range(many):
        deep, side, what = touch.deepest(at(n * ROUND / many))
        if deep > worst.get(what, (0,))[0]:
            worst[what] = (deep, side, n * ROUND / many)
    print("arms inside of something, at most:", ", ".join("%s %.1f cm (%s at %.2f)" % (what, *one) for what, one in sorted(worst.items(), key=lambda one: -one[1][0])) or "nowhere")
