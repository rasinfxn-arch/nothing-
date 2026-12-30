"""Moves made for other bodies, on the body of a DCUO hero.

Two kinds of files are read: glb (the user's own downloads and the free pack Zenith City uses) and `.anim`, what
tools/unreal_moves.py writes out of the user's Fab packs. All of them have the bones of Unreal's mannequin.
`moved(source, seconds)` is one moment of a move as {bone: (turn, place)}, the way tools/anim_file.py takes it: in place,
with the hips where their feet stand on the ground. Private use on this computer: what comes out is not shared.
"""
import json
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import flight  # noqa: E402
import motion  # noqa: E402
from superjump import back, mul, rot  # noqa: E402

DOWNLOADS = os.environ.get("REBIRTH_MOVES", os.path.join(os.path.expanduser("~"), "Downloads"))
OUT = os.environ.get("REBIRTH_ANIMS", os.path.expanduser(r"~\rebirth-build\anim-out"))
RATE = 30


class Exported:
    """An animation written by tools/unreal_moves.py: where every bone is, thirty times a second."""

    def __init__(self, name):
        with open(name if os.path.isabs(name) else os.path.join(OUT, name + ".anim"), "rb") as file:
            d = file.read()
        size = struct.unpack_from("<I", d)[0]
        self.head = json.loads(d[4:4 + size])
        self.bones, self.frames, self.length = [b.lower() for b in self.head["bones"]], self.head["frames"], self.head["length"]
        self.rows, self.at = d, 4 + size
        self.rest = {b: (tuple(r[:4]), tuple(r[4:])) for b, r in zip(self.bones, self.head["rest"])}

    def picture(self, n):
        n, out = min(max(n, 0), self.frames - 1), {}
        for k, bone in enumerate(self.bones):
            v = struct.unpack_from("<7f", self.rows, self.at + 28 * (n * len(self.bones) + k))
            out[bone] = (v[:4], v[4:])
        return out

    def whole(self, t):
        x = min(max(t, 0.0), self.length) * RATE
        n, part = int(x), x - int(x)
        a = self.picture(n)
        if part < 1e-3 or n + 1 >= self.frames:
            return a
        b = self.picture(n + 1)
        return {bone: (motion.blend(q, b[bone][0], part), motion.slide(p, b[bone][1], part)) for bone, (q, p) in a.items()}


class Downloaded(flight.Pack):
    """A glb with one animation."""

    def __init__(self, path, clip=None):
        super().__init__(path if os.path.isabs(path) else os.path.join(DOWNLOADS, path + ".glb"))
        self.clip = clip or next(iter(self.clips))
        self.length = max(self.numbers(s["input"])[-1][0] for s in self.clips[self.clip]["samplers"])
        self.rest = self.scaled(None, 0.0)

    def scaled(self, clip, t):
        out = {name.lower(): value for name, value in super().whole(clip, t).items() if name}
        if not hasattr(self, "times"):
            # Some files count in meters, the game in centimeters.
            self.times = 100.0 if out["head"][1][2] - out["foot_l"][1][2] < 10 else 1.0
        return {name: (q, tuple(v * self.times for v in p)) for name, (q, p) in out.items()}

    def whole(self, t):
        return self.scaled(self.clip, t)


_kept = {}


def source(name):
    if name not in _kept:
        kind = Downloaded if name.endswith("_anim_only") else Exported
        _kept[name] = kind(name)
    return _kept[name]


def length(name):
    return source(name).length


def names(bones):
    """Which of their bones is which of ours: bodies with five pieces of spine have another middle."""
    out = dict(flight.MAP)
    if "spine_05" in bones:
        out.update(SPINE2="spine_03", SPINE3="spine_05")
    return out


def moved(name, t, still=True):
    """A moment of a move on the hero's body. `still`: whatever their ground bone does, the hero stays over its spot."""
    one = source(name)
    rest, now, known = one.rest, one.whole(t), names(one.rest)
    if still and "root" in now:
        # As seen from their ground bone, which then stands as it does at rest.
        (rq, rp), (r0q, r0p) = now["root"], rest["root"]
        turn = mul(r0q, back(rq))
        now = {bone: (mul(turn, q), tuple(a + b for a, b in zip(r0p, rot(turn, tuple(x - y for x, y in zip(p, rp)))))) for bone, (q, p) in now.items()}
    body, ours = flight.skeleton()
    turned, out = {}, {}
    for bone, parent, q, _ in body.bones:
        above, theirs = turned[body.bones[parent][0]] if parent >= 0 else (0, 0, 0, 1), known.get(bone)
        if theirs in now:
            way = ours[bone][0]
            to = flight.TOWARDS.get(bone)
            if to and known.get(to) in rest:
                way = mul(flight.between(flight.less(ours[to][1], ours[bone][1]), flight.less(rest[known[to]][1], rest[theirs][1])), way)
            whole = motion.unit(mul(mul(now[theirs][0], back(rest[theirs][0])), way))
        else:
            whole = mul(above, q)
        turned[bone] = whole
        out[bone] = (mul(back(above), whole), None)
    root = out["ROOT"][0]
    out["ROOT"] = (root, (0.0, 0.0, 0.0))
    # The hips go up and down as theirs do, as much as our legs are longer.
    high, theirs_high = ours["HIPS"][1][2] - ours["LEFTFOOT"][1][2], rest["pelvis"][1][2] - rest["ball_l"][1][2]
    ground = rest["root"][1][2] if "root" in rest else 0.0
    share = high / theirs_high
    x, y, z = now["pelvis"][1]
    out["HIPS"] = (out["HIPS"][0], rot(back(root), (x * share, y * share, (z - ground) * share)))
    return out


def clip(name, begin=0.0, end=None, seconds=None, loops=False):
    """Pictures from one second of a move to another, taking so long. A loop leaves out the last picture: it is the first."""
    end = length(name) if end is None else end
    seconds = seconds or end - begin
    count = max(2, round(seconds * RATE))
    return [moved(name, begin + (end - begin) * n / count) for n in range(count if loops else count + 1)]


def feet(pose):
    """How high the lowest foot of a pose is: 0 is the ground."""
    whole = placed(pose)
    return min(whole[bone][1][2] for bone in ("LEFTFOOT", "RIGHTFOOT", "LEFTANKLE", "RIGHTANKLE"))


def placed(pose):
    """Where every bone is: {bone: (turn, place)}."""
    bones, out = flight.skeleton()[0].bones, {}
    for bone, parent, q, p in bones:
        q, p = pose[bone][0] if bone in pose else q, (pose[bone][1] if bone in pose and pose[bone][1] is not None else p)
        if parent >= 0:
            pq, pp = out[bones[parent][0]]
            q, p = mul(pq, q), tuple(a + b for a, b in zip(pp, rot(pq, p)))
        out[bone] = (q, p)
    return out


def stood(poses, high=0.0):
    """The same poses, all as much higher or lower as puts the lowest foot of them on the ground."""
    ground = flight.skeleton()[1]
    sole = min(ground["LEFTFOOT"][1][2], ground["RIGHTFOOT"][1][2])
    up = sole + high - min(min(placed(p)[b][1][2] for b in ("LEFTFOOT", "RIGHTFOOT")) for p in poses[:: max(1, len(poses) // 12)])
    root = poses[0]["ROOT"][0]
    return [dict(p, HIPS=(p["HIPS"][0], tuple(a + b for a, b in zip(p["HIPS"][1], rot(back(root), (0, 0, up)))))) for p in poses]


if __name__ == "__main__":
    for word in sys.argv[1:] or ["roll_inplace_anim_only", "sitting_idle_loop_anim_only"]:
        poses = clip(word)
        a, b = placed(poses[0]), placed(poses[len(poses) // 2])
        print(word, "%.2f s" % length(word), "hips", [round(v, 1) for v in a["HIPS"][1]], "middle", [round(v, 1) for v in b["HIPS"][1]], "feet %.1f" % feet(poses[0]), "head", [round(v, 1) for v in a["HEAD"][1]],
              "hands", [round(v) for v in a["LEFTWRIST"][1]], [round(v) for v in a["RIGHTWRIST"][1]])
