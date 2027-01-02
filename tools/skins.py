"""Characters of the game as something a hero can wear (menu F5, NPC Skins): python tools/skins.py OUT-FOLDER    or only the server's list skins.json: python tools/skins.py list

DCUO's clothes are little lists that say which model shows, in which material, and what it hides of the hero. Characters have none. This writes one for each of them, in
a copy of the character's file. It is made on the computer of whoever plays, out of the DCUO that is installed there; nothing of it is passed on. The pattern is
one of the game's own shirts.
"""
import functools
import collections
import concurrent.futures
import glob
import json
import os
import re
import struct
import sys

import numpy as np
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import bare  # noqa: E402
import custom_hero  # noqa: E402
import textures  # noqa: E402
from anim_file import STORED_COMPRESSED, Names, tag  # noqa: E402
from package import COOKED, Package  # noqa: E402

PATTERN = "DSHRTCCSLIMLINE01STK"
NAME = "DCHRREBSKIN"
LISTS = bare.LISTS
BLACK = "DSHIRTTSHIRTMALSTR"
SIZES = ("Full", "Large", "Medium", "Small")
# The places of a hero: what goes there, and what it hides of the hero and of other clothes, and how much of it.
HIDES = {
    5: (("EAST_HAIR", "FULL"), ("EAST_FACE", "FULL")),
    14: (("EAST_UPPER_BODY", "FULL"), ("EAST_EMBLEM", "FULL")),
    10: (("EAST_UPPER_BODY", "MEDIUM"), ("EAST_SHIRT", "MEDIUM")),
    15: (("EAST_LOWER_BODY", "FULL"),),
    12: (("EAST_LOWER_BODY", "MEDIUM"), ("EAST_PANTS", "MEDIUM")),
}
TITLES = {3: "HAIR", 5: "HEAD", 14: "CHEST", 10: "HANDS", 15: "LEGS", 12: "FEET", 8: "MORE", 7: "REST"}
# Where what is made here says it stands in the file, until it has its place: a number that nothing else in it has.
NOWHERE = 0x40000000
# How far down the forearm and the shin a piece goes under gloves and boots of each size, as DCUO's own clothes do.
ENDS = {"Full": 9.0, "Small": 0.57, "Medium": 0.08, "Large": -0.12}


def byte(names, name, sort, value):
    """A value out of a list of words. Its size does not count the list's name."""
    return names.number(name) + names.number("ByteProperty") + struct.pack("<2i", 8, 0) + names.number(sort) + names.number(value)


def item(names, meshes, material, hides, black=0):
    """The list itself: `meshes` for the four sizes, `material` and `black` (over the hero's own head) are numbers of things in the file."""
    out = [tag(names, "Mesh_" + size, "ObjectProperty", struct.pack("<i", mesh)) for size, mesh in zip(SIZES, meshes)]
    if material:
        out.append(tag(names, "Material", "ObjectProperty", struct.pack("<i", material)))
    if hides:
        out.append(tag(names, "OverrideRules", "ArrayProperty", struct.pack("<i", len(hides)) + b"".join(
            byte(names, "SlotToOverride", "EAppearanceSlotType", slot) + byte(names, "OverrideType", "EOverrideRuleType", "EORT_" + much) + names.number("None") for slot, much in hides)))
    if black:
        out.append(tag(names, "OcclusionData", "ArrayProperty", struct.pack("<i", 1) + tag(names, "OcclusionTexture", "ObjectProperty", struct.pack("<i", black)) + byte(names, "SlotToApplyTo", "EAppearanceSlotType", "EAST_SKIN_DATA") + names.number("None")))
    inside = b"".join(out) + names.number("None")
    return names.number("MeshData") + names.number("StructProperty") + struct.pack("<2i", len(inside), 0) + names.number("MeshDataStruct") + inside + names.number("None")


FINGER = re.compile("HAND(INDEX|MIDDLE|PINKY|RING|THUMB)")


@functools.lru_cache(None)
def hero(woman):
    """The bones of a hero, as a plain shirt has them."""
    name = "DSHIRTTSHIRTFEMMON" if woman else "DSHIRTTSHIRTSTK"
    return bare.Somebody(next(path for path in glob.glob(os.path.join(bare.COOKED, "CHARACTER", "**", "DSHIRTTSHIRT*.UPK"), recursive=True) if os.path.basename(path).upper() == name + ".UPK")).bones


class Body(bare.Somebody):
    """A character's body, to be cut."""

    def __init__(self, path):
        super().__init__(path)
        d, thing = self.package.data, self.thing
        number = lambda at: struct.unpack_from("<i", d, at)[0]  # noqa: E731
        at = self.after + 4
        if number(at) != 1:
            raise LookupError("more than one body")
        self.first = at = at + 4
        self.sections = [struct.unpack_from("<HHiHB", d, at + 4 + 11 * n) for n in range(number(at))]
        at += 4 + 11 * number(at)
        size, count = struct.unpack_from("<2i", d, at)
        faces = np.frombuffer(d, "<u2" if size == 2 else "<u4", count, at + 8).astype(int)
        at += 8 + size * count + 4
        at += 4 + 2 * number(at)
        at += 4 + number(at)
        chunks, many = [], number(at)
        at += 4
        for _ in range(many):
            bones = number(at + 12)
            chunks.append((number(at), np.frombuffer(d, "<u2", bones, at + 16).astype(int)))
            at += 16 + 2 * bones + 12
        at += 12
        self.needs = d[at:at + 4 + number(at)]
        at += len(self.needs) + 16
        self.sets = d[at:at + 32]
        at += 32
        size, count = struct.unpack_from("<2i", d, at)
        if size not in (32, 36):
            raise LookupError("points of another kind")
        rows = np.frombuffer(d, "u1", size * count, at + 8).reshape(count, size)
        self.rest = d[at + 8 + size * count:thing.at + thing.size]
        self.size = size
        self.skins = rows[:, :8].copy()
        self.weights = rows[:, 12:16].copy()
        self.holds = rows[:, 8:12].astype(int)
        for n, (base, bones) in enumerate(chunks):
            end = chunks[n + 1][0] if n + 1 < len(chunks) else count
            self.holds[base:end] = bones[np.minimum(self.holds[base:end], len(bones) - 1)]
        self.points = rows[:, 16:28].copy().view("<f4").astype(float)
        self.places = rows[:, 28:].copy().view("<f2" if size == 32 else "<f4").astype(float)
        self.faces = np.concatenate([faces[start:start + 3 * many].reshape(-1, 3) for _, _, start, many, _ in self.sections])
        self.parts = np.concatenate([np.full(many, material) for material, _, _, many, _ in self.sections])
        # How much of each point the head, the arms and the legs hold, and how far along its limb it is.
        words = [bone[0] for bone in self.bones]
        share = lambda what: (np.array([re.search(what, word) is not None for word in words])[self.holds] * self.weights).sum(1) / 255  # noqa: E731
        spots = {name: np.array(spot) for name, spot in self.rest_places().items()}
        self.head, self.arms = share("^(HEAD|MOUTH|BROW|JAW|EYE|HAIR)") > 0.5, share("SHOULDER|ELBOW|WRIST|HAND|HOLD") > 0.5
        self.neck, self.hips = spots["NECK"][2], spots["PELVIS"][2] + 1.5

        def along(start, end, ours):
            out = np.full(count, -9.0)
            for side in ("LEFT", "RIGHT"):
                line = spots[side + end] - spots[side + start]
                its = ours & (share("^" + side) > 0.5)
                out[its] = (self.points[its] - spots[side + start]) @ line / (line @ line)
            return out
        self.head_bytes = bytearray(d[thing.at:self.first])
        self.take_hands()
        self.arm, self.leg = along("ELBOW", "WRIST", self.arms), along("KNEE", "ANKLE", ~self.arms)

    def wholes(self, bones):
        """Turn and place of each bone as the body is kept."""
        out = []
        for _, parent, q, p in bones:
            turn, spot = bare.custom_hero.matrix(np.array(q, float)), np.array(p, float)
            out.append((out[parent][0] @ turn, out[parent][1] + out[parent][0] @ spot) if 0 <= parent < len(out) else (turn, spot))
        return out

    def take_hands(self):
        """A hero moves these hands, and the finger bones of characters lie differently from a hero's: each finger goes to where a hero has it, and gets its bones."""
        its = {name: (q, p) for name, _, q, p in hero(self.is_woman())}
        fingers = [n for n, bone in enumerate(self.bones) if FINGER.search(bone[0]) and bone[0] in its]
        bones = [(name, parent, *its[name]) if n in fingers else (name, parent, q, p) for n, (name, parent, q, p) in enumerate(self.bones)]
        old, new = self.wholes(self.bones), self.wholes(bones)
        turns = {}
        for n in fingers:
            before = turns.get(self.bones[n][1], np.eye(3))
            child = next((k for k in fingers if self.bones[k][1] == n), None)
            if child is None:
                turns[n] = before
                continue
            a, b = before @ (old[child][1] - old[n][1]), new[child][1] - new[n][1]
            a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
            over, dot = np.cross(a, b), float(a @ b)
            cross = np.array([[0, -over[2], over[1]], [over[2], 0, -over[0]], [-over[1], over[0], 0]])
            turns[n] = (np.eye(3) + cross + cross @ cross / max(1 + dot, 1e-3)) @ before
        moved, turned = np.zeros_like(self.points), np.zeros((len(self.points), 3, 3))
        for k in range(4):
            for n in np.unique(self.holds[:, k]):
                ours = (self.holds[:, k] == n) & (self.weights[:, k] > 0)
                share = self.weights[ours, k, None] / 255
                turn = turns.get(n, np.eye(3))
                moved[ours] += share * ((self.points[ours] - old[n][1]) @ turn.T + new[n][1] if n in turns else self.points[ours])
                turned[ours] += share[..., None] * turn
        some = np.isin(self.holds, fingers) & (self.weights > 0)
        some = some.any(1)
        self.points[some] = moved[some] / (self.weights[some].sum(1, keepdims=True) / 255)
        for at in (0, 4):
            way = np.einsum("nij,nj->ni", turned[some], self.skins[some, at:at + 3] / 127.5 - 1)
            way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-6)
            self.skins[some, at:at + 3] = np.clip(np.round((way + 1) * 127.5), 0, 255).astype("u1")
        size = (self.after - self.rows) // len(self.bones)
        for n in fingers:
            struct.pack_into("<7f", self.head_bytes, self.rows - self.thing.at + n * size + 12, *bones[n][2], *bones[n][3])
        self.far = max([0] + [float(np.degrees(np.arccos(np.clip((np.trace(old[n][0].T @ new[n][0]) - 1) / 2, -1, 1)))) for n in fingers])

    def cut(self, faces, *sides):
        """The faces where every one of `sides` (a number for each point) is above 0, cut along the line where it is 0. New points stand behind the old ones."""
        points, places, like = [self.points], [self.places], [np.arange(len(self.points))]
        count, sides = len(self.points), [np.asarray(side, float) for side in sides]
        for k in range(len(sides)):
            side = sides[k]
            over = side[faces] > 0
            kept = [faces[over.all(1)]]
            edges = {}
            some = faces[over.any(1) & ~over.all(1)]
            fresh = []
            whole_points, whole_places, whole_like = np.concatenate(points), np.concatenate(places), np.concatenate(like)

            def between(a, b):
                nonlocal count
                # `a` is inside, `b` is not.
                if (a, b) not in edges:
                    t = side[a] / (side[a] - side[b])
                    points.append((whole_points[a] + (whole_points[b] - whole_points[a]) * t)[None])
                    places.append((whole_places[a] + (whole_places[b] - whole_places[a]) * t)[None])
                    like.append(whole_like[a:a + 1])
                    for n, other in enumerate(sides):
                        grown[n].append(other[a] + (other[b] - other[a]) * t)
                    edges[a, b] = count
                    count += 1
                return edges[a, b]
            grown = [[] for _ in sides]
            for face in some:
                ring = []
                for n in range(3):
                    a, b = int(face[n]), int(face[(n + 1) % 3])
                    if side[a] > 0:
                        ring.append(a)
                    if (side[a] > 0) != (side[b] > 0):
                        ring.append(between(a, b) if side[a] > 0 else between(b, a))
                fresh += [(ring[0], ring[n], ring[n + 1]) for n in range(1, len(ring) - 1)]
            sides = [np.concatenate([one, more]) for one, more in zip(sides, grown)]
            faces = np.concatenate([kept[0], np.array(fresh, int).reshape(-1, 3)])
        return faces, np.concatenate(points), np.concatenate(places), np.concatenate(like)

    def piece(self, which, size="Full"):
        """The faces of a place of the hero."""
        far, end = 99.0, ENDS[size]
        if which == 5:
            return self.cut(self.main, np.where(self.head, far, np.where(self.arms, -far, self.points[:, 2] - self.neck + 3)))
        up = np.where(self.arms, far, self.points[:, 2] - self.hips)
        if which == 14:
            return self.cut(self.main, up, np.where(self.head, -far, np.where(self.arms, far, self.neck + 2 - self.points[:, 2])), end - self.arm)
        if which == 10:
            return self.cut(self.main, np.where(self.arms, self.arm - ENDS["Medium"] + 0.06, -far))
        if which == 15:
            return self.cut(self.main, 1.0 - up, end - self.leg)
        return self.cut(self.main, 1.0 - up, self.leg - ENDS["Medium"] + 0.06)

    def bytes(self, cut, material):
        """A model as the game keeps it, of these faces alone, written as if it stood at `NOWHERE`."""
        faces, points, places, like = cut
        used, back = np.unique(faces, return_inverse=True)
        faces, points, places, like = back.reshape(-1, 3), points[used], places[used], like[used]
        rigid = self.weights[like].max(1) == 255
        line = np.concatenate([np.nonzero(rigid)[0], np.nonzero(~rigid)[0]])
        back = np.empty(len(line), int)
        back[line] = np.arange(len(line))
        faces, points, places, like = back[faces], points[line], places[line], like[line]
        holds, weights = self.holds[like], self.weights[like]
        bones = np.unique(holds[weights > 0])
        if len(bones) > 75 or len(points) > 65535:
            raise LookupError("too many bones or points")
        place = np.zeros(len(self.bones), int)
        place[bones] = np.arange(len(bones))
        rows = np.concatenate([self.skins[like], np.where(weights > 0, place[holds], 0).astype("u1"), weights, points.astype("<f4").view("u1").reshape(-1, 12), places.astype("<f2" if self.size == 32 else "<f4").copy().view("u1").reshape(len(like), -1)], 1)
        many = struct.pack("<%dH" % len(bones), *bones)
        out = struct.pack("<i", 1) + struct.pack("<HHiHB", material, 0, 0, len(faces), self.sections[0][4])
        out += struct.pack("<2i", 2, faces.size) + faces.astype("<u2").tobytes() + struct.pack("<i", 0)
        out += struct.pack("<i", len(bones)) + many + struct.pack("<i", 0)
        out += struct.pack("<5i", 1, 0, 0, 0, len(bones)) + many + struct.pack("<3i", int(rigid.sum()), int((~rigid).sum()), 4)
        out += struct.pack("<3i", 0, len(points), 0) + self.needs
        head = bytes(self.head_bytes)
        out += struct.pack("<4i", 0, 0, 0, NOWHERE + len(head) + len(out) + 16) + self.sets + struct.pack("<2i", self.size, len(points)) + rows.tobytes()
        return head + out + self.rest

    def pieces(self):
        """[(place, [a model for each size], number of its material)]: the five places in the character's main material, and the rest (hair, glass, a coat) for itself."""
        package = self.package
        sizes = collections.Counter(self.parts.tolist())
        main = max(sizes, key=sizes.get)
        out, free = [], [8, 7]
        self.main = self.faces[self.parts == main]
        for which in (5, 14, 10, 15, 12):
            kinds = SIZES if which in (14, 15) else ("Full",)
            made = [self.piece(which, size) for size in kinds]
            if len(made[0][0]) < 12:
                continue
            out.append((which, [self.bytes(one if len(one[0]) else made[0], main) for one in made], self.materials[main], made[0]))
        for other in sorted(set(sizes) - {main}, key=lambda one: -sizes[one]):
            faces = self.faces[self.parts == other]
            which = 3 if self.head[faces].mean() > 0.5 and not any(one[0] == 3 for one in out) else free.pop(0) if free else None
            if which:
                cut = faces, self.points, self.places, np.arange(len(self.points))
                out.append((which, [self.bytes(cut, other)], self.materials[other], cut))
        return out


def lab(rgb):
    """Colours as people tell them apart."""
    light = np.where(rgb > 0.04045, ((rgb + 0.055) / 1.055) ** 2.4, rgb / 12.92)
    xyz = light @ np.array([[0.4124, 0.2126, 0.0193], [0.3576, 0.7152, 0.1192], [0.1805, 0.0722, 0.9505]]) / [0.9505, 1, 1.089]
    f = np.where(xyz > 0.008856, np.cbrt(np.maximum(xyz, 1e-9)), 7.787 * xyz + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


def covered(cut, size):
    """Which dots of its picture a piece shows."""
    out = Image.new("L", size)
    pen = ImageDraw.Draw(out)
    faces, _, places, _ = cut
    for face in places[faces]:
        face = face - np.floor(face.mean(0))
        pen.polygon([(x * size[0], y * size[1]) for x, y in face], fill=255, outline=255)
    return np.asarray(out) > 0


def groups(colours, most):
    """The few colours a picture is made of. What is only darker or lighter is the same one, unless it is black or white."""
    look = lab(colours)
    look[:, 0] *= 0.45
    some = look[np.random.default_rng(7).choice(len(look), min(len(look), 20000), replace=False)]
    middles = [np.median(some, 0)]
    for _ in range(most - 1):
        far = np.min([((some - one) ** 2).sum(1) for one in middles], 0)
        # The next one is far from those there are, and not the only dot like that.
        edge = np.quantile(far, 0.985)
        middles.append(np.median(some[far >= edge], 0))
    middles = np.array(middles)
    for _ in range(14):
        its = ((some[:, None] - middles) ** 2).sum(2).argmin(1)
        middles = np.array([some[its == n].mean(0) if (its == n).any() else middles[n] for n in range(len(middles))])
    # Two that look the same are one.
    kept = []
    for n in np.argsort([-(its == n).sum() for n in range(len(middles))]):
        if (its == n).mean() > 0.004 and all(np.linalg.norm(middles[n] - middles[k]) > 13 for k in kept):
            kept.append(n)
    middles = middles[kept]
    return ((look[:, None] - middles) ** 2).sum(2).argmin(1), middles


def zones(package, pieces):
    """What a material needs to show a character in its own colours: [(picture of its zones, or None)] for each piece, the colours, and which three each piece has.
    As in DCUO's clothes: red is the first colour, green the second, blue the third, and how bright it is shades it."""
    out, palette, uses, seen = [], [], [], {}
    for which, _, material, cut in pieces:
        thing = package.refer(material)
        told = bare.pictures(package, thing)[0]
        colours = told.get("DIFBASETEX") or told.get("DIFFUSETEX")
        if getattr(colours, "kind", "") != "Texture2D":
            out.append(None)
            uses.append(None)
            continue
        if colours.name not in seen:
            size = 512 if material == pieces[0][2] else 256
            picture = np.asarray(textures.picture(package, colours, 1024).convert("RGB").resize((size, size), Image.BOX)) / 255
            there = np.zeros(picture.shape[:2], bool)
            for other in pieces:
                if other[2] == material:
                    there |= covered(other[3], (size, size))
            its, middles = groups(picture[there], 6 if size == 512 else 2)
            first = len(palette)
            for n in range(len(middles)):
                mean = picture[there][its == n].mean(0)
                palette.append([int(round(v)) for v in np.clip(mean / 0.80, 0, 1) * 255])
            seen[colours.name] = picture, middles, first
        picture, middles, first = seen[colours.name]
        high, wide = picture.shape[:2]
        mine = covered(cut, (wide, high))
        look = lab(picture) * [0.45, 1, 1]
        far = ((look[:, :, None] - middles) ** 2).sum(3)
        share = np.bincount(far[mine].argmin(1), minlength=len(middles))
        three = np.argsort(-share)[:3]
        three = three[share[three] > 0]
        which_one = far[:, :, three].argmin(2)
        grey = picture @ [0.299, 0.587, 0.114]
        shade = np.zeros_like(picture)
        for n, k in enumerate(three):
            here = which_one == n
            usual = max(float(np.median(grey[here & mine])) if (here & mine).any() else 0.5, 0.03)
            shade[..., n][here] = np.clip(0.80 * (grey[here] + 0.03) / (usual + 0.03), 0.12, 1)
        out.append(Image.fromarray((shade * 255).astype("u1")))
        uses.append([first + int(k) for k in three] + [first + int(three[0])] * (3 - len(three)))
    return out, palette, uses


def painted(names, image):
    """A picture of our own, as the game keeps one."""
    package = Package(find(BLACK))
    thing = next(one for one in package.objects if one.name.upper().endswith("GEARMASK_TEX"))
    data = custom_hero.picture_bytes(package, thing, image, NOWHERE)
    data = data[0] if isinstance(data, tuple) else data
    out, at = bytearray(data[:4]), 4
    word = lambda at: names.number(package.names[struct.unpack_from("<i", data, at)[0]])[:4] + data[at + 4:at + 8]  # noqa: E731
    while True:
        name = package.name(*struct.unpack_from("<2i", data, at)).upper()
        out += word(at)
        at += 8
        if name == "NONE":
            break
        kind, size = package.name(*struct.unpack_from("<2i", data, at)).upper(), struct.unpack_from("<i", data, at + 8)[0]
        out += word(at) + data[at + 8:at + 16]
        at += 16
        if kind == "BYTEPROPERTY":
            out += word(at) + word(at + 8)
            at += 16
        elif kind == "NAMEPROPERTY":
            out += word(at)
            at += 8
        elif kind == "BOOLPROPERTY":
            out += data[at:at + 4]
            at += 4
        elif kind in ("INTPROPERTY", "FLOATPROPERTY"):
            out += data[at:at + size]
            at += size
        else:
            raise ValueError(kind)
    assert len(out) == at
    return bytes(out) + data[at:]


def zoned(names, package, thing, more):
    """A character's material that says to others where its zones are. The character's own look does not know those words, and stays as it is."""
    d = package.data
    at, end = thing.at + 4, thing.at + thing.size
    while True:
        name = package.name(*struct.unpack_from("<2i", d, at)).upper()
        if name == "NONE":
            raise LookupError("a material without pictures")
        kind, size = package.name(*struct.unpack_from("<2i", d, at + 8)).upper(), struct.unpack_from("<i", d, at + 16)[0]
        if name == "TEXTUREPARAMETERVALUES":
            break
        at += 24 + size + (8 if kind in ("STRUCTPROPERTY", "BYTEPROPERTY") else 4 if kind == "BOOLPROPERTY" else 0)
    extra = b"".join(tag(names, "ParameterName", "NameProperty", names.number(word)) + tag(names, "ParameterValue", "ObjectProperty", struct.pack("<i", number)) + names.number("None") for word, number in more)
    many = struct.unpack_from("<i", d, at + 24)[0]
    return d[thing.at:at + 16] + struct.pack("<i", size + len(extra)) + d[at + 20:at + 24] + struct.pack("<i", many + len(more)) + d[at + 28:at + 24 + size] + extra + d[at + 24 + size:end]


def pattern():
    """How an item stands in a file's list of things, and what its contents begin with."""
    source = find(PATTERN)
    package = Package(source)
    with open(source, "rb") as file:
        raw = file.read()
    where = struct.unpack_from("<6i", raw, 16 + struct.unpack_from("<i", raw, 12)[0] + 4)[3]
    for thing in package.objects:
        size = 68 + 4 * struct.unpack_from("<i", raw, where + 44)[0]
        if thing.kind == "DCAppearanceItemDefinition":
            return raw[where:where + size], package.data[thing.at:thing.at + 4]
        where += size


def write(body, source, path, pieces):
    """A copy of a character's file with its pieces in it, and an item for each."""
    package = body.package
    d = package.data
    with open(source, "rb") as file:
        raw = file.read()
    length = struct.unpack_from("<i", raw, 12)[0]
    at = 16 + length
    flags = struct.unpack_from("<I", raw, at)[0]
    count, names_at, exports, exports_at, imports, imports_at = struct.unpack_from("<6i", raw, at + 4)
    guid_at = at + 4 + 24 + 20
    versions_at = guid_at + 20 + 12 * struct.unpack_from("<i", raw, guid_at + 16)[0]
    versions, chunks = raw[versions_at:versions_at + 8], struct.unpack_from("<i", raw, versions_at + 12)[0]
    rest = raw[versions_at + 16 + 16 * chunks:names_at]
    names = Names(package, raw, names_at, count)
    table, where = [], exports_at
    for _ in range(exports):
        size = 68 + 4 * struct.unpack_from("<i", d, where + 44)[0]
        table.append(bytearray(d[where:where + size]))
        where += size
    block, known = d[imports_at:imports_at + 28 * imports], [one[0].upper() for one in package.imports]

    def abroad(what, kind, outer):
        nonlocal block
        if what.upper() not in known:
            block += names.number("CORE") + names.number(kind) + struct.pack("<i", outer) + names.number(what)
            known.append(what.upper())
        return -known.index(what.upper()) - 1

    sort = abroad("DCAppearanceItemDefinition", "Class", abroad("DCGAME", "Package", 0))
    entry, first = pattern()
    numbers = {one.name.upper(): n + 1 for n, one in enumerate(package.objects)}
    bodies = []
    for one in package.objects:
        # Only pictures and bodies say where they are, and never among their values.
        where = package.tagged(one.at + 4, one.at + one.size)[1] - one.at if one.kind in ("Texture2D", "SkeletalMesh") else None
        bodies.append((d[one.at:one.at + one.size], one.at, where))

    def add(like, kind, title, data):
        """One more thing in the file; its number."""
        row = bytearray(like)
        struct.pack_into("<3i", row, 0, kind, 0, 0)
        row[12:20] = names.number(title)
        table.append(row)
        bodies.append((data, NOWHERE, 0))
        return len(table)

    picture = add(entry, abroad("Texture2D", "Class", abroad("ENGINE", "Package", 0)), "NOTHING", painted(names, Image.new("RGB", (64, 64))))
    shape, titles = package.objects.index(body.thing), []
    image_row, image_kind = entry, abroad("Texture2D", "Class", abroad("ENGINE", "Package", 0))
    zone_pictures, palette, uses = zones(package, pieces)
    for (which, models, material, _), zone in zip(pieces, zone_pictures):
        title = TITLES[which]
        sizes = [add(table[shape], struct.unpack_from("<i", table[shape])[0], "%s_%s" % (title, size.upper()), model) for size, model in zip(SIZES, models)]
        thing = package.refer(material)
        if zone is not None and material > 0:
            shown = add(image_row, image_kind, title + "_ZONES", painted(names, zone if which in (5, 14) else zone.resize((256, 256), Image.BOX)))
            more = [("GEAR_MASK_TEX", shown)]
            folds = bare.pictures(package, thing)[0].get("NORMALTEX")
            if getattr(folds, "kind", "") == "Texture2D":
                more.append(("GEAR_NORMAL_TEX", numbers[folds.name.upper()]))
            material = add(table[material - 1], struct.unpack_from("<i", table[material - 1])[0], title + "_MAT", zoned(names, package, thing, more))
        add(entry, sort, title, first + item(names, (sizes * 4)[:4], material, [rule for rule in HIDES.get(which, ()) if not (rule[0] == "EAST_HAIR" and any(one[0] == 3 for one in pieces))], picture if which == 5 else 0))
        titles.append(title)
    block_names = b"".join(names.list)
    begin = 16 + length + 4 + 24 + 20 + 16 + 4 + 12 + 8 + 8 + len(rest)
    imports_new = begin + len(block_names)
    exports_new = imports_new + len(block)
    head = exports_new + sum(map(len, table))
    made, here = bytearray(), head
    for row, (data, start, after) in zip(table, bodies):
        while here % 16:
            made.append(0)
            here += 1
        # Pictures and points say where in the file they are: right behind that word.
        if after is not None:
            data = moved(data, start, here, after)
        struct.pack_into("<2i", row, 32, len(data), here)
        made += data
        here += len(data)
    out = bytearray(raw[:8]) + struct.pack("<I", head) + raw[12:16 + length] + struct.pack("<I", flags & ~STORED_COMPRESSED)
    out += struct.pack("<6i", len(names.list), begin, len(table), exports_new, len(known), imports_new) + struct.pack("<5i", head, head, 0, 0, 0)
    out += raw[guid_at:guid_at + 16] + struct.pack("<4i", 1, len(table), len(names.list), 0) + versions + struct.pack("<2i", 0, 0) + rest
    assert len(out) == begin
    out += block_names + block + b"".join(table) + made
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as file:
        file.write(out)
    back = Package(path)
    assert [one.name for one in back.objects[:exports]] == [one.name for one in package.objects] and all("MeshData" in back.values(one) for one in back.objects if one.name in titles)
    return palette, uses, zone_pictures


def moved(data, old, new, after=0):
    """The same contents at another place in the file: (how kept, how much, how much, where) is set anew where it points right behind itself."""
    words = np.frombuffer(data + b"\0" * 4, "u1")
    out = bytearray(data)
    for shift in range(4):
        ints = np.frombuffer(words[shift:shift + (len(data) - shift) // 4 * 4].tobytes(), "<i4")
        for n in np.nonzero(ints == old + shift + 4 * np.arange(len(ints)) + 4)[0]:
            spot = shift + 4 * int(n)
            if spot >= after + 12 and struct.unpack_from("<I", data, spot - 12)[0] < 0x200:
                struct.pack_into("<i", out, spot, new + spot + 4)
    return bytes(out)


def find(name):
    return glob.glob(os.path.join(COOKED, "CHARACTER", "**", name + ".UPK"), recursive=True)[0]


def cape(number):
    """The character's cape: DCUO has an item for it, and what colour it is."""
    with open(os.path.join(LISTS, "capes.json"), encoding="utf-8") as file:
        name = next((one[0] for one in json.load(file).get(str(number), []) if not one[1]), None)
    if name is None:
        return None, None
    try:
        source = glob.glob(os.path.join(COOKED, "**", name.split(".")[0] + ".UPK"), recursive=True)[0]
        package = Package(source)
        package.refer = lambda n: package.objects[n - 1] if n > 0 else bare.Elsewhere(package.imports[-n - 1][0]) if n < 0 else None
        thing = next(one for one in package.objects if one.name.upper() == name.split(".")[1].upper())
        inside = next(iter(package.values(thing).values()))[1]
        at = package.data.index(inside, thing.at)
        material = package.tagged(at, at + len(inside))[0]["Material"]
        told = bare.pictures(package, material)[0]
        picture = np.asarray(textures.picture(package, told.get("DIFBASETEX") or told["DIFFUSETEX"], 256).convert("RGB")).reshape(-1, 3) / 255
        return name, [int(v) for v in np.clip(np.median(picture[picture.sum(1) > 0.06], 0) / 0.8, 0, 1) * 255]
    except (LookupError, StopIteration, ValueError, AttributeError, TypeError, OSError):
        return name, None


def make(job):
    """One character: its file, and its line for the server's list."""
    number, code, name, path, out, listed = job
    try:
        body = Body(path)
        pieces = body.pieces()
        if sum(one[0] in (14, 15) for one in pieces) < 2:
            return number, name, "no chest or legs", None
        palette = uses = None
        if out:
            write(body, path, os.path.join(out, "DCGAME", "COOKEDPC", "CHARACTER", "REBIRTH", NAME + code + ".UPK"), pieces)
        if listed:
            _, palette, uses = zones(body.package, pieces)
            worn = [[one[0], "%s%s.%s" % (NAME, code, TITLES[one[0]]), use or []] for one, use in zip(pieces, uses)]
            title, colour = cape(number)
            if title:
                if colour:
                    palette.append(colour)
                worn.append([16, title, [len(palette) - 1] * 3 if colour else []])
            return number, name, "", [number, name, int(body.is_woman()), worn, palette]
        return number, name, "", None
    except Exception as why:
        return number, name, "%s: %s" % (type(why).__name__, why), None


def main():
    out, only = sys.argv[1] if sys.argv[1] != "list" else "", sys.argv[2:]
    there, jobs, kept = bare.files(), {}, os.path.join(LISTS, "skins.json")
    if out:
        with open(kept, encoding="utf-8") as file:
            who = [(one[0], one[3][0][1].split(".")[0][len(NAME):], one[1]) for one in json.load(file)]
    else:
        who = [(number, model.split(".")[0].upper()[7:], name) for number, model, name, known in bare.who(True) if known]
    for number, code, name in who:
        if "DCHRNPC" + code in there and (not only or code in only):
            jobs.setdefault(code, (number, code, name, there["DCHRNPC" + code], out, not out))
    for cache in ("NPC", "Character", "CHARACTERSPECULAR"):
        textures.index(cache)
    lines, wrong = [], 0
    with concurrent.futures.ProcessPoolExecutor(3) as pool:
        for number, name, said, line in (map if os.environ.get("REBIRTH_ALONE") else pool.map)(make, jobs.values()):
            if said:
                wrong += 1
                print(name, "-", said)
            if line:
                lines.append(line)
    print(len(jobs) - wrong, "characters to wear")
    if not out:
        with open(kept, "w", encoding="utf-8", newline="\n") as file:
            file.write("[\n" + ",\n".join(json.dumps(line, ensure_ascii=False) for line in sorted(lines, key=lambda line: (line[1].lower(), line[0]))) + "\n]\n")
    elif wrong:
        sys.exit(1)


if __name__ == "__main__":
    main()
