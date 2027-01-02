"""Reads the movement itself out of the game's animations (Unreal Engine 3): where every bone is, picture by picture.

What an animation holds: for each bone of its set a row of turns, and for a few bones a row of places. Everything else
about where a bone sits comes from the skeleton of a body. Used by tools/preview.py (Blender) and tools/rebirth_anims.py.
"""
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import COOKED, Package  # noqa: E402

ANIMATIONS = os.path.join(COOKED, "CHARACTER", "ANIMATION2")
NONE, FLOATS, FIXED48, INTERVAL32, FIXED32, FLOAT32 = "ACF_NONE", "ACF_FLOAT96NOW", "ACF_FIXED48NOW", "ACF_INTERVALFIXED32NOW", "ACF_FIXED32NOW", "ACF_FLOAT32NOW"


def whole(x, y, z):
    return (x, y, z, math.sqrt(max(0.0, 1 - x * x - y * y - z * z)))


def unit(q):
    n = math.sqrt(sum(v * v for v in q)) or 1
    return tuple(v / n for v in q)


def turn(kind, data, at, low, wide):
    if kind == NONE:
        return unit(struct.unpack_from("<4f", data, at))
    if kind == FLOATS:
        return whole(*struct.unpack_from("<3f", data, at))
    if kind == FIXED48:
        return whole(*((v - 32767) / 32767 for v in struct.unpack_from("<3H", data, at)))
    v = struct.unpack_from("<I", data, at)[0]
    x, y, z = v >> 21, (v >> 10) & 0x7FF, v & 0x3FF
    if kind == INTERVAL32:
        return whole((x / 1023 - 1) * wide[0] + low[0], (y / 1023 - 1) * wide[1] + low[1], (z / 511 - 1) * wide[2] + low[2])
    if kind == FIXED32:
        return whole(x / 1023 - 1, y / 1023 - 1, z / 511 - 1)
    raise ValueError("turns kept as " + kind)


SIZES = {NONE: 16, FLOATS: 12, FIXED48: 6, INTERVAL32: 4, FIXED32: 4, FLOAT32: 4}


def blend(a, b, t):
    """From one turn to the next, the short way."""
    if sum(x * y for x, y in zip(a, b)) < 0:
        b = tuple(-x for x in b)
    return unit(tuple(x + (y - x) * t for x, y in zip(a, b)))


class Keys:
    """A row of values and the picture each belongs to."""

    def __init__(self, values, frames):
        self.values, self.frames = values, frames

    def at(self, frame, mix):
        values, frames = self.values, self.frames
        if len(values) == 1 or frame <= frames[0]:
            return values[0]
        if frame >= frames[-1]:
            return values[-1]
        n = next(i for i, f in enumerate(frames) if f > frame)
        return mix(values[n - 1], values[n], (frame - frames[n - 1]) / (frames[n] - frames[n - 1]))


def slide(a, b, t):
    return tuple(x + (y - x) * t for x, y in zip(a, b))


class Motion:
    """One animation: a row of turns and of places for each bone of its set."""

    def __init__(self, package, thing, bones, places):
        values, end = package.tagged(thing.at + 4, thing.at + thing.size)
        d = package.data
        self.name, self.length = str(values.get("SequenceName", "")), values.get("SequenceLength", 0.0)
        self.frames, self.values, self.bones, self.places = values.get("NumFrames", 1), values, bones, places
        raw = struct.unpack_from("<i", d, end)[0]
        if raw:
            raise ValueError("%s has raw keys" % self.name)
        size = struct.unpack_from("<i", d, end + 4)[0]
        base = end + 8
        self.stream = d[base:base + size]
        count, at, _ = values["CompressedTrackOffsets"]
        offsets = struct.unpack_from("<%di" % count, d, at)
        kind, move = values.get("RotationCompressionFormat", NONE), values.get("TranslationCompressionFormat", NONE)
        timed = values.get("KeyEncodingFormat", "AKF_CONSTANTKEYLERP") == "AKF_VARIABLEKEYLERP"
        self.turns, self.moves = [], []
        for bone in range(len(bones)):
            to, tn, ro, rn = offsets[4 * bone:4 * bone + 4]
            self.moves.append(self.row(move if tn > 1 else NONE, to, tn, timed, False))
            self.turns.append(self.row(kind if rn > 1 else FLOATS, ro, rn, timed, True))

    def row(self, kind, at, count, timed, turns):
        if count <= 0:
            return Keys([(0.0, 0.0, 0.0, 1.0) if turns else (0.0, 0.0, 0.0)], [0])
        d, low, wide, out = self.stream, None, None, []
        if turns:
            # This game keeps a range in front of every row, and only the smaller kind is counted from it.
            if count > 1:
                low, wide = struct.unpack_from("<3f", d, at), struct.unpack_from("<3f", d, at + 12)
                at += 24
            for n in range(count):
                out.append(turn(kind, d, at + n * SIZES[kind], low, wide))
            at += count * SIZES[kind]
        else:
            if kind != NONE:
                raise ValueError("places kept as " + kind)
            out = [struct.unpack_from("<3f", d, at + 12 * n) for n in range(count)]
            at += 12 * count
        last = max(self.frames - 1, 1)
        if timed and count > 1:
            at = (at + 3) & ~3
            frames = list(struct.unpack_from("<%d%s" % (count, "B" if self.frames <= 255 else "H"), d, at))
        else:
            frames = [n * last / max(count - 1, 1) for n in range(count)]
        return Keys(out, frames)

    def pose(self, frame):
        """{bone: (turn, place or None)}"""
        # All but the first bone are kept the other way round than in a skeleton.
        way = lambda n, q: q if n == 0 else (-q[0], -q[1], -q[2], q[3])  # noqa: E731
        return {bone: (way(n, self.turns[n].at(frame, blend)), self.moves[n].at(frame, slide) if bone in self.places else None) for n, bone in enumerate(self.bones)}


class Set:
    """The set of animations in a file."""

    def __init__(self, path, name=None):
        self.package = Package(path if os.path.isabs(path) else os.path.join(ANIMATIONS, path))
        self.thing = next(t for t in self.package.objects if t.kind == "AnimSet" and (name is None or t.name.upper() == name.upper()))
        self.values = self.package.values(self.thing)
        self.bones = self.names("TrackBoneNames")
        # Most sets only turn the bones; the places of these few count as well. Some sets move every bone.
        self.places = set(self.names("UseTranslationBoneNames")) if self.values.get("bAnimRotationOnly", True) else set(self.bones)
        self.sequences = {}
        for t in self.package.objects:
            if t.kind == "AnimSequence" and self.package.refer(t.outer) is self.thing:
                self.sequences.setdefault(str(self.package.values(t).get("SequenceName", "")).upper(), t)

    def names(self, what):
        count, at, _ = self.values[what]
        return [self.package.name(*struct.unpack_from("<2i", self.package.data, at + 8 * n)).upper() for n in range(count)]

    def motion(self, name):
        return Motion(self.package, self.sequences[name.upper()], self.bones, self.places)


class Skeleton:
    """The bones of a body: name, parent, turn and place next to the parent."""

    def __init__(self, path, called=None):
        self.package = package = Package(path)
        thing = max((t for t in package.objects if t.kind == "SkeletalMesh" and called in (None, t.name)), key=lambda t: t.size)
        self.thing = thing
        d, (_, at) = package.data, package.tagged(thing.at + 4, thing.at + thing.size)
        self.bounds = struct.unpack_from("<7f", d, at)
        at += 28
        materials = struct.unpack_from("<i", d, at)[0]
        self.materials = struct.unpack_from("<%di" % materials, d, at + 4)
        at += 4 + 4 * materials
        self.origin, self.turned = struct.unpack_from("<3f", d, at), struct.unpack_from("<3i", d, at + 12)
        at += 24
        count = struct.unpack_from("<i", d, at)[0]
        at += 4
        self.bones, self.after, self.rows = [], at, at
        for size in (52, 48, 56):        # name 8, flags 4, turn 16, place 12, children 4, parent 4, colour 4
            rows, where = [], at
            for n in range(count):
                index, number, _ = struct.unpack_from("<2iI", d, where)
                values = struct.unpack_from("<7f", d, where + 12)
                children, parent = struct.unpack_from("<2i", d, where + 40)
                if not 0 <= index < len(package.names) or abs(sum(v * v for v in values[:4]) - 1) > 0.01 or not 0 <= parent < max(n, 1):
                    break
                rows.append((package.name(index, number).upper(), parent if n else -1, values[:4], values[4:7]))
                where += size
            if len(rows) == count:
                self.bones, self.after = rows, where
                break
        if not self.bones:
            raise ValueError("no bones could be read")
        self.depth = struct.unpack_from("<i", d, self.after)[0]

    def mesh(self):
        """The body itself: places, faces with their material, and for every point up to four (bone, weight)."""
        d, at = self.package.data, self.after + 8
        number = lambda: struct.unpack_from("<i", d, at)[0]  # noqa: E731
        count = number()
        sections = [struct.unpack_from("<HHiHB", d, at + 4 + 11 * n) for n in range(count)]
        at += 4 + 11 * count
        size, count = struct.unpack_from("<2i", d, at)
        indices = struct.unpack_from("<%d%s" % (count, "H" if size == 2 else "I"), d, at + 8)
        at += 8 + size * count + 4
        at += 4 + 2 * number()
        at += 4 + number()
        chunks, count = [], number()
        at += 4
        for _ in range(count):
            base, rigid, soft, bones = struct.unpack_from("<4i", d, at)
            if rigid or soft:
                raise ValueError("a mesh with points of its own in a chunk")
            chunks.append((base, struct.unpack_from("<%dH" % bones, d, at + 16)))
            at += 16 + 2 * bones + 12
        at += 12
        at += 4 + number()
        at += 16 + 4 + 4 + 24
        size, count = struct.unpack_from("<2i", d, at)
        at += 8
        if size not in (32, 36):
            raise ValueError("points of %d bytes" % size)
        points, holds, places, at_chunk = [], [], [], 0
        for n in range(count):
            while at_chunk + 1 < len(chunks) and n >= chunks[at_chunk + 1][0]:
                at_chunk += 1
            row = at + size * n
            bones, weights = d[row + 8:row + 12], d[row + 12:row + 16]
            points.append(struct.unpack_from("<3f", d, row + 16))
            places.append(struct.unpack_from("<2e" if size == 32 else "<2f", d, row + 28))
            holds.append([(chunks[at_chunk][1][b], w / 255) for b, w in zip(bones, weights) if w])
        faces = [(indices[first + 3 * n], indices[first + 3 * n + 1], indices[first + 3 * n + 2], material) for material, _, first, triangles, _ in sections for n in range(triangles)]
        return points, places, holds, faces


if __name__ == "__main__":
    for path, name in (a.split("|") for a in sys.argv[1:]):
        s = Set(path)
        m = s.motion(name)
        print(name, m.length, m.frames, "bones", len(m.bones), "with places", sorted(s.places), "keys", sorted({len(t.values) for t in m.turns}))
