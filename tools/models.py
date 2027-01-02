"""Houses, cars, rooms and props that others made and share on Sketchfab, made ready for the game (rebirth/crates/ingame/src/models.rs).

    python tools/models.py FOLDER OUT.BIN [names,with,commas]        FOLDER/<from>/m.glb: the downloads, one folder each (models_list.py)

Only for the PC that has the downloads; the others get OUT.BIN with the launcher's extras. Who made what, and under which license, is in
models_list.py and has to stay with the models.

OUT.BIN: "MDL2", how many pictures, how many models. The pictures (size, DDS): colors, and surfaces, which have how rough it is in red, its bumps in alpha and
green, and how much of a metal it is in blue. Each model: name (32 bytes), reach, low and high corner (cm), how many pieces, corners, numbers of corners, triangles,
lamps; the pieces (picture or -1, surface or -1, what, first number, how many, how rough, how much of a metal); the corners (28 bytes: place, which way it looks and how
open it is there, where on the picture, color); the numbers of the corners, three for a triangle; the triangles one bumps into, three places each; the lamps (place, color,
how strong).
"""
import glob
import hashlib
import io
import json
import math
import os
import struct
import subprocess
import sys

import numpy as np
from PIL import Image

KINDS = {5120: "i1", 5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
PARTS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
# Bits of a piece: holes in its picture, glass, only seen from near, its light is painted on already.
HOLES, GLASS, WITHIN, BAKED = 1, 2, 4, 8
LAMPS = 16
CORNER = [("at", "<f4", 3), ("looks", "u1", 4), ("uv", "<f4", 2), ("ink", "u1", 4)]


def turn_of(node):
    if "matrix" in node:
        return np.array(node["matrix"], "f8").reshape(4, 4).T
    x, y, z, w = node.get("rotation", [0, 0, 0, 1])
    out = np.eye(4)
    out[:3, :3] = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                            [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]) * np.array(node.get("scale", [1, 1, 1]))
    out[:3, 3] = node.get("translation", [0, 0, 0])
    return out


class Glb:
    def __init__(self, path):
        data = open(path, "rb").read()
        long = struct.unpack_from("<I", data, 12)[0]
        self.j, self.b = json.loads(data[20:20 + long]), data[28 + long:]

    def read(self, n):
        a = self.j["accessors"][n]
        kind, parts = np.dtype(KINDS[a["componentType"]]), PARTS[a["type"]]
        if "bufferView" not in a:
            return np.zeros((a["count"], parts), "f4")
        v = self.j["bufferViews"][a["bufferView"]]
        at, one = v.get("byteOffset", 0) + a.get("byteOffset", 0), kind.itemsize * parts
        step = v.get("byteStride") or one
        raw = np.frombuffer(self.b, "u1", step * (a["count"] - 1) + one, at)
        out = np.lib.stride_tricks.as_strided(raw, (a["count"], one), (step, 1)).copy().view(kind)
        return out.astype("f4") / np.iinfo(kind).max if a.get("normalized") else out

    def image(self, texture):
        v = self.j["bufferViews"][self.j["images"][self.j["textures"][texture]["source"]]["bufferView"]]
        at = v.get("byteOffset", 0)
        return Image.open(io.BytesIO(self.b[at:at + v["byteLength"]]))

    def material(self, n):
        return self.j["materials"][n] if n >= 0 else {}

    def picture(self, m):
        """Which picture a material shows, as it is used there."""
        return m.get("pbrMetallicRoughness", {}).get("baseColorTexture") or m.get("extensions", {}).get("KHR_materials_pbrSpecularGlossiness", {}).get("diffuseTexture") or m.get("emissiveTexture")

    def pieces(self):
        """[names down to it, material, places, looks, uv, colors, triangles], turned to our ways: x and y on the ground, z up."""
        out, j = [], self.j

        def walk(n, above, called):
            node = j["nodes"][n]
            here, called = above @ turn_of(node), called + "/" + node.get("name", "")
            for one in j["meshes"][node["mesh"]]["primitives"] if "mesh" in node else []:
                has = one["attributes"]
                if one.get("mode", 4) != 4 or "POSITION" not in has:
                    continue
                at = self.read(has["POSITION"]).astype("f8") @ here[:3, :3].T + here[:3, 3]
                faces = (self.read(one["indices"])[:, 0] if "indices" in one else np.arange(len(at))).astype("i8")
                faces = faces[:len(faces) // 3 * 3].reshape(-1, 3)
                if "NORMAL" in has:
                    looks = self.read(has["NORMAL"]).astype("f8") @ np.linalg.pinv(here[:3, :3])
                else:
                    looks = np.zeros_like(at)
                    flat = np.cross(at[faces[:, 1]] - at[faces[:, 0]], at[faces[:, 2]] - at[faces[:, 0]])
                    for k in range(3):
                        np.add.at(looks, faces[:, k], flat)
                looks /= np.maximum(np.linalg.norm(looks, axis=1, keepdims=True), 1e-9)
                used = self.picture(self.material(one.get("material", -1))) or {}
                move = used.get("extensions", {}).get("KHR_texture_transform", {})
                which = "TEXCOORD_%d" % move.get("texCoord", used.get("texCoord", 0))
                uv = self.read(has[which]).astype("f8") if which in has else np.zeros((len(at), 2))
                s, c = math.sin(move.get("rotation", 0)), math.cos(move.get("rotation", 0))
                uv = uv * move.get("scale", [1, 1])
                uv = np.stack([uv[:, 0] * c + uv[:, 1] * s, uv[:, 1] * c - uv[:, 0] * s], 1) + move.get("offset", [0, 0])
                ink = self.read(has["COLOR_0"])[:, :3].astype("f8") if "COLOR_0" in has else np.ones((len(at), 3))
                out.append([called, one.get("material", -1), at[:, [0, 2, 1]], looks[:, [0, 2, 1]], uv, ink, faces])
            for child in node.get("children", []):
                walk(child, here, called)

        for n in j["scenes"][j.get("scene", 0)]["nodes"]:
            walk(n, np.eye(4), "")
        return out


def painted(image, color):
    """The same picture in another color: what was light in it stays light."""
    gray = np.asarray(image.convert("L"), "f4")
    return Image.fromarray(np.clip(gray[..., None] / max(gray.mean(), 1) * np.array(color, "f4"), 0, 255).astype("u1"))


def packed(image, holes, most):
    """A picture as the graphics card likes it, with all its smaller ones."""
    image = image.convert("RGBA" if holes else "RGB")
    size = [max(4, min(most, 2 ** round(math.log2(side)))) for side in image.size]
    one, levels = image.resize(size, Image.LANCZOS), []
    while True:
        file = io.BytesIO()
        one.convert("RGBA").save(file, "DDS", pixel_format="DXT5" if holes else "DXT1")
        levels.append(file.getvalue()[128:])
        if min(one.size) <= 4:
            break
        one = one.resize([side // 2 for side in one.size], Image.BOX)
    head = bytearray(128)
    head[:4] = b"DDS "
    struct.pack_into("<7I", head, 4, 124, 0xa1007, size[1], size[0], len(levels[0]), 0, len(levels))
    struct.pack_into("<2I4s", head, 76, 32, 4, b"DXT5" if holes else b"DXT1")
    return bytes(head) + b"".join(levels)


def side(image, most):
    return [max(4, min(most, 2 ** round(math.log2(side)))) for side in image.size]


def bumps(image, strong):
    """How a surface that only has a picture may feel: what is light in it lies higher."""
    high = np.asarray(image.convert("L"), "f4") / 255
    high = (high + np.roll(high, 1, 0) + np.roll(high, 1, 1) + np.roll(high, (1, 1), (0, 1))) / 4
    x, y = np.roll(high, 1, 1) - np.roll(high, -1, 1), np.roll(high, -1, 0) - np.roll(high, 1, 0)
    n = np.stack([x * strong, y * strong, np.ones_like(x)], 2)
    return n / np.linalg.norm(n, axis=2, keepdims=True)


def surface(glb, m, color, most, rough, metal):
    """Bumps, and how rough and how much of a metal it is: what its maker gave it, or what its picture says."""
    plain, shiny = m.get("pbrMetallicRoughness", {}), m.get("extensions", {}).get("KHR_materials_pbrSpecularGlossiness", {})
    bump, feel, gloss = m.get("normalTexture"), plain.get("metallicRoughnessTexture"), shiny.get("specularGlossinessTexture")
    if color is None and bump is None:
        return None
    size = side(glb.image(bump["index"]) if bump else color, most)
    if bump:
        n = np.asarray(glb.image(bump["index"]).convert("RGB").resize(size, Image.LANCZOS), "f4") / 127.5 - 1
        n[..., :2] *= bump.get("scale", 1.0)
    else:
        n = bumps(color.convert("RGB").resize(size, Image.LANCZOS), 1.6)
    out = np.zeros((size[1], size[0], 4), "f4")
    out[..., 3], out[..., 1] = n[..., 0] * 127.5 + 127.5, n[..., 1] * 127.5 + 127.5
    out[..., 0], out[..., 2] = 255 * rough, 255 * metal
    if feel:
        some = np.asarray(glb.image(feel["index"]).convert("RGB").resize(size, Image.BOX), "f4")
        out[..., 0], out[..., 2] = some[..., 1] * plain.get("roughnessFactor", 1.0), some[..., 2] * plain.get("metallicFactor", 1.0)
    elif gloss:
        some = glb.image(gloss["index"])
        out[..., 0] = 255 - np.asarray(some.convert("RGBA").resize(size, Image.BOX), "f4")[..., 3] * shiny.get("glossinessFactor", 1.0)
    return Image.fromarray(np.clip(out, 0, 255).astype("u1"), "RGBA")


def bricks():
    """A wall of bricks, two meters wide and high: a picture that goes on at its edges."""
    wide, rows, many, dice = 1024, 24, 8, np.random.default_rng(3)
    y, x = np.mgrid[0:wide, 0:wide].astype("f4") / wide
    row = np.floor(y * rows)
    along = (x * many + 0.5 * (row % 2)) % many
    f, g = along % 1, y * rows % 1
    # Four parts mortar to sixty of brick, rounded at the edges.
    edge = np.minimum(np.minimum(f, 1 - f) * wide / many, np.minimum(g, 1 - g) * wide / rows)
    grain = sum(np.kron(dice.random((wide // n, wide // n)), np.ones((n, n))) for n in (1, 2, 8)) / 3
    own = dice.random((rows, many))[row.astype(int), along.astype(int)]
    there = np.clip((edge - 1.8) / 2.2, 0, 1)
    clay = np.stack([150 + 46 * own, 76 + 30 * own, 58 + 22 * own], 2) * (0.82 + 0.34 * grain)[..., None]
    lime = np.array([168.0, 160, 148]) * (0.86 + 0.2 * grain)[..., None]
    high = there * (0.75 + 0.25 * grain) + (1 - there) * 0.35 * grain
    return Image.fromarray(np.clip(clay * there[..., None] + lime * (1 - there[..., None]), 0, 255).astype("u1")), Image.fromarray((high * 255).astype("u1"))


def dressed(folder, how, color, rough=0.9):
    """A surface from elsewhere that goes on a house: its picture and its feel. `color`: what it is painted in."""
    if how == "bricks":
        picture, high = bricks()
        n = bumps(high, 2.2)
        feel = np.stack([np.full(high.size, 228.0), n[..., 1] * 127.5 + 127.5, np.zeros(high.size), n[..., 0] * 127.5 + 127.5], 2)
        return picture if color is None else painted(picture, color), Image.fromarray(np.clip(feel, 0, 255).astype("u1"), "RGBA")
    glb = Glb(os.path.join(folder, how[0], "m.glb"))
    m = next(m for m in glb.j["materials"] if m.get("name") == how[1])
    picture = glb.image(glb.picture(m)["index"]).convert("RGB")
    return picture if color is None else painted(picture, color), surface(glb, m, picture, 1024, rough, 0.0)


def laid(at, size):
    """Where on a picture of `size` cm each corner of these triangles lies, when it is laid on them from straight before."""
    n = np.cross(at[:, 1] - at[:, 0], at[:, 2] - at[:, 0])
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    flat = np.abs(n[:, 2]) > 0.95
    side_ = np.where(flat[:, None], [[1.0, 0, 0]], np.stack([-n[:, 1], n[:, 0], np.zeros(len(n))], 1))
    side_ /= np.maximum(np.linalg.norm(side_, axis=1, keepdims=True), 1e-9)
    up = np.where(flat[:, None], [[0.0, 1, 0]], np.cross(n, side_))
    return np.stack([(at * side_[:, None]).sum(2), -(at * up[:, None]).sum(2)], 2) / size


def lit_by(lamps, tris, high):
    """Where its lamps are: [place, color, how strong]. Where none shines for a long way there is one under the ceiling."""
    out = []
    if len(lamps):
        at, color, area = (np.array(part) for part in zip(*lamps))
        while len(at) and len(out) < LAMPS * 4:
            k = int(area.argmax())
            near = np.linalg.norm(at - at[k], axis=1) < 190
            out.append([(at[near] * area[near, None]).sum(0) / area[near].sum(), color[near].mean(0), area[near].sum()])
            at, color, area = at[~near], color[~near], area[~near]
        usual = np.median([one[2] for one in out])
        out = [[*(one[0] + [0, 0, -18]), *(one[1] / max(one[1].max(), 0.2)), float(np.clip((one[2] / usual) ** 0.5, 0.5, 1.4))] for one in out if one[2] > 0.04 * usual]
    shine = [one[:3] for one in out]
    if high and len(tris):
        low, top = tris.min((0, 1)), tris.max((0, 1))
        a, b, c = tris[:, 0], tris[:, 1], tris[:, 2]
        d = (b[:, 1] - c[:, 1]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 1] - c[:, 1])
        good = np.abs(d) > 1
        a, b, c, d = a[good], b[good], c[good], d[good]
        steps = [np.arange(low[k] + 130, top[k] - 100, max(330, (top[k] - low[k]) / 9)) for k in (0, 1)]
        for x in steps[0]:
            for y in steps[1]:
                u = ((b[:, 1] - c[:, 1]) * (x - c[:, 0]) + (c[:, 0] - b[:, 0]) * (y - c[:, 1])) / d
                v = ((c[:, 1] - a[:, 1]) * (x - c[:, 0]) + (a[:, 0] - c[:, 0]) * (y - c[:, 1])) / d
                on = (u >= 0) & (v >= 0) & (u + v <= 1)
                z = np.unique(np.round(u[on] * a[on, 2] + v[on] * b[on, 2] + (1 - u[on] - v[on]) * c[on, 2]))
                # A floor, two to eight meters of room, and a ceiling.
                for under, over in zip(z[:-1], z[1:]):
                    if 200 < over - under < 800 and all(math.dist((x, y, over), one) > 420 for one in shine):
                        out.append([x, y, over - 30, 1.0, 0.86, 0.68, 0.7 if shine else 1.0])
    if len(out) > LAMPS:
        # Those that are farthest from each other.
        at, some = np.array([one[:3] for one in out]), [0]
        while len(some) < LAMPS:
            some.append(int(np.min([np.linalg.norm(at - at[k], axis=1) for k in some], axis=0).argmax()))
        out = [out[k] for k in some]
    return out


def seen(linear):
    return np.clip(np.asarray(linear, "f8"), 0, 1) ** (1 / 2.2)


BAKE = r'''
import sys, numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
for path in sys.argv[sys.argv.index("--") + 1:]:
    d = np.load(path); far = float(d["far"]); at, looks, faces = d["at"], d["looks"], d["faces"]
    tree = BVHTree.FromPolygons([tuple(p) for p in at.tolist()], [tuple(f) for f in faces.tolist()], epsilon=0.0)
    n = np.arange(14) + .5; up = 1 - n / 14; around = n * 2.399963; flat = np.sqrt(1 - up * up)
    rays = np.stack([flat * np.cos(around), flat * np.sin(around), up], 1)
    out = np.zeros(len(faces), "f4"); mid = at[faces].mean(1); face = looks[faces].mean(1)
    for k in range(len(faces)):
        f = face[k] / max(1e-6, float((face[k] ** 2).sum()) ** .5); p = Vector(mid[k] + f * 3.0); free = every = 0.0
        for r in rays:
            way = r + f * .35; much = float((way * f).sum())
            if much <= 0.02: continue
            every += much
            if tree.ray_cast(p, Vector(way).normalized(), far)[0] is None: free += much
        out[k] = free / every if every else 0
    np.save(path[:-4] + ".open.npy", out)
'''


def built(pieces, kit):
    """A room put together out of a kit: [what it is called there, x, y, degrees, z] in the kit's own lengths; the middle of each piece goes there,
    and its bottom to that z if there is one."""
    out = []
    for name, x, y, way, *z in kit:
        some = [one for one in pieces if name in one[0].split("/")]
        every = np.concatenate([one[2][one[6].reshape(-1)] for one in some])
        middle = np.append((every.min(0) + every.max(0))[:2] / 2, every[:, 2].min() if z else 0)
        s, c = math.sin(math.radians(way)), math.cos(math.radians(way))
        turn = np.array([[c, s, 0], [-s, c, 0], [0, 0, 1]])
        for one in some:
            out.append([one[0], one[1], (one[2] - middle) @ turn + np.array([x, y, z[0] if z else 0]), one[3] @ turn, *one[4:]])
    return out


def prepares(folder, name, how):
    """Its pieces as large as they are, standing on the ground, with the front at +x."""
    glb = Glb(os.path.join(folder, how["from"], "m.glb"))
    keep = how.get("keep", lambda *_: True)
    pieces = [one for one in glb.pieces() if keep(one[0], glb.material(one[1]).get("name", ""), one[2])]
    if "kit" in how:
        pieces = built(pieces, how["kit"])
    way, size = math.radians(how.get("yaw", 0)), how.get("size", 1.0)
    turn = np.array([[math.cos(way), math.sin(way), 0], [-math.sin(way), math.cos(way), 0], [0, 0, 1]])
    if "long" in how:
        # As long as it really is, whatever it was made in.
        size = how["long"] / np.ptp(np.concatenate([one[2] for one in pieces])[:, :2], axis=0).max()
    for one in pieces:
        one[2], one[3] = one[2] * size @ turn, one[3] @ turn
    if "cut" in how:
        # Only what is in that box.
        a, b = np.array(how["cut"][0]), np.array(how["cut"][1])
        for one in pieces:
            middle = one[2][one[6]].mean(1)
            one[6] = one[6][((middle > a) & (middle < b)).all(1)]
    for a, b in how.get("hole", ()):
        # A door that stands open: what is in that box goes.
        every = np.concatenate([one[2][one[6].reshape(-1)] for one in pieces])
        middle = np.append((every.min(0) + every.max(0))[:2] / 2, every[:, 2].min())
        for one in pieces:
            three = one[2][one[6]] - middle
            one[6] = one[6][~((three > np.array(a)) & (three < np.array(b))).all((1, 2))]
    if "back" in how:
        # SketchUp lays a second side right on every wall, mostly in its plain color: of two at one place the better one stays.
        every = np.concatenate([np.sort(np.round(one[2][one[6]], 1).view([("", "f8")] * 3)[..., 0], axis=1).view("f8").reshape(len(one[6]), 9) for one in pieces])
        rank = np.concatenate([np.full(len(one[6]), glb.material(one[1]).get("name", "") in how["back"]) for one in pieces])
        order = np.argsort(rank, kind="stable")
        _, first = np.unique(every[order], axis=0, return_index=True)
        stays = np.zeros(len(every), bool)
        stays[order[first]] = True
        for one, some in zip(pieces, np.split(stays, np.cumsum([len(one[6]) for one in pieces])[:-1])):
            one[6] = one[6][some]
    pieces = [one for one in pieces if len(one[6])]
    used = np.concatenate([one[2][one[6].reshape(-1)] for one in pieces])
    low, top = used.min(0), used.max(0)
    middle = np.array([(low[0] + top[0]) / 2, (low[1] + top[1]) / 2, low[2]]) + np.array(how.get("move", (0, 0, 0)))
    for one in pieces:
        one[2] = one[2] - middle
    if "lid" in how:
        # It was made to be looked into from above: a ceiling over all of it.
        (x, y, _), (u, v, z) = low - middle, top - middle
        z = how.get("high", z)
        glb.j.setdefault("materials", []).append({"name": "lid", "pbrMetallicRoughness": {"baseColorFactor": [*how["lid"], 1]}})
        pieces.append(["/lid", len(glb.j["materials"]) - 1, np.array([[x, y, z], [u, y, z], [u, v, z], [x, v, z]], "f8"), np.tile([0.0, 0, -1], (4, 1)), np.zeros((4, 2)), np.ones((4, 3)), np.array([[0, 2, 1], [0, 3, 2]])])
    if "shut" in how:
        # Nobody looks or falls out of it: a box around all of it, seen from within. With a fourth number it shines, as a window by day.
        (x, y, z), (u, v, w) = low - middle - 3, top - middle + 3
        color, *shines = how["shut"][:3], *how["shut"][3:]
        glb.j.setdefault("materials", []).append({"name": "shut", "pbrMetallicRoughness": {"baseColorFactor": [*color, 1]}, **({"emissiveFactor": list(color)} if shines else {})})
        box = np.array([[x, y, z], [u, y, z], [u, v, z], [x, v, z], [x, y, w], [u, y, w], [u, v, w], [x, v, w]], "f8")
        for side in ((0, 1, 2, 3), (4, 7, 6, 5), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)):
            at = box[list(side)]
            looks = np.cross(at[1] - at[0], at[3] - at[0])
            looks *= np.sign(looks @ (box.mean(0) - at[0])) / np.linalg.norm(looks)
            pieces.append(["/shut", len(glb.j["materials"]) - 1, at, np.tile(looks, (4, 1)), np.zeros((4, 2)), np.ones((4, 3)), np.array([[0, 1, 2], [0, 2, 3]])])
    return glb, pieces


def made(name, how, glb, pieces, sky, folder, shelf):
    """`shelf`: the pictures of all models so far, each once."""
    corners, solid, lamps, done, known = {}, [], [], 0, {}

    def kept(picture, holes, most):
        file = packed(picture, holes, most)
        return shelf.setdefault(hashlib.sha1(file).digest(), (len(shelf), file))[0]

    def takes(key, what, rough, metal, at, looks, free, uv, color, thick, inner):
        one = np.zeros(len(at), CORNER)
        one["at"], one["uv"] = at, uv
        one["looks"][:, :3], one["looks"][:, 3] = np.clip(np.round(looks * 127 + 128), 0, 255), np.round(free * 255)
        # Blue first, as the card reads a color. Last how thick glass is, or whether it is a lamp.
        one["ink"][:, :3], one["ink"][:, 3] = np.round(np.clip(color, 0, 1)[:, ::-1] * 255), thick
        for some, bit in ((one[~inner], 0), (one[inner], WITHIN)):
            if len(some):
                corners.setdefault((*key, what | bit, round(rough, 2), round(metal, 2)), []).append(some)

    for called, material, at, looks, uv, ink, faces in pieces:
        free, done, m = sky[done:done + len(faces)], done + len(faces), glb.material(material)
        if "open" in how:
            # It hangs in a house, and no ray here knows of that.
            free = np.full_like(free, how["open"])
        shiny, plain = m.get("extensions", {}).get("KHR_materials_pbrSpecularGlossiness", {}), m.get("pbrMetallicRoughness", {})
        factor = np.array(plain.get("baseColorFactor", shiny.get("diffuseFactor", [1, 1, 1, 1])), "f8")
        texture, glow = plain.get("baseColorTexture", shiny.get("diffuseTexture")), np.array(m.get("emissiveFactor", [0, 0, 0]), "f8")
        title, painted_on = m.get("name", ""), bool(how.get("baked"))
        glows = title in how.get("lights", ()) or glow.max() > 0.3 and (texture is None or "emissiveTexture" not in m)
        if texture is None and m.get("emissiveTexture"):
            # Its maker painted the light on it.
            texture, factor, glows, painted_on = m["emissiveTexture"], np.append(np.maximum(glow, 0.5), 1.0), False, True
        glass = m.get("alphaMode") == "BLEND" and (factor[3] < 0.9 or texture is None) or any(word in title.lower() for word in how.get("glass", ()))
        holes, picture, feels = m.get("alphaMode") in ("MASK", "BLEND") and not glass, -1, -1
        # How it feels, if nobody says: its name does, or it is as most things are.
        says = title.lower() + called.lower()
        rough = 0.28 if any(word in says for word in ("metal", "chrome", "steel", "mirror", "marble", "ceramic")) else 0.42 if any(word in says for word in ("floor", "tile", "wood", "laminate", "plastic", "paint")) else 0.92 if any(word in says for word in ("carpet", "rug", "fabric", "curtain", "cloth", "sofa", "grass", "leaf", "bed")) else 0.72
        rough = min(rough, plain["roughnessFactor"]) if 0.05 < plain.get("roughnessFactor", 1) < 0.95 else rough
        metal = 0.8 if any(word in says for word in ("metal", "chrome", "steel")) else 0.0
        if texture is not None and not glass:
            key = texture["index"], m.get("normalTexture", {}).get("index"), holes, title if title in how.get("paint", {}) else None
            if key not in known:
                image = glb.image(texture["index"])
                if title in how.get("paint", {}):
                    image = painted(image, how["paint"][title])
                most = how.get("picture", 1024)
                feel = None if glows or painted_on or how.get("flat") else surface(glb, m, image, max(256, most // 2), rough, metal)
                known[key] = kept(image, holes, most), -1 if feel is None else kept(feel, True, max(256, most // 2))
            picture, feels = known[key]
        color = np.broadcast_to(seen(factor[:3]) if texture is not None else seen(np.maximum(glow, factor[:3] * (glow.max() < 0.3))) if glows else seen(factor[:3] * ink), (len(at), 3))
        three, every = faces.reshape(-1), at[faces]
        # How open it is, evened out between the triangles that meet: those of one wall were seen one by one.
        where = np.round(np.concatenate([at[three], looks[three] * 40]).reshape(2, -1, 3).transpose(1, 0, 2).reshape(-1, 6) / 2).astype("i4")
        area = np.linalg.norm(np.cross(every[:, 1] - every[:, 0], every[:, 2] - every[:, 0]), axis=1) / 2
        _, same = np.unique(np.ascontiguousarray(where).view("V24")[:, 0], return_inverse=True)
        weight = np.repeat(area + 0.01, 3)
        smooth = (np.bincount(same, weight * np.repeat(free, 3)) / np.bincount(same, weight))[same]
        inner = np.repeat(free < 0.05, 3) & bool(how.get("house"))
        what = (HOLES if holes else 0) | (GLASS if glass else 0) | (BAKED if painted_on and not glows and not glass else 0)
        thick = round(min(factor[3], 0.5) * 255) if glass else 255 if glows else 0
        rest = np.ones(len(faces), bool)
        for one in how.get("dress", ()):
            if one.get("on", title) != title or glass or glows:
                continue
            some = rest.copy()
            if "when" in one:
                n = np.cross(every[:, 1] - every[:, 0], every[:, 2] - every[:, 0])[:, 2] / np.maximum(2 * area, 1e-9)
                if texture is not None:
                    image = np.asarray(glb.image(texture["index"]).convert("RGB").resize((512, 512), Image.BOX), "f4") / 255
                    middle = (uv[faces].mean(1) % 1 * 511.9).astype(int)
                    shown = image[middle[:, 1], middle[:, 0]]
                else:
                    shown = np.broadcast_to(seen(factor[:3]), (len(faces), 3))
                some &= one["when"](shown, np.abs(n), every.mean(1)[:, 2])
            if not some.any():
                continue
            rest &= ~some
            key = str(one["of"]), str(one.get("color"))
            if key not in known:
                image, feel = dressed(folder, one["of"], one.get("color"))
                known[key] = kept(image, False, 1024), kept(feel, True, 1024)
            pick = np.repeat(some, 3)
            takes(known[key], what, 1.0, 1.0, at[three][pick], looks[three][pick], smooth[pick], laid(every[some], one["size"]).reshape(-1, 2), np.ones((pick.sum(), 3)), 0, inner[pick])
        pick = np.repeat(rest, 3)
        if pick.any():
            takes((picture, feels), what, 1.0 if feels >= 0 else rough, 1.0 if feels >= 0 else metal, at[three][pick], looks[three][pick], smooth[pick], uv[three][pick], color[three][pick], thick, inner[pick])
        if glows and "/shut" not in called:
            lamps += [[middle, tint, size] for middle, tint, size in zip(every.mean(1), color[three[::3]], area) if size > 2]
        if how.get("solid", True) and not any(word.lower() in called.lower() for word in how.get("soft", ())):
            solid.append(every[area > how.get("least", 30)])
    parts, first, every, numbers = [], 0, [], []
    for (picture, feels, what, rough, metal), some in sorted(corners.items(), key=lambda one: (bool(one[0][2] & GLASS), one[0])):
        # Each corner once, and the triangles by number.
        every_, same = np.unique(np.concatenate(some).view("V%d" % np.dtype(CORNER).itemsize), return_inverse=True)
        parts.append(struct.pack("<iiIIIff", picture, feels, what, sum(map(len, numbers)), len(same), rough, metal))
        numbers.append((same.reshape(-1) + first).astype("<u4"))
        first += len(every_)
        every.append(every_.view(CORNER).reshape(-1))
    every, solid, numbers = np.concatenate(every), np.concatenate(solid or [np.zeros((0, 3, 3))]).astype("<f4"), np.concatenate(numbers)
    low, top = every["at"].min(0), every["at"].max(0)
    lamps = lit_by(lamps, solid.astype("f8"), "near" in how or how.get("house"))
    print("%-16s %6d triangles, %6d corners, %2d pieces, %6d solid, %2d lamps, from %s to %s" % (name, len(numbers) // 3, len(every), len(parts), len(solid), len(lamps), low.round().astype(int).tolist(), top.round().astype(int).tolist()), flush=True)
    return b"".join([name.encode().ljust(32, b"\0"), struct.pack("<7f5I", float(np.linalg.norm(every["at"], axis=1).max()), *low, *top, len(parts), len(every), len(numbers), len(solid), len(lamps))]
                    + parts + [every.tobytes(), numbers.tobytes(), solid.tobytes(), np.array(lamps, "<f4").tobytes()])


def main(folder, out, only=None):
    from models_list import LIST
    jobs, ready, shelf = [], [], {}
    for name, how in LIST.items():
        if only and name not in only:
            continue
        if not os.path.exists(os.path.join(folder, how["from"], "m.glb")):
            print("not there:", name)
            continue
        glb, pieces = prepares(folder, name, how)
        count = np.cumsum([0] + [len(one[2]) for one in pieces])
        shape = dict(far=how.get("near", 3000.0), at=np.concatenate([one[2] for one in pieces]), looks=np.concatenate([one[3] for one in pieces]), faces=np.concatenate([one[6] + n for one, n in zip(pieces, count)]))
        # How open it is everywhere takes longest, and is the same as long as its shape is.
        job = os.path.join(folder, "bake-%s-%s" % (name, hashlib.sha1(b"".join(np.ascontiguousarray(one).tobytes() for one in shape.values())).hexdigest()[:12]))
        if not os.path.exists(job + ".open.npy"):
            np.savez(job + ".npz", **shape)
            jobs.append(job + ".npz")
        ready.append((name, how, glb, pieces, job + ".open.npy"))
    if jobs:
        script = os.path.join(folder, "bake_open.py")
        with open(script, "w") as file:
            file.write(BAKE)
        blender = sorted(glob.glob(r"C:\Program Files\Blender Foundation\*\blender.exe"))[-1]
        subprocess.run([blender, "-b", "--factory-startup", "-P", script, "--"] + jobs, check=True, stdout=subprocess.DEVNULL)
        for job in jobs:
            os.remove(job)
    models = [made(name, how, glb, pieces, np.load(sky), folder, shelf) for name, how, glb, pieces, sky in ready]
    pictures = [file for _, file in sorted(shelf.values(), key=lambda one: one[0])]
    with open(out, "wb") as file:
        file.write(b"MDL2" + struct.pack("<2I", len(pictures), len(models)))
        for one in pictures:
            file.write(struct.pack("<I", len(one)) + one)
        for one in models:
            file.write(one)
    print("%.1f MB, %.1f of it %d pictures" % (os.path.getsize(out) / 1e6, sum(map(len, pictures)) / 1e6, len(pictures)))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], set(sys.argv[3].split(",")) if len(sys.argv) > 3 else None)
