"""Puts a character from a GLB file onto the bones of one of DCUO's bodies, so that a hero can be it (menu, Custom).

    python tools/custom_hero.py MODEL.glb "Its Name" [CARRIER] [CONTENT-FOLDER]      CARRIER: a body nobody needs, DCHRNPCICOVIL271

The model needs bones with the names Source, Mixamo or Unreal give them. It is bent into the pose DCUO's bodies are kept in, takes over
the lengths of their bones, and its pictures become one. The file goes into the content folder and stands there in the place of the
carrier's: DCUO's own files stay as they are. A model somebody made is not to be passed on with this.
"""
import glob
import io
import json
import math
import os
import re
import struct
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import motion  # noqa: E402
from package import COOKED, Package  # noqa: E402

STORED_COMPRESSED = 0x02000000
# DCUO's bones, and what others call them.
NAMES = {
    "PELVIS": "PELVIS|HIPS", "NECK": "NECK1?|NECK_?01", "HEAD": "HEAD1?",
    "CLAVICLE": "CLAVICLE|SHOULDER", "SHOULDER": "UPPERARM|ARM", "ELBOW": "FOREARM|LOWERARM", "WRIST": "HAND",
    "HIP": "THIGH|UPLEG", "KNEE": "CALF|LEG", "ANKLE": "FOOT", "FOOT": r"TOE0|TOEBASE|BALL",
}
FINGERS = {"THUMB": "FINGER0|HANDTHUMB|THUMB_", "INDEX": "FINGER1|HANDINDEX|INDEX_", "MIDDLE": "FINGER2|HANDMIDDLE|MIDDLE_", "RING": "FINGER3|HANDRING|RING_", "PINKY": "FINGER4|HANDPINKY|PINKY_"}


# ---- the model

class Model:
    """Points, normals, places on the picture, bones and faces of a GLB, in its own space: up is y, and it looks along z."""

    def __init__(self, path):
        with open(path, "rb") as file:
            d = file.read()
        at, js, blob = 12, None, b""
        while at < len(d):
            size, kind = struct.unpack_from("<I4s", d, at)
            part, at = d[at + 8:at + 8 + size], at + 8 + size
            if kind == b"JSON":
                js = json.loads(part)
            elif kind[:3] == b"BIN":
                blob = part
        self.js, self.blob = js, blob
        nodes, parent = js["nodes"], {}
        # Its bones are from tools/rig_model.py, and all knuckles are where they should be.
        self.measured = any(node.get("name") == "Measured" for node in nodes)
        for n, node in enumerate(nodes):
            for child in node.get("children", []):
                parent[child] = n
        skin = js["skins"][0]
        self.bones = [re.sub(r"^.*[:.]", "", nodes[n].get("name", "")).upper().replace("BIP01_", "") for n in skin["joints"]]
        self.parent = [skin["joints"].index(parent[n]) if parent.get(n) in skin["joints"] else -1 for n in skin["joints"]]
        inverse = self.read(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        self.rest = np.linalg.inv(inverse)[:, :3, 3]
        points, normals, places, holds, weights, faces, pictures, base = [], [], [], [], [], [], [], 0
        mesh = next(node for node in nodes if "mesh" in node and "skin" in node)["mesh"]
        for part in js["meshes"][mesh]["primitives"]:
            a = part["attributes"]
            p = self.read(a["POSITION"])
            points.append(p)
            normals.append(self.read(a["NORMAL"]))
            places.append(self.read(a["TEXCOORD_0"]))
            holds.append(self.read(a["JOINTS_0"]).astype(int))
            weights.append(self.read(a["WEIGHTS_0"]))
            index = self.read(part["indices"]).reshape(-1, 3).astype(int)
            faces.append(index + base)
            pictures.append((base, base + len(p), part.get("material", 0)))
            base += len(p)
        self.points, self.normals, self.places, self.holds, self.weights, self.faces = (np.concatenate(some) for some in (points, normals, places, holds, weights, faces))
        self.parts = pictures

    def read(self, number):
        a = self.js["accessors"][number]
        v = self.js["bufferViews"][a["bufferView"]]
        kind = {5120: "i1", 5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[a["componentType"]]
        wide = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[a["type"]]
        size, step = np.dtype(kind).itemsize * wide, v.get("byteStride", 0)
        at = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        if step in (0, size):
            out = np.frombuffer(self.blob, kind, a["count"] * wide, at).reshape(-1, wide)
        else:
            out = np.stack([np.frombuffer(self.blob, kind, wide, at + step * n) for n in range(a["count"])])
        out = out.astype("f8")
        if a.get("normalized"):
            out /= {"i1": 127, "u1": 255, "<i2": 32767, "<u2": 65535}[kind]
        return out if wide > 1 else out[:, 0]

    def picture(self, material):
        """The colours of a material, as an image."""
        about = self.js["materials"][material].get("pbrMetallicRoughness", {})
        tint = about.get("baseColorFactor", [1, 1, 1, 1])
        if "baseColorTexture" in about:
            source = self.js["images"][self.js["textures"][about["baseColorTexture"]["index"]]["source"]]
            v = self.js["bufferViews"][source["bufferView"]]
            image = Image.open(io.BytesIO(self.blob[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]])).convert("RGB")
        else:
            image = Image.new("RGB", (16, 16), "white")
        if tint[:3] != [1, 1, 1]:
            image = Image.fromarray((np.asarray(image, "f4") * np.array(tint[:3], "f4")).clip(0, 255).astype("u1"))
        return image

    def thin(self, material):
        return self.js["materials"][material].get("doubleSided", False)


# ---- one's bones on the other's

def unit(v):
    long = np.linalg.norm(v)
    return v / long if long > 1e-9 else v


def turned(a, b):
    """The smallest turn that brings one way onto another."""
    a, b = unit(a), unit(b)
    axis, c = np.cross(a, b), float(np.dot(a, b))
    if c < -0.9999:
        axis = unit(np.cross(a, [1, 0, 0] if abs(a[0]) < 0.9 else [0, 1, 0]))
        return 2 * np.outer(axis, axis) - np.eye(3)
    k = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
    return np.eye(3) + k + k @ k / (1 + c)


def frame(ahead, aside):
    """Three ways at right angles: along the first, and as near to the second as can be."""
    x = unit(ahead)
    y = unit(aside - x * np.dot(aside, x))
    return np.stack([x, y, np.cross(x, y)], 1)


def matrix(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


# Carriers whose bones get the lengths of the model they carry. The game's animations only turn bones, and how long each one is stands in the
# body itself: a shape that is nothing like any of DCUO's keeps its own arms and shoulders that way.
OWN_LENGTHS = {"DCHRNPCICOVIL164"}


class Body:
    """The carrier: its bones in the pose its mesh is kept in."""

    def __init__(self, path):
        self.file = os.path.basename(path).split(".")[0].upper()
        self.skeleton = motion.Skeleton(path)
        self.package = self.skeleton.package
        self.names = [bone[0] for bone in self.skeleton.bones]
        self.parent = [bone[1] for bone in self.skeleton.bones]
        self.at = self.places()
        self.lengths = None

    def places(self):
        """Where every bone is. How a turn is meant differs between tools: the right way is the one in which the bones lie in the mesh."""
        points, _, holds, _ = self.skeleton.mesh()
        best = None
        for flip in (False, True):
            turns, at = [], []
            for name, parent, q, p in self.skeleton.bones:
                m = matrix(q)
                m = m.T if flip else m
                if parent < 0:
                    turns.append(m)
                    at.append(np.array(p))
                else:
                    turns.append(turns[parent] @ m)
                    at.append(at[parent] + turns[parent] @ np.array(p))
            near, many = 0.0, 0
            for point, hold in list(zip(points, holds))[::7]:
                bone, weight = max(hold, key=lambda one: one[1])
                near += np.linalg.norm(np.array(point) - at[bone])
                many += 1
            if best is None or near / many < best[0]:
                best = (near / many, np.array(at), turns)
        self.turns = best[2]
        return best[1]

    def find(self, name):
        return self.names.index(name) if name in self.names else None

    def take(self, rest, named):
        """Its bones as long as the model's, which is made so large that its legs are as long as they were: then it stands on the ground in
        every move. `rest`: the model's joints in this body's space; `named`: {DCUO's name: the model's joint}."""
        old = self.at.copy()
        mine, its = (lambda name: old[self.names.index(name)]), (lambda name: rest[named[name]])
        long = lambda of, *chain: sum(np.linalg.norm(of(b) - of(a)) for a, b in zip(chain, chain[1:]))  # noqa: E731
        both = lambda of, *chain: 0.5 * sum(long(of, *(side + one for one in chain)) for side in ("LEFT", "RIGHT"))  # noqa: E731
        middle = lambda of, name: 0.5 * (of("LEFT" + name) + of("RIGHT" + name))  # noqa: E731
        size = both(mine, "HIP", "KNEE", "ANKLE") / both(its, "HIP", "KNEE", "ANKLE")
        moved = middle(mine, "HIP") - middle(its, "HIP") * size
        scale, goes = {}, {}
        for a, b in (("SHOULDER", "ELBOW"), ("ELBOW", "WRIST"), ("HIP", "KNEE"), ("KNEE", "ANKLE")):
            share = both(its, a, b) * size / both(mine, a, b)
            scale.update({side + a: share for side in ("LEFT", "RIGHT")})
            print("%s to %s: %.2f as long as the carrier's" % (a.lower(), b.lower(), share))
        trunk = np.linalg.norm(its("NECK") - middle(its, "HIP")) * size / np.linalg.norm(mine("NECK") - middle(mine, "HIP"))
        scale.update({name: trunk for name in ("SPINE1", "SPINE2", "SPINE3")})
        for name in ("NECK", "HEAD") + tuple(side + one for side in ("LEFT", "RIGHT") for one in ("CLAVICLE", "SHOULDER", "HIP")):
            if name in named:
                goes[name] = its(name) * size + moved
        for n, (name, above) in enumerate(zip(self.names, self.parent)):
            if above >= 0:
                self.at[n] = goes[name] if name in goes else self.at[above] + scale.get(self.names[above], 1.0) * (old[n] - old[above])
        self.lengths = [self.turns[above].T @ (self.at[n] - self.at[above]) if above >= 0 else None for n, above in enumerate(self.parent)]


def pairs(model, body):
    """{the model's bone: DCUO's}"""
    out = {}

    def match(ours, words, side):
        found = body.find(ours)
        if found is None:
            return
        for n in sorted(range(len(model.bones)), key=lambda n: depth(model.parent, n)):
            name = plain = model.bones[n]
            if side:
                begins = re.match(r"^(%s|%s_?)(?=[A-Z])" % (side, side[0]), name)
                ends = re.search(r"_%s$" % side[0], name)
                if not begins and not ends:
                    continue
                plain = name[begins.end():] if begins and name.startswith((side, side[0] + "_")) else re.sub(r"_%s$" % side[0], "", name)
            if re.fullmatch(words, plain) and n not in out:
                out[n] = found
                return

    for ours, words in NAMES.items():
        if ours in ("PELVIS", "NECK", "HEAD"):
            match(ours, words, None)
        else:
            for side in ("LEFT", "RIGHT"):
                match(side + ours, words, side)
    for ours, words in FINGERS.items():
        for side in ("LEFT", "RIGHT"):
            for n in (1, 2, 3):
                ends = {"FINGER": "" if n == 1 else str(n - 1)}["FINGER"]
                choice = "|".join((word + ends if word.startswith("FINGER") else word + ("0%d" % n if word.endswith("_") else str(n))) for word in words.split("|"))
                match("%sHAND%s%d" % (side, ours, n), choice, side)
    return out


def fit(model, body):
    """The model's points and normals in the carrier's pose and space, and which of DCUO's bones hold each point."""
    known = pairs(model, body)
    named = {body.names[ours]: n for n, ours in known.items()}
    needed = [side + bone for side in ("LEFT", "RIGHT") for bone in ("SHOULDER", "ELBOW", "WRIST", "HIP", "KNEE", "ANKLE")] + ["PELVIS", "HEAD"]
    missing = [name for name in needed if name not in named]
    if missing:
        raise SystemExit("this model's bones are not known: %s are missing. It has %s" % (", ".join(missing), ", ".join(model.bones)))
    place = lambda name: body.at[body.names.index(name)]  # noqa: E731
    left = unit((place("LEFTHIP") - place("RIGHTHIP")) * [1, 1, 0])
    up = np.array([0.0, 0.0, 1.0])
    ahead = unit((place("LEFTFOOT") - place("LEFTANKLE") + place("RIGHTFOOT") - place("RIGHTANKLE")) * [1, 1, 0])
    ahead = unit(ahead - left * np.dot(ahead, left))
    # Its left is x, up is y, ahead is z.
    space = np.stack([left, up, ahead], 1)
    mirrored = np.linalg.det(space) < 0
    if body.file in OWN_LENGTHS:
        body.take(model.rest @ space.T, named)
    source = lambda name: space @ model.rest[named[name]]  # noqa: E731
    tall = (place("HEAD") - 0.5 * (place("LEFTANKLE") + place("RIGHTANKLE")))[2] / (source("HEAD") - 0.5 * (source("LEFTANKLE") + source("RIGHTANKLE")))[2]
    rest, points, normals = model.rest @ space.T * tall, model.points @ space.T * tall, model.normals @ space.T
    # Which bone each one points to.
    toward = {}
    for side in ("LEFT", "RIGHT"):
        chain = ["SHOULDER", "ELBOW", "WRIST", "HANDMIDDLE1"]
        toward.update({side + a: side + b for a, b in zip(chain, chain[1:])})
        chain = ["HIP", "KNEE", "ANKLE", "FOOT"]
        toward.update({side + a: side + b for a, b in zip(chain, chain[1:])})
        for finger in FINGERS:
            toward.update({"%sHAND%s%d" % (side, finger, n): "%sHAND%s%d" % (side, finger, n + 1) for n in (1, 2)})
    count = len(model.bones)
    turns, stretch, ways = [None] * count, np.ones(count), np.zeros((count, 3))
    order = sorted(range(count), key=lambda n: depth(model.parent, n))
    for n in order:
        above = model.parent[n]
        ours = known.get(n)
        if ours is None:
            turns[n] = turns[above] if above >= 0 else np.eye(3)
            continue
        name = body.names[ours]
        to = toward.get(name)
        while to and to not in named:
            to = toward.get(to)
        if to:
            here, there = rest[named[to]] - rest[n], body.at[body.names.index(to)] - body.at[ours]
            side = name[:4] if name.startswith("LEFT") else "RIGHT"
            thumb, index = side + "HANDTHUMB1", side + "HANDINDEX1"
            # Which way the hand lies: from the wrist to the thumb, or from the last knuckle to the first where all of them are known.
            begins = (side + "HANDPINKY1", index) if model.measured else (side + "WRIST", thumb)
            if name.endswith("WRIST") and thumb in named:
                # The palm has to look the same way too, and the thumb tells it.
                turns[n] = frame(there, place(begins[1]) - place(begins[0])) @ frame(here, rest[named[begins[1]]] - rest[named[begins[0]]]).T
            elif name.endswith("ELBOW") and thumb in named:
                # Half of what the hand is turned the arm is turned before it.
                straight = turned(here, there)
                hand = frame(there, place(begins[1]) - place(begins[0])) @ frame(straight @ here, straight @ (rest[named[begins[1]]] - rest[named[begins[0]]])).T
                turns[n] = part(hand, 0.5) @ straight
            else:
                turns[n] = turned(here, there)
            ways[n], stretch[n] = unit(here), np.clip(np.linalg.norm(there) / max(np.linalg.norm(here), 1e-6), 0.5, 2)
            if "HAND" in name or name.endswith(("WRIST", "PELVIS", "SPINE3")):
                stretch[n] = 1
        else:
            turns[n] = np.eye(3) if name in ("PELVIS", "NECK", "HEAD") or name.endswith("CLAVICLE") else turns[above] if above >= 0 else np.eye(3)
    # The trunk keeps its shape: every height of it is only moved as far as the joints at both of its ends are.
    middle = lambda what, at: 0.5 * (at("LEFT" + what) + at("RIGHT" + what))  # noqa: E731
    mine_at = lambda name: rest[named[name]]  # noqa: E731
    marks = sorted([(middle("HIP", mine_at), middle("HIP", place)), (middle("SHOULDER", mine_at), middle("SHOULDER", place)), (mine_at("HEAD"), place("HEAD"))], key=lambda pair: pair[0][2])

    def shifted(at):
        heights = [a[2] for a, _ in marks]
        return at + np.array([np.interp(at[2], heights, [(b - a)[k] for a, b in marks]) for k in range(3)])

    spines = [name for name in ("SPINE1", "SPINE2", "SPINE3") if name in body.names]
    # Where each of its bones comes to be: on DCUO's, or where the one before it takes it.
    to = np.zeros((count, 3))
    for n in order:
        above = model.parent[n]
        name = body.names[known[n]] if n in known else ""
        if name in ("PELVIS", "NECK", "HEAD") or name.endswith("CLAVICLE") or not name and "SPINE" in model.bones[n]:
            to[n] = shifted(rest[n])
        elif n in known:
            to[n] = body.at[known[n]]
        elif above >= 0:
            to[n] = to[above] + turns[above] @ (rest[n] - rest[above])
        else:
            to[n] = rest[n]
    # A palm of another size: its knuckles go where DCUO's are, and the skin between them and the wrist goes along. Otherwise the fingers would
    # grow out of the middle of it.
    palms = {}
    for side in ("LEFT", "RIGHT"):
        roots = ["%sHAND%s1" % (side, finger) for finger in FINGERS]
        if not model.measured or side + "WRIST" not in named or any(root not in named for root in roots):
            continue
        w = named[side + "WRIST"]
        marks_ = np.array([rest[named[root]] for root in roots])
        # First as a whole, along the hand and across it, then what is left for each knuckle.
        axes = frame(rest[named[roots[2]]] - rest[w], rest[named[roots[1]]] - rest[named[roots[4]]])
        long, wide = (np.linalg.norm(place(a) - (to[w] if b is None else place(b))) / np.linalg.norm(rest[named[a]] - (rest[w] if b is None else rest[named[b]])) for a, b in ((roots[2], None), (roots[1], roots[4])))
        size = axes @ np.diag([long, wide, 0.5 * (1 + min(wide, 1))]) @ axes.T
        goes = np.array([place(root) for root in roots]) - ((marks_ - rest[w]) @ size.T @ turns[w].T + to[w])
        across = unit(rest[named[roots[1]]] - rest[named[roots[4]]]) * 2.6
        palms[w] = size, np.concatenate([marks_, [rest[w], rest[w] + across, rest[w] - across]]), np.concatenate([goes, np.zeros((3, 3))])
        print("%s palm: %.2f as long, %.2f as wide, then %.1f units" % (side.lower(), long, wide, np.linalg.norm(goes, axis=1).mean()))
    # A helper for the muscle of the shoulder hangs on the collarbone but goes with the arm: held by the collarbone it stays up while the arm
    # drops, and the shoulder caves in.
    for side in ("LEFT", "RIGHT"):
        arm, collar = named[side + "SHOULDER"], named.get(side + "CLAVICLE")
        for n, bone in enumerate(model.bones):
            if n not in known and collar is not None and model.parent[n] == collar and "SHOULDER" in bone.upper():
                model.holds[model.holds == n] = arm
                print("%s goes with the arm" % bone)
    moved, bent = np.zeros_like(points), np.zeros_like(normals)
    holds, weights = softer(points, model.faces, model.holds, model.weights / np.maximum(model.weights.sum(1, keepdims=True), 1e-9), [rest[named[side + "SHOULDER"]] for side in ("LEFT", "RIGHT")], count)
    for k in range(4):
        for n in np.unique(holds[:, k]):
            some = (holds[:, k] == n) & (weights[:, k] > 0)
            from_ = points[some] - rest[n]
            along = from_ @ ways[n]
            from_ = from_ + np.outer(along * (stretch[n] - 1), ways[n])
            there = from_ @ turns[n].T + to[n]
            if n in palms:
                size, marks_, goes = palms[n]
                # Only what is past the wrist; the arm before it stays as long as it is.
                past = np.clip(from_ @ ways[n] / 2.0, 0, 1)[:, None]
                near = 1 / (np.linalg.norm(points[some][:, None] - marks_[None], axis=2) ** 2 + 4.0)
                there = there + past * ((from_ @ size.T - from_) @ turns[n].T + (near / near.sum(1, keepdims=True)) @ goes)
            moved[some] += weights[some, k:k + 1] * there
            bent[some] += weights[some, k:k + 1] * (normals[some] @ turns[n].T)
    bent /= np.maximum(np.linalg.norm(bent, axis=1, keepdims=True), 1e-9)
    # Bones DCUO doesn't have hold on to the next one that it has.
    mine = np.zeros(count, int)
    for n in order:
        if n not in known and "SPINE" in model.bones[n]:
            # Every joint of the back goes with the one of DCUO's that is nearest.
            mine[n] = body.names.index(min(spines, key=lambda name: abs(place(name)[2] - to[n][2])))
            continue
        mine[n] = known[n] if n in known else mine[model.parent[n]] if model.parent[n] >= 0 else body.names.index("PELVIS")
    # The soles stand on the ground, as the carrier's do.
    ground = min(p[2] for p in body.skeleton.mesh()[0])
    moved[:, 2] += (ground - moved[:, 2].min()) * np.clip(1 - (moved[:, 2] - moved[:, 2].min()) / 12, 0, 1)
    return moved, bent, mine[holds], weights, mirrored, known


def softer(points, faces, holds, weights, joints, count, wide=10.0, far=25.0):
    """Who holds the skin around the shoulders, spread over some `wide` units. Where an arm's skin ends at once and the chest's begins, a raised arm
    tears out of the body and leaves an edge where the collarbone is."""
    _, one = np.unique(np.round(points, 2), axis=0, return_inverse=True)
    one = one.reshape(-1)
    many = one.max() + 1
    at, all_ = np.zeros((many, 3)), np.zeros((many, count))
    at[one] = points
    for k in range(holds.shape[1]):
        rows = np.zeros((len(points), count))
        rows[np.arange(len(points)), holds[:, k]] = weights[:, k]
        all_[one] = all_[one] * (k > 0) + rows
    near = np.min([np.linalg.norm(at - joint, axis=1) for joint in joints], axis=0)
    some = np.nonzero(near < far + 2 * wide)[0]
    print("shoulders: %d places near them" % len(some))
    if len(some) > 5000:
        # A very fine skin bends well by itself, and this would take a friend's PC many minutes.
        return holds, weights
    place, mix = at[some], np.clip((far - near[some]) / (0.5 * far), 0, 1)
    mix = (mix * mix * (3 - 2 * mix))[:, None]
    # Only over skin that hangs together: how far it is along the edges, not through the gap between arm and ribs.
    which = np.full(many, -1)
    which[some] = np.arange(len(some))
    edges = which[one[faces[:, [0, 1, 1, 2, 2, 0]]].reshape(-1, 2)]
    edges = edges[(edges >= 0).all(1)]
    apart = np.full((len(some), len(some)), np.inf)
    long_ = np.linalg.norm(place[edges[:, 0]] - place[edges[:, 1]], axis=1)
    apart[edges[:, 0], edges[:, 1]] = apart[edges[:, 1], edges[:, 0]] = long_
    np.fill_diagonal(apart, 0)
    reach = 2.2 * wide
    for k in range(len(some)):
        # Only what is near: a way over something farther than `reach` never counts.
        rows = np.nonzero(apart[:, k] < reach)[0]
        if len(rows) > 1:
            here, way = np.ix_(rows, rows), apart[rows, k]
            apart[here] = np.minimum(apart[here], way[:, None] + way)
    share = np.where(apart < reach, np.exp(-2.0 * (np.minimum(apart, reach) / wide) ** 2), 0)
    # Every corner counts for as much skin as there is around it.
    share /= np.maximum(share.sum(0, keepdims=True), 1e-9)
    share /= share.sum(1, keepdims=True)
    all_[some] = all_[some] * (1 - mix) + (share @ all_[some]) * mix
    best = np.argsort(-all_, axis=1)[:, :4]
    got = np.take_along_axis(all_, best, 1)
    got[got < 0.01] = 0
    got /= got.sum(1, keepdims=True)
    print("shoulders: %d of %d places held more softly" % ((mix > 0).sum(), many))
    return best[one], got[one]


def depth(parent, n):
    steps = 0
    while parent[n] >= 0:
        n, steps = parent[n], steps + 1
    return steps


def part(m, share):
    """So much of a turn."""
    c = np.clip((np.trace(m) - 1) / 2, -1, 1)
    angle = math.acos(c)
    if angle < 1e-6:
        return np.eye(3)
    axis = np.array([m[2, 1] - m[1, 2], m[0, 2] - m[2, 0], m[1, 0] - m[0, 1]]) / (2 * math.sin(angle)) if angle < math.pi - 1e-4 else np.array([1.0, 0, 0])
    k = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
    return np.eye(3) + math.sin(angle * share) * k + (1 - math.cos(angle * share)) * k @ k


# ---- its pictures as one

def atlas(model, size=(4096, 2048)):
    """All pictures on one, and how places on each become places there."""
    sheet = Image.new("RGB", size)
    kinds = sorted({material for _, _, material in model.parts}, key=lambda n: -model.picture(n).width * model.picture(n).height)
    spots = {}
    x = y = row = 0
    # The largest first, in columns of half the sheet.
    room = [(0, 0, size[0] // 2, size[1])] if len(kinds) > 1 else [(0, 0, size[0], size[1])]
    if len(kinds) > 1:
        rest = len(kinds) - 1
        high = size[1] // (2 if rest > 1 else 1)
        room.append((size[0] // 2, 0, size[0] // 2, high))
        small = max(rest - 1, 1)
        across = math.ceil(math.sqrt(small))
        for n in range(small):
            room.append((size[0] // 2 + n % across * (size[0] // 2 // across), high + n // across * (high // across), size[0] // 2 // across, high // across))
    for material, (x, y, w, h) in zip(kinds, room):
        image = model.picture(material)
        scale = min(w / image.width, h / image.height)
        wide, high = int(image.width * scale), int(image.height * scale)
        border = 8
        small = image.resize((wide - 2 * border, high - 2 * border), Image.LANCZOS)
        # Its edges go on a bit, so that no neighbour shows from far away.
        around = Image.fromarray(np.pad(np.asarray(small), ((border, border), (border, border), (0, 0)), "edge"))
        sheet.paste(around, (x, y))
        spots[material] = ((x + border) / size[0], (y + border) / size[1], (wide - 2 * border) / size[0], (high - 2 * border) / size[1])
    places = model.places.copy()
    for first, last, material in model.parts:
        u, v, w, h = spots[material]
        places[first:last] = np.clip(places[first:last] - np.floor(places[first:last].min(0)), 0, 1) * [w, h] + [u, v]
    return sheet, places


# ---- DCUO's files

def packed(v, w):
    """A way in four bytes."""
    return tuple(int(x) for x in np.clip(np.round((v + 1) * 127.5), 0, 255)) + (w,)


def tangents(points, places, normals, faces):
    """The way the picture runs over each point, and whether it is mirrored there."""
    a, b, c = (points[faces[:, k]] for k in range(3))
    p, q, r = (places[faces[:, k]] for k in range(3))
    e1, e2, d1, d2 = b - a, c - a, q - p, r - p
    det = d1[:, 0] * d2[:, 1] - d2[:, 0] * d1[:, 1]
    det = np.where(np.abs(det) < 1e-12, 1e-12, det)
    t = (e1 * d2[:, 1:2] - e2 * d1[:, 1:2]) / det[:, None]
    s = (e2 * d1[:, 0:1] - e1 * d2[:, 0:1]) / det[:, None]
    tan, side = np.zeros_like(points), np.zeros_like(points)
    for k in range(3):
        np.add.at(tan, faces[:, k], t)
        np.add.at(side, faces[:, k], s)
    tan -= normals * (tan * normals).sum(1, keepdims=True)
    long = np.linalg.norm(tan, axis=1, keepdims=True)
    tan = np.where(long > 1e-6, tan / np.maximum(long, 1e-9), np.cross(normals, [0.0, 0.0, 1.0]) + [1e-6, 0, 0])
    tan /= np.linalg.norm(tan, axis=1, keepdims=True)
    return tan, (np.cross(normals, tan) * side).sum(1) >= 0


def mesh_bytes(body, points, normals, places, holds, weights, faces):
    """The carrier's body with other points: its bones, sockets and everything about it stay."""
    s = body.skeleton
    d, thing = body.package.data, s.thing
    end = thing.at + thing.size
    number = lambda at: struct.unpack_from("<i", d, at)[0]  # noqa: E731
    at = s.after + 4
    if number(at) != 1:
        raise SystemExit("the carrier has its body more than once")
    at += 4
    first = at
    sections = number(at)
    kind = d[at + 4:at + 15]
    at += 4 + 11 * sections
    size, count = struct.unpack_from("<2i", d, at)
    at += 8 + size * count + 4
    at += 4 + 2 * number(at)
    at += 4 + number(at)
    chunks = number(at)
    at += 4
    for _ in range(chunks):
        at += 16 + 2 * number(at + 12) + 12
    at += 12
    needs = d[at:at + 4 + number(at)]
    at += len(needs) + 16
    sets = d[at:at + 32]
    at += 32
    size, count = struct.unpack_from("<2i", d, at)
    if size != 32:
        raise SystemExit("the carrier keeps its points in another way")
    rest = d[at + 8 + size * count:end]

    used = sorted({int(b) for b, w in zip(holds.ravel(), weights.ravel()) if w > 0})
    place = {bone: n for n, bone in enumerate(used)}
    if len(used) > 75:
        raise SystemExit("too many bones")
    whole = np.round(weights * 255).astype(int)
    order = np.argsort(-whole, 1)
    whole, holds = np.take_along_axis(whole, order, 1), np.take_along_axis(holds, order, 1)
    whole[:, 0] += 255 - whole.sum(1)
    # Those held by one bone alone stand first.
    rigid = whole[:, 0] == 255
    line = np.concatenate([np.nonzero(rigid)[0], np.nonzero(~rigid)[0]])
    back = np.empty(len(line), int)
    back[line] = np.arange(len(line))
    faces = back[faces]
    tan, right = tangents(points, places, normals, np.argsort(line)[faces] if False else line[faces])
    rows = bytearray()
    uv = np.asarray(places, "<f2")
    for n in line:
        bones = [place[int(b)] if w else 0 for b, w in zip(holds[n], whole[n])]
        rows += struct.pack("<4B4B4B4B3f", *packed(tan[n], 127), *packed(normals[n], 255 if right[n] else 0), *bones, *(int(w) for w in whole[n]), *points[n]) + uv[n].tobytes()
    if len(faces) > 65535 or len(points) > 65535:
        raise SystemExit("too many faces or points: %d, %d" % (len(faces), len(points)))
    lod = struct.pack("<i", 1) + struct.pack("<HHiHB", 0, 0, 0, len(faces), kind[10])
    lod += struct.pack("<2i", 2, faces.size) + faces.astype("<u2").tobytes() + struct.pack("<i", 0)
    lod += struct.pack("<i%dH" % len(used), len(used), *used) + struct.pack("<i", 0)
    lod += struct.pack("<i", 1) + struct.pack("<4i%dH" % len(used), 0, 0, 0, len(used), *used) + struct.pack("<3i", int(rigid.sum()), int((~rigid).sum()), 4)
    lod += struct.pack("<3i", 0, len(points), 0) + needs
    # Where the data of this kind would stand: right here.
    bulk = len(lod)
    lod += struct.pack("<4i", 0, 0, 0, 0) + sets + struct.pack("<2i", 32, len(points)) + bytes(rows)
    middle, half = (points.max(0) + points.min(0)) / 2, (points.max(0) - points.min(0)) / 2
    head = bytearray(d[thing.at:first])
    if body.lengths:
        row = (s.after - s.rows) // len(s.bones)
        for n, here in enumerate(body.lengths):
            if here is not None:
                struct.pack_into("<3f", head, s.rows - thing.at + row * n + 28, *here)
    _, bounds = body.package.tagged(thing.at + 4, end)
    # The game gives bodies more room than they need: they move.
    struct.pack_into("<7f", head, bounds - thing.at, *middle, *(half * 2), float(np.linalg.norm(half) * 2))
    return bytes(head) + lod + rest, len(head) + bulk + 12


def picture_bytes(package, thing, image, at_file):
    """A picture with all its smaller ones in the file itself. `at_file`: where in the file it will stand."""
    d, start, end = package.data, thing.at, thing.at + thing.size
    out, at = bytearray(d[start:start + 4]), start + 4
    wide, high = image.size
    many = int(math.log2(max(wide, high))) + 1
    while True:
        index, number = struct.unpack_from("<2i", d, at)
        name = package.name(index, number).upper()
        if name == "NONE":
            out += d[at:at + 8]
            at += 8
            break
        kind = package.name(*struct.unpack_from("<2i", d, at + 8)).upper()
        size = struct.unpack_from("<i", d, at + 16)[0]
        whole = 24 + size + (8 if kind in ("STRUCTPROPERTY", "BYTEPROPERTY") else 4 if kind == "BOOLPROPERTY" else 0)
        value = bytearray(d[at:at + whole])
        at += whole
        if name == "TEXTUREFILECACHENAME":
            continue
        for what, new in (("SIZEX", wide), ("ORIGINALSIZEX", wide), ("SIZEY", high), ("ORIGINALSIZEY", high), ("MIPTAILBASEIDX", many - 1)):
            if name == what:
                struct.pack_into("<i", value, 24, new)
        out += value
    # The picture it was made from: none.
    out += struct.pack("<4i", 0, 0, 0, at_file + len(out) + 16)
    at += 16
    count = struct.unpack_from("<i", d, at)[0]
    at += 4
    for _ in range(count):
        flags, _, size, _ = struct.unpack_from("<4i", d, at)
        at += 16 + (0 if flags & 0x21 else size) + 8
    out += struct.pack("<i", many)
    for n in range(many):
        w, h = max(wide >> n, 1), max(high >> n, 1)
        small = image.resize((w, h), Image.BOX) if n else image
        # The card's packing takes four by four dots at least.
        padded = Image.fromarray(np.pad(np.asarray(small.convert("RGB")), ((0, -h % 4), (0, -w % 4), (0, 0)), "edge"))
        kept = io.BytesIO()
        padded.save(kept, "DDS", pixel_format="DXT1")
        data = kept.getvalue()[128:]
        out += struct.pack("<4i", 0, len(data), len(data), at_file + len(out) + 16) + data + struct.pack("<2i", w, h)
    return bytes(out) + d[at:end]


# Skin and cloth on a body whose material was made for metal: how strong the highlight is, and what it mirrors.
DULL = {"DCHRNPCICOVIL164": {"SPECULAR_INTENSITY": 1.0, "REFELECT INTENSITY": 0.0}, "DCHRNPCICOVIL272": {"SPECULAR_INTENSITY": 1.0, "REFELECT INTENSITY": 0.0}}


def dulled(package, thing, values):
    """A material with other numbers. Nothing in it moves."""
    d, out, start = package.data, bytearray(package.data[thing.at:thing.at + thing.size]), thing.at
    many, at, end = package.values(thing)["ScalarParameterValues"]
    name = None
    while at < end:
        what = package.name(*struct.unpack_from("<2i", d, at)).upper()
        if what == "NONE":
            name, at = None, at + 8
            continue
        kind, size = package.name(*struct.unpack_from("<2i", d, at + 8)).upper(), struct.unpack_from("<i", d, at + 16)[0]
        if what == "PARAMETERNAME":
            name = package.name(*struct.unpack_from("<2i", d, at + 24)).upper()
        elif what == "PARAMETERVALUE" and name in values:
            struct.pack_into("<f", out, at + 24 - start, values[name])
        at += 24 + size + (8 if kind == "STRUCTPROPERTY" else 0)
    return bytes(out)


def rewrite(path, target, changes):
    """A package of the game with other contents for some of its objects: {object: function(where it will stand) -> its bytes}."""
    package = Package(path)
    with open(path, "rb") as file:
        raw = file.read()
    length = struct.unpack_from("<i", raw, 12)[0]
    at = 16 + length
    flags = struct.unpack_from("<I", raw, at)[0]
    _, names_at, exports, exports_at, _, _ = struct.unpack_from("<6i", raw, at + 4)
    guid = at + 4 + 24 + 20
    generations = struct.unpack_from("<i", raw, guid + 16)[0]
    versions = guid + 20 + 12 * generations
    chunks = struct.unpack_from("<i", raw, versions + 12)[0]
    out = bytearray(package.data)
    struct.pack_into("<I", out, at, flags & ~STORED_COMPRESSED)
    # Without its chunks what stood behind them moves up, and nothing takes that room: names are looked for by their place.
    rest = raw[versions + 16 + 16 * chunks:names_at]
    out[versions + 8:names_at] = struct.pack("<2i", 0, 0) + rest + b"\0" * (16 * chunks)
    where, table = exports_at, []
    for _ in range(exports):
        table.append(where)
        where += 68 + 4 * struct.unpack_from("<i", package.data, where + 44)[0]
    for number, thing in enumerate(package.objects):
        make = changes.get(thing.name.upper())
        if make:
            while len(out) % 16:
                out.append(0)
            data = make(thing, len(out))
            struct.pack_into("<2i", out, table[number] + 32, len(data), len(out))
            out += data
    os.makedirs(os.path.dirname(target), exist_ok=True)
    with open(target, "wb") as file:
        file.write(out)


def look(points, normals, places, faces, sheet, path):
    """Pictures of it from two sides, for a look before the game shows it."""
    small = np.asarray(sheet.resize((1024, 512)))
    out = Image.new("RGB", (1500, 900), (70, 74, 84))
    from PIL import ImageDraw
    pen = ImageDraw.Draw(out)
    for n, (right, toward) in enumerate((((1, 0, 0), (0, 1, 0)), ((-1, 0, 0), (0, -1, 0)), ((0, 1, 0), (-1, 0, 0)))):
        right, toward = np.array(right, "f8"), np.array(toward, "f8")
        scale = 820 / (points[:, 2].max() - points[:, 2].min())
        x, y, z = points @ right * scale + 250 + 500 * n, 870 - (points[:, 2] - points[:, 2].min()) * scale, points @ toward
        a, b, c = (faces[:, k] for k in range(3))
        uv = (places[a] + places[b] + places[c]) / 3
        colour = small[(uv[:, 1] * 511).astype(int).clip(0, 511), (uv[:, 0] * 1023).astype(int).clip(0, 1023)]
        light = 0.62 + 0.38 * np.clip((normals[a] @ (-toward * 0.8 + np.array([0.25, 0.1, 0.5]))), 0, 1)
        for f in np.argsort(-(z[a] + z[b] + z[c])):
            pen.polygon([(x[k], y[k]) for k in faces[f]], fill=tuple(int(v * light[f]) for v in colour[f]))
    out.save(path)


def main():
    source, name = sys.argv[1], sys.argv[2]
    carrier = (sys.argv[3] if len(sys.argv) > 3 else "DCHRNPCICOVIL271").upper()
    content = sys.argv[4] if len(sys.argv) > 4 else os.path.join(os.environ["APPDATA"], "dcuo-rebirth", "content")
    path = glob.glob(os.path.join(COOKED, "CHARACTER", "**", carrier + ".UPK"), recursive=True)[0]
    model, body = Model(source), Body(path)
    points, normals, holds, weights, mirrored, known = fit(model, body)
    sheet, places = atlas(model)
    faces = model.faces
    # Whatever is thin is seen from both sides here only if it is there twice.
    thin = np.zeros(len(points), bool)
    for first, last, material in model.parts:
        thin[first:last] = model.thin(material) and re.search("HAIR|CAPE|CLOTH|SKIRT|LASH", model.js["materials"][material].get("name", "").upper()) is not None
    twice = np.nonzero(thin)[0]
    if len(twice):
        there = np.full(len(points), -1)
        there[twice] = len(points) + np.arange(len(twice))
        more = there[faces[thin[faces[:, 0]]]][:, ::-1]
        points, normals, places, holds, weights = (np.concatenate(pair) for pair in ((points, points[twice]), (normals, -normals[twice]), (places, places[twice]), (holds, holds[twice]), (weights, weights[twice])))
        faces = np.concatenate([faces, more])
    # Which way round the game counts the corners of a face: as the carrier's.
    old, _, _, old_faces = body.skeleton.mesh()
    old, some = np.array(old), np.array([f[:3] for f in old_faces])
    rows = np.cross(old[some[:, 1]] - old[some[:, 0]], old[some[:, 2]] - old[some[:, 0]])
    outwards = (rows * (old[some[:, 0]] - np.array([old[:, 0].mean(), old[:, 1].mean(), 0]) * [1, 1, 0]) * [1, 1, 0]).sum() > 0
    mine = (np.cross(points[faces[:, 1]] - points[faces[:, 0]], points[faces[:, 2]] - points[faces[:, 0]]) * normals[faces[:, 0]]).sum() > 0
    if outwards != mine:
        faces = faces[:, ::-1]
    print("%d bones of %d are DCUO's, %d points, %d faces, %.0f units tall%s" % (len(known), len(model.bones), len(points), len(faces), points[:, 2].max() - points[:, 2].min(), ", mirrored" if mirrored else ""))
    look(points, normals, places, faces, sheet, os.environ.get("CUSTOM_LOOK", os.path.join(os.path.dirname(os.path.abspath(source)), "look.png")))

    package = body.package
    textures = {thing.name.upper(): thing for thing in package.objects if thing.kind == "Texture2D"}
    changes = {body.skeleton.thing.name.upper(): lambda thing, at: mesh_at(mesh_bytes(body, points, normals, places, holds, weights, faces), at)}
    for title in textures:
        if re.search(r"_(D|DIFF|DIFFUSE)$", title):
            changes[title] = lambda thing, at: picture_bytes(package, thing, sheet, at)
        elif re.search(r"_(N|NORM|NORMAL)$", title):
            changes[title] = lambda thing, at: picture_bytes(package, thing, Image.new("RGB", (16, 16), (128, 128, 255)), at)
        elif re.search(r"_(FX|S|SPEC)$", title):
            changes[title] = lambda thing, at: picture_bytes(package, thing, Image.new("RGB", (16, 16), (0, 0, 0)), at)
    for thing in package.objects:
        if thing.kind == "MaterialInstanceConstant" and carrier.upper() in DULL:
            changes[thing.name.upper()] = lambda thing, at: dulled(package, thing, DULL[carrier.upper()])
    target = os.path.join(content, "DCGAME", "COOKEDPC", os.path.relpath(path, COOKED))
    rewrite(path, target, changes)
    check(target, points, faces)
    # The menu's list of them.
    listed = os.path.join(content, "CUSTOM.JSON")
    people = json.load(open(listed, encoding="utf-8")) if os.path.exists(listed) else []
    people = [one for one in people if one["carrier"] != carrier] + [{"name": name, "carrier": carrier}]
    with open(listed, "w", encoding="utf-8") as file:
        json.dump(people, file, indent=1)
    print("%s is in %s (%.1f MB)" % (name, target, os.path.getsize(target) / 1e6))


def mesh_at(made, at):
    data, bulk = made
    data = bytearray(data)
    struct.pack_into("<i", data, bulk, at + bulk + 4)
    return bytes(data)


def check(path, points, faces):
    """Reads the file like one of the game's."""
    s = motion.Skeleton(path)
    there, _, holds, got = s.mesh()
    from textures import picture
    pictures = [(thing.name, picture(s.package, thing, 8192).size) for thing in s.package.objects if thing.kind == "Texture2D"]
    assert len(there) == len(points) and len(got) == len(faces) and all(abs(sum(w for _, w in hold) - 1) < 0.01 for hold in holds[::50]), "the file cannot be read back"
    print("read back: %d points, %d faces, pictures %s" % (len(there), len(got), pictures))


if __name__ == "__main__":
    main()
