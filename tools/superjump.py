"""The super jump into flight, put together from four animations of the game, picture by picture.

Jump is held for three seconds: the hero goes down (ACROBATICBOOSTENTER01) and stays there under tension (…02). Then it
shoots up (FLYSPINABILITY01 without its spin, slower towards its end), opens up (FLYINGAOE01) and hovers (FLYIDLE01).
The last part of both flying moves drops back to the ground within a tenth of a second, so it is left out.
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import motion  # noqa: E402

BASE, AREA = r"BASE\DCHRANIMBA101.UPK", r"ICONIC\DCHRANIMICO113.UPK"
HOLD = 3.0
# (when it begins, how long it takes over from the one before)
DOWN, TENSE, UP, OPEN, HOVER = (0.0, 0.0), (0.55, 0.12), (HOLD, 0.05), (HOLD + 1.05, 0.35), (HOLD + 2.0, 0.55)
LENGTH = HOLD + 3.6
HIGH = 3200.0
PLACE = (-6.0, -2.0)


def mul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz)


def back(q):
    return (-q[0], -q[1], -q[2], q[3])


def rot(q, v):
    x, y, z, w = q
    t = (2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0]))
    return (v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0])


def soft(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


_sets = {}


def move(file, name):
    if file not in _sets:
        _sets[file] = motion.Set(file)
    return _sets[file].motion(name)


def standing(pose, height=None, straight=False):
    """The pose with its hips over one spot. `straight`: without any turn around the upright axis."""
    root, hips = pose["ROOT"][0], pose["HIPS"]
    whole, at = mul(root, hips[0]), rot(root, hips[1])
    if straight:
        ahead = rot(whole, (0, 0, 1))       # points to -y when the hero looks ahead
        angle = math.atan2(-ahead[0], -ahead[1])
        whole = mul((0, 0, math.sin(angle / 2), math.cos(angle / 2)), whole)
    at = (*PLACE, at[2] if height is None else height)
    out = dict(pose)
    out["HIPS"] = (mul(back(root), whole), rot(back(root), at))
    return out


def mixed(a, b, t):
    if t <= 0:
        return a
    if t >= 1:
        return b
    return {bone: (motion.blend(a[bone][0], b[bone][0], t), motion.slide(a[bone][1], b[bone][1], t) if a[bone][1] is not None and b[bone][1] is not None else a[bone][1]) for bone in a}


def spin_frame(t):
    """The first half at its own speed, then slower and slower, up to picture 24."""
    f = 30 * t
    return f if f < 12 else 12 + 12 * (1 - math.exp(-(f - 12) / 12))


def spinning(t, straight=True):
    return standing(move(BASE, "FLYSPINABILITY01").pose(spin_frame(t)), 134 if straight else None, straight)


def pose(t):
    """How the hero holds itself `t` seconds after jump was pressed."""
    now = move(BASE, "ACROBATICBOOSTENTER01").pose(min(30 * t, 19))
    now = mixed(now, move(BASE, "ACROBATICBOOSTENTER02").pose(min(30 * max(t - TENSE[0], 0), 29)), soft((t - TENSE[0]) / TENSE[1]))
    if t < HOLD:
        # Lower and trembling the longer it is held.
        load = soft((t - 0.6) / 2.2)
        # The last moment: down hard, then a blink of stillness before it goes off.
        dip = 13 * soft((t - HOLD + 0.24) / 0.14)
        load *= 1 + 1.6 * soft((t - 2.2) / 0.5) * (t < HOLD - 0.1)
        root = now["ROOT"][0]
        at = rot(root, now["HIPS"][1])
        at = (at[0] + 0.5 * load * math.sin(71 * t), at[1], at[2] - 4 * min(load, 1) - dip + 0.6 * load * math.sin(93 * t))
        now = dict(now, HIPS=(now["HIPS"][0], rot(back(root), at)))
    if t >= UP[0]:
        now = mixed(now, spinning(t - UP[0]), soft((t - UP[0]) / UP[1]))
    if t >= OPEN[0]:
        now = mixed(now, standing(move(AREA, "FLYINGAOE01").pose(min(3 + 30 * (t - OPEN[0]), 24)), 134, True), soft((t - OPEN[0]) / OPEN[1]))
    if t >= HOVER[0]:
        now = mixed(now, standing(move(BASE, "FLYIDLE01").pose((30 * (t - HOVER[0])) % 46), None, True), soft((t - HOVER[0]) / HOVER[1]))
    return now


def height(t):
    """How far up the hero is: off like a shot, then slower."""
    t = max(t - HOLD - 0.05, 0)
    return HIGH * (1 - math.exp(-2.9 * t))


def clip(which, rate):
    """Poses for tools/preview.py."""
    if which == "jump":
        return [pose(n / rate) for n in range(int(LENGTH * rate))]
    straight = which == "straight"
    original = move(BASE, "FLYSPINABILITY01")
    return [standing(original.pose(n * 30 / rate), 150, straight) for n in range(int(0.8 * rate) + 1)]


def check():
    import json
    rate, worst, before = 60, (0, 0, ""), None
    for n in range(int(LENGTH * rate)):
        now = pose(n / rate)
        if before:
            for bone in now:
                angle = 2 * math.degrees(math.acos(min(1, abs(sum(a * b for a, b in zip(now[bone][0], before[bone][0]))))))
                worst = max(worst, (round(angle, 1), round(n / rate, 2), bone))
        before = now
    ways = []
    for n in range(0, 25):
        p = spinning(n / 30)
        ahead = rot(mul(p["ROOT"][0], p["HIPS"][0]), (0, 0, 1))
        ways.append(abs(math.degrees(math.atan2(ahead[0], -ahead[1]))))
    print(json.dumps({"largest turn of a bone in 1/60 s": worst, "turn left in the spin, degrees": round(max(ways), 2)}))


if __name__ == "__main__":
    check()
