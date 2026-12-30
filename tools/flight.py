"""Flying poses for a hero: frozen moments of the game's own animations, and moves of the free mesh2motion pack (CC0) that
Zenith City uses, moved onto the game's skeleton. `alive` makes a loop out of a still one: breath, wind and sway.
"""
import json
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import motion  # noqa: E402
from package import COOKED  # noqa: E402
from superjump import BASE, back, mul, rot  # noqa: E402

PACK = os.environ.get("REBIRTH_FLIGHTS", os.path.expanduser(r"~\Documents\Unreal Projects\ZenithCity\AssetSources\packs\mesh2motion\HA_.glb"))
BODY = r"CHARACTER\NPC\ICONIC\ASSOCIATE\DCHRNPCICOASC102.UPK"
SIDES = {"thigh": "HIP", "calf": "KNEE", "foot": "ANKLE", "ball": "FOOT", "clavicle": "CLAVICLE", "upperarm": "SHOULDER", "lowerarm": "ELBOW", "hand": "WRIST"}
MAP = {"HIPS": "pelvis", "SPINE1": "spine_01", "SPINE2": "spine_02", "SPINE3": "spine_03", "NECK": "neck_01", "HEAD": "head"}
for _word, _side in (("LEFT", "_l"), ("RIGHT", "_r")):
    MAP.update({_word + ours: theirs + _side for theirs, ours in SIDES.items()})
    MAP.update({"%sHAND%s%d" % (_word, f.upper(), n): "%s_0%d%s" % (f, n, _side) for f in ("index", "middle", "ring", "pinky", "thumb") for n in (1, 2, 3)})
# Which bone a limb points at. The two bodies rest with their arms and legs at other angles.
TOWARDS = {}
for _word in ("LEFT", "RIGHT"):
    TOWARDS.update({_word + a: _word + b for a, b in (("HIP", "KNEE"), ("KNEE", "ANKLE"), ("ANKLE", "FOOT"), ("SHOULDER", "ELBOW"), ("ELBOW", "WRIST"), ("WRIST", "HANDMIDDLE1"))})
    TOWARDS.update({"%sHAND%s%d" % (_word, f, n): "%sHAND%s%d" % (_word, f, n + 1) for f in ("INDEX", "MIDDLE", "RING", "PINKY", "THUMB") for n in (1, 2)})


def between(a, b):
    """The shortest turn from one direction to another."""
    na, nb = math.sqrt(sum(v * v for v in a)), math.sqrt(sum(v * v for v in b))
    a, b = [v / na for v in a], [v / nb for v in b]
    c = (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
    return motion.unit((*c, 1 + sum(x * y for x, y in zip(a, b))))


def less(a, b):
    return tuple(x - y for x, y in zip(a, b))


class Pack:
    def __init__(self, path=PACK):
        with open(path, "rb") as file:
            d = file.read()
        n = struct.unpack_from("<I", d, 12)[0]
        self.g, self.d = json.loads(d[20:20 + n]), d[28 + n:]
        if self.g.get("extensionsRequired"):
            raise ValueError("packed: %s" % self.g["extensionsRequired"])
        self.nodes, self.parent = self.g["nodes"], {}
        for i, node in enumerate(self.nodes):
            for child in node.get("children", ()):
                self.parent[child] = i
        self.clips = {a["name"]: a for a in self.g["animations"]}

    def numbers(self, index):
        a = self.g["accessors"][index]
        v = self.g["bufferViews"][a["bufferView"]]
        wide, kind = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[a["type"]], {5126: "f", 5122: "h"}[a["componentType"]]
        step, at = v.get("byteStride") or wide * struct.calcsize(kind), v.get("byteOffset", 0) + a.get("byteOffset", 0)
        rows = [struct.unpack_from("<%d%s" % (wide, kind), self.d, at + step * n) for n in range(a["count"])]
        return rows if kind == "f" else [tuple(x / 32767 for x in row) for row in rows]

    def length(self, clip):
        return max(self.numbers(s["input"])[-1][0] for s in self.clips[clip]["samplers"])

    def whole(self, clip=None, t=0.0):
        """{name: (turn, place)} in the game's world: z up, looking along y."""
        local = {i: [n.get("translation", (0, 0, 0)), n.get("rotation", (0, 0, 0, 1))] for i, n in enumerate(self.nodes)}
        if clip:
            a = self.clips[clip]
            for channel in a["channels"]:
                what, sampler = channel["target"], a["samplers"][channel["sampler"]]
                if what["path"] not in ("translation", "rotation"):
                    continue
                keys = motion.Keys(self.numbers(sampler["output"]), [v[0] for v in self.numbers(sampler["input"])])
                local[what["node"]][what["path"] == "rotation"] = keys.at(t, motion.blend if what["path"] == "rotation" else motion.slide)
        done = {}

        def world(i):
            if i not in done:
                p, q = local[i]
                if i in self.parent:
                    pq, pp = world(self.parent[i])
                    p, q = tuple(a + b for a, b in zip(pp, rot(pq, p))), mul(pq, q)
                done[i] = (q, p)
            return done[i]
        out = {}
        for i, n in enumerate(self.nodes):
            (x, y, z, w), p = world(i)
            out[n["name"]] = ((-x, -z, -y, w), (p[0], p[2], p[1]))
        return out


_kept = {}


def skeleton():
    if "body" not in _kept:
        body, whole = motion.Skeleton(os.path.join(COOKED, BODY)), {}
        for name, parent, q, p in body.bones:
            if parent >= 0:
                pq, pp = whole[body.bones[parent][0]]
                q, p = mul(pq, q), tuple(a + b for a, b in zip(pp, rot(pq, p)))
            whole[name] = (q, p)
        _kept["body"] = body, whole
    return _kept["body"]


def zenith(clip, t):
    """A moment of a Zenith City move on the game's body."""
    pack = _kept.setdefault("pack", None) or Pack()
    _kept["pack"] = pack
    rest, now = _kept.setdefault("rest", None) or pack.whole(), pack.whole(clip, t)
    _kept["rest"] = rest
    body, ours = skeleton()
    turned, out = {}, {}
    for name, parent, q, _ in body.bones:
        above = turned[body.bones[parent][0]] if parent >= 0 else (0, 0, 0, 1)
        theirs = MAP.get(name)
        if theirs in now:
            way = ours[name][0]
            if name in TOWARDS:
                to = TOWARDS[name]
                way = mul(between(less(ours[to][1], ours[name][1]), less(rest[MAP[to]][1], rest[theirs][1])), way)
            whole = motion.unit(mul(mul(now[theirs][0], back(rest[theirs][0])), way))
        else:
            whole = mul(above, q)
        turned[name] = whole
        out[name] = (mul(back(above), whole), None)
    root = out["ROOT"][0]
    out["ROOT"] = (root, (0.0, 0.0, 0.0))
    out["HIPS"] = (out["HIPS"][0], rot(back(root), (0, 0, 120.0)))
    return out


def frozen(file, name, frame):
    """A picture of one of the game's animations, with the hips over one spot."""
    if file not in _kept:
        _kept[file] = motion.Set(file)
    pose = _kept[file].motion(name).pose(frame)
    root = pose["ROOT"][0]
    return dict(pose, HIPS=(pose["HIPS"][0], rot(back(root), (0, 0, 120.0))))


def spun(axis, degrees):
    half = math.radians(degrees) / 2
    return (*(v * math.sin(half) for v in axis), math.cos(half))


def alive(pose, t, length, wind=1.0, sway=1.0):
    """The same pose with breath, wind in arms and legs, and a slow sway. Begins and ends alike."""
    s = 2 * math.pi * t / length
    out = dict(pose)

    def more(bone, axis, degrees):
        if bone in out:
            q, p = out[bone]
            out[bone] = (motion.unit(mul(q, spun(axis, degrees))), p)
    more("SPINE2", (0, 0, 1), 1.6 * math.sin(2 * s))
    more("SPINE3", (0, 0, 1), 1.3 * math.sin(2 * s - 0.6))
    more("HEAD", (0, 0, 1), -1.8 * math.sin(2 * s - 0.9) + 0.35 * wind * math.sin(17 * s))
    for k, side in enumerate(("LEFT", "RIGHT")):
        off = 2.1 * k
        more(side + "SHOULDER", (0, 1, 0), 1.3 * math.sin(2 * s + off) + 0.45 * wind * math.sin(13 * s + off))
        more(side + "ELBOW", (0, 0, 1), 1.0 * math.sin(3 * s + off) + 0.5 * wind * math.sin(19 * s + off))
        more(side + "HIP", (0, 0, 1), 2.2 * math.sin(2 * s + off + 1) + 0.4 * wind * math.sin(11 * s + off))
        more(side + "KNEE", (0, 0, 1), 2.6 * math.sin(3 * s + off) + 0.8 * wind * math.sin(15 * s + off))
        more(side + "ANKLE", (0, 0, 1), 3.0 * math.sin(3 * s + off - 0.8))
    root, (q, p) = pose["ROOT"][0], out["HIPS"]
    whole = mul(root, q)
    whole = mul(mul(spun((0, 1, 0), 2.4 * sway * math.sin(s)), spun((1, 0, 0), 1.3 * sway * math.sin(2 * s + 0.7))), whole)
    at = rot(root, p)
    at = (at[0] + 2.2 * sway * math.sin(s - 0.5), at[1], at[2] + 2.6 * sway * math.sin(2 * s) + 0.25 * wind * math.sin(23 * s))
    out["HIPS"] = (mul(back(root), whole), rot(back(root), at))
    return out


CANDIDATES = {
    "1 Fly Slow": lambda t: frozen(BASE, "FLYSLOW01", 14), "2 Fly Boost": lambda t: frozen(BASE, "FLYBOOST01", 0), "3 Fly Boost Angry": lambda t: frozen(r"BASE\DCHRANIMBA145.UPK", "FLYBOOSTANGRY01", 0),
    "4 Swim Fast": lambda t: frozen(r"BASE\DCHRANIMBA141.UPK", "FLYFAST01", 0), "5 Whirlwind": lambda t: frozen(BASE, "FLYWHIRLWINDLOOP01", 0), "6 Fortress Down": lambda t: frozen(r"ICONIC\DCHRANIMICO136.UPK", "FORTRESSFLYDOWN01", 60),
    "7 Ranged Lunge": lambda t: frozen(BASE, "FLYRANGEDLUNGE01", 5), "8 Charge End": lambda t: frozen(r"ICONIC\DCHRANIMICO110.UPK", "FLYCHARGEEND01", 1), "9 Fly Ing Area": lambda t: frozen(r"ICONIC\DCHRANIMICO113.UPK", "FLYINGAOE01", 18),
    "10 Charge Start": lambda t: frozen(r"ICONIC\DCHRANIMICO136.UPK", "ATTACKFLYCHARGESTART01", 26), "11 Fly Back": lambda t: frozen(BASE, "FLYBACK01", 10), "12 Whirlwind Start": lambda t: frozen(BASE, "FLYWHIRLWINDSTART01", 3),
    "Z1 Cruise": lambda t: zenith("FlyCruise", t % 0.4), "Z2 Boost": lambda t: zenith("FlyBoost", t % 0.4), "Z3 Glide": lambda t: zenith("WingGlide", t % 0.4), "Z4 Hover": lambda t: zenith("Hover", t % 1.9),
}


def clip(which, rate):
    if which.startswith("candidate "):
        return [CANDIDATES[which[10:]](n / rate) for n in range(2)]
    import flight_set
    return flight_set.clip(which, rate)
