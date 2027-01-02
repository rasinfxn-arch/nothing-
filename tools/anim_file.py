"""Writes a set of animations as a file DCUO loads (Unreal Engine 3 package, version 648), not compressed.

The pattern is one of the game's own sets: its list of bones, its header and its kinds of objects are kept, the animations
in it are ours. `write(path, set name, {name: Clip})`; every file is read back and compared (tools/motion.py).
What is made from DCUO's poses is DCUO's art: it is made on the player's own computer and never shared.
"""
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import flight_tree  # noqa: E402
import motion  # noqa: E402
from package import Package  # noqa: E402

PATTERN = os.path.join(motion.ANIMATIONS, "ICONIC", "DCHRANIMICO113.UPK")
STORED_COMPRESSED = 0x02000000
RATE = 30


class Clip:
    """whole: of the whole body. Without it the game mixes its own legs or weapon arms in. poses: one {bone: (turn, place or None)} for each picture, thirty a second.
    marks: what the game does while it plays: [(second, kind, comment, {name: name})] (tools/borrowed_fights.py)."""

    def __init__(self, poses, loops=False, blend=None, whole=False, marks=()):
        self.poses, self.loops, self.blend, self.whole, self.marks = poses, loops, blend, whole, marks


class Names:
    def __init__(self, package, raw, at, count):
        self.list, self.known, end = [], {}, at
        for _ in range(count):
            length = struct.unpack_from("<i", raw, end)[0]
            size = 4 + (length if length > 0 else -2 * length) + 8
            self.list.append(raw[end:end + size])
            end += size
        for n, name in enumerate(package.names):
            self.known.setdefault(name.upper(), n)
        self.end = end
        # What stands behind each name; the same for all of the pattern's.
        self.tail = self.list[-1][-8:]

    def number(self, name):
        """The place of a name in the list; new ones are added. A number at the end is part of the name here."""
        if name.upper() not in self.known:
            self.known[name.upper()] = len(self.list)
            self.list.append(struct.pack("<i", len(name) + 1) + name.encode("ascii") + b"\0" + self.tail)
        return struct.pack("<2i", self.known[name.upper()], 0)


def stream_of(clip, bones):
    """The turns and places of an animation as the game packs them, and where each bone's are."""
    data, offsets, count = bytearray(), [], len(clip.poses)

    def even():
        while len(data) % 4:
            data.append(0)
    for n, bone in enumerate(bones):
        turns, places, before = [], [], None
        for pose in clip.poses:
            q, p = pose.get(bone, ((0.0, 0.0, 0.0, 1.0), None))
            # All but the first bone are kept the other way round; and the fourth number is never negative.
            q = q if n == 0 else (-q[0], -q[1], -q[2], q[3])
            q = motion.unit(q)
            if q[3] < 0:
                q = tuple(-v for v in q)
            turns.append(q)
            places.append(p or (0.0, 0.0, 0.0))
        still = all(max(abs(a - b) for a, b in zip(p, places[0])) < 1e-3 for p in places)
        kept = places[:1] if still else places
        at = len(data)
        for p in kept:
            data.extend(struct.pack("<3f", *p))
        offsets += [at, len(kept)]
        even()
        at = len(data)
        still = all(abs(sum(a * b for a, b in zip(q, turns[0]))) > 1 - 1e-9 for q in turns)
        if still or count == 1:
            data.extend(struct.pack("<3f", *turns[0][:3]))
            offsets += [at, 1]
        else:
            low = [min(q[i] for q in turns) for i in range(3)]
            wide = [max(q[i] for q in turns) - low[i] for i in range(3)]
            data.extend(struct.pack("<6f", *low, *wide))
            for q in turns:
                data.extend(struct.pack("<3H", *(min(65535, max(0, round(v * 32767) + 32767)) for v in q[:3])))
            offsets += [at, count]
        even()
    return bytes(data), offsets


def tag(names, name, kind, body, extra=b""):
    return names.number(name) + names.number(kind) + struct.pack("<2i", len(body), 0) + extra + body


def noted(names, when, notify, comment):
    """One mark, as DCUO writes it: when, which thing does it, and its name."""
    return b"".join([tag(names, "Group", "IntProperty", struct.pack("<i", -1)), tag(names, "Time", "FloatProperty", struct.pack("<f", when)), tag(names, "Notify", "ObjectProperty", struct.pack("<i", notify)),
                     tag(names, "Comment", "NameProperty", names.number(comment)), tag(names, "TriggerType", "ByteProperty", names.number("TriggerByTime"), names.number("AnimNotifyEventTriggerType")), names.number("None")])


def sequence(names, first, name, clip, bones, notifies=()):
    data, offsets = stream_of(clip, bones)
    count = len(clip.poses)
    out = [first, tag(names, "SequenceName", "NameProperty", names.number(name))]
    if clip.blend is not None:
        out.append(tag(names, "BlendInTime", "FloatProperty", struct.pack("<f", clip.blend)))
    if clip.whole:
        out.append(names.number("bUseFullBody") + names.number("BoolProperty") + struct.pack("<2i", 0, 0) + struct.pack("<i", 1))
    if not clip.loops:
        # Else the last picture would be drawn on its way back to the first.
        out.append(names.number("bNoLoopingInterpolation") + names.number("BoolProperty") + struct.pack("<2i", 0, 0) + struct.pack("<i", 1))
    out.append(tag(names, "SequenceLength", "FloatProperty", struct.pack("<f", max(count - (0 if clip.loops else 1), 1) / RATE)))
    out.append(tag(names, "NumFrames", "IntProperty", struct.pack("<i", count)))
    if clip.marks:
        out.append(tag(names, "Notifies", "ArrayProperty", struct.pack("<i", len(clip.marks)) + b"".join(noted(names, when, number, comment) for (when, _, comment, _), number in zip(clip.marks, notifies))))
    out.append(tag(names, "RotationCompressionFormat", "ByteProperty", names.number("ACF_Fixed48NoW"), names.number("AnimationCompressionFormat")))
    out.append(tag(names, "CompressedTrackOffsets", "ArrayProperty", struct.pack("<%di" % (len(offsets) + 1), len(offsets), *offsets)))
    out.append(names.number("None"))
    out.append(struct.pack("<2i", 0, len(data)) + data)
    return b"".join(out)


def write(path, whole, clips, tree=(), others=()):
    """`whole`: the file's name and the set's, as DCHRANIMREB01.CHRANIMREB01_ANIMSET. `tree`: the pieces of trees that go into
    the same file (tools/flight_tree.py). `others`: things of other files they name as -1, -2 ...: (file, kind, name)."""
    file, name = whole.split(".")
    package = Package(PATTERN)
    with open(PATTERN, "rb") as source:
        raw = source.read()
    length = struct.unpack_from("<i", raw, 12)[0]
    at = 16 + length
    flags = struct.unpack_from("<I", raw, at)[0]
    count, names_at, exports, exports_at, imports, imports_at = struct.unpack_from("<6i", raw, at + 4)
    guid_at = at + 4 + 24 + 20
    generations = struct.unpack_from("<i", raw, guid_at + 16)[0]
    versions_at = guid_at + 20 + 12 * generations
    versions = raw[versions_at:versions_at + 8]
    chunks = struct.unpack_from("<i", raw, versions_at + 12)[0]
    rest = raw[versions_at + 16 + 16 * chunks:names_at]
    names = Names(package, raw, names_at, count)

    entries, where = [], exports_at
    for _ in range(exports):
        nets = struct.unpack_from("<i", raw, where + 44)[0]
        entries.append(raw[where:where + 68 + 4 * nets])
        where += 68 + 4 * nets
    like = {}
    for n, thing in enumerate(package.objects):
        like.setdefault(thing.kind, n)
    old = package.objects[like["AnimSet"]]
    d = package.data
    first = d[old.at:old.at + 4]
    bones = motion.Set(PATTERN).bones

    # The set: everything as in the pattern, but its list of animations.
    pieces, place, end = [first], old.at + 4, old.at + old.size
    while True:
        start = place
        index, number = struct.unpack_from("<2i", d, place)
        said = package.name(index, number).upper()
        if said == "NONE":
            pieces.append(d[start:end])
            break
        kind = package.name(*struct.unpack_from("<2i", d, place + 8)).upper()
        size = struct.unpack_from("<i", d, place + 16)[0]
        place += 24 + size + (8 if kind in ("STRUCTPROPERTY", "BYTEPROPERTY") else 4 if kind == "BOOLPROPERTY" else 0)
        if said == "SEQUENCES":
            order = list(range(2, 2 + len(clips)))
            pieces.append(tag(names, "Sequences", "ArrayProperty", struct.pack("<%di" % (len(order) + 1), len(order), *order)))
        else:
            pieces.append(d[start:place])
    objects = [("AnimSet", name, 0, b"".join(pieces))]
    # What does the marks are things of their own, in the animation they belong to.
    number, marked = 2 + len(clips), []
    for n, (title, clip) in enumerate(clips.items()):
        own = list(range(number, number + len(clip.marks)))
        number += len(own)
        objects.append(("AnimSequence", "AnimSequence_" + title, 1, sequence(names, first, title, clip, bones, own)))
        for (_, kind, _, said), which in zip(clip.marks, own):
            marked.append((kind, "%s_%d" % (kind, which), 2 + n, first + b"".join(tag(names, key, "NameProperty", names.number(value)) for key, value in said.items()) + names.number("None")))
    # The tree's pieces come after; they name each other by their place among themselves.
    before, known = len(objects), [package.imports[n][0].upper() for n in range(imports)]
    import_block = raw[imports_at:imports_at + 28 * imports]
    abroad, files = [], {}
    for kind in sorted({one[0] for one in marked}):
        if kind.upper() not in known:
            home = -known.index("DCGAME" if kind.startswith("DC") else "ENGINE") - 1
            import_block += names.number("CORE") + names.number("Class") + struct.pack("<i", home) + names.number(kind)
            known.append(kind.upper())
    objects += marked
    before = len(objects)
    for file_there, kind, title in others:
        if file_there not in files:
            import_block += names.number("CORE") + names.number("Package") + struct.pack("<i", 0) + names.number(file_there)
            known.append("a file " + file_there)
            files[file_there] = -len(known)
        import_block += names.number("ENGINE") + names.number(kind) + struct.pack("<i", files[file_there]) + names.number(title)
        known.append("a thing " + title)
        abroad.append(-len(known))
    for kind, title, outer, values in tree:
        if kind.upper() not in known:
            home = -known.index("DCGAME" if kind.startswith("DC") else "ENGINE") - 1
            import_block += names.number("CORE") + names.number("Class") + struct.pack("<i", home) + names.number(kind)
            known.append(kind.upper())
        objects.append((kind, title, outer + before if outer else 0, first + flight_tree.write(values, names, lambda number: number + before if number > 0 else abroad[-number - 1])))

    table = []
    for kind, title, outer, _ in objects:
        # A kind of thing the pattern does not have stands in the list like an animation, but for its kind.
        entry = bytearray(entries[like.get(kind, like["AnimSequence"])])
        if kind not in like:
            struct.pack_into("<i", entry, 0, -known.index(kind.upper()) - 1)
        if kind in ("AnimTree", "DCAnimTreeDefinition"):
            # Others may point to it, as they may to the game's own trees.
            struct.pack_into("<2I", entry, 24, 0, 0x000F0004)
        struct.pack_into("<i", entry, 8, outer)
        entry[12:20] = names.number(title)
        table.append(entry)
    names_block = b"".join(names.list)
    begin = 16 + length + 4 + 24 + 20 + 16 + 4 + 12 + 8 + 8 + len(rest)
    imports_new = begin + len(names_block)
    exports_new = imports_new + len(import_block)
    head = exports_new + sum(len(entry) for entry in table)
    # Nothing else is known to stand between the exports and the first object in the pattern but a few empty lists.
    between = d[where:package.objects[0].at] if 0 <= package.objects[0].at - where < 4096 else b""
    between = b"\0" * len(between) if not any(between) else between
    body, at_now = bytearray(), head
    for entry, (_, _, _, data) in zip(table, objects):
        struct.pack_into("<2i", entry, 32, len(data), at_now)
        body += data
        at_now += len(data)
    out = bytearray(raw[:8]) + struct.pack("<I", head) + raw[12:16 + length]
    out += struct.pack("<I", flags & ~STORED_COMPRESSED)
    out += struct.pack("<6i", len(names.list), begin, len(objects), exports_new, len(import_block) // 28, imports_new)
    out += struct.pack("<5i", head, head, 0, 0, 0)
    out += raw[guid_at:guid_at + 16] + struct.pack("<i", 1) + struct.pack("<3i", len(objects), len(names.list), 0)
    out += versions + struct.pack("<2i", 0, 0) + rest
    assert len(out) == begin, (len(out), begin)
    out += names_block + import_block + b"".join(table) + body
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as target:
        target.write(out)
    return compare(path, name, clips)


def compare(path, name, clips):
    """Reads the file like one of the game's. The largest difference of a turn, in degrees, and of a place."""
    kept, worst, far = motion.Set(path, name), 0.0, 0.0
    if set(kept.sequences) != {title.upper() for title in clips}:
        raise ValueError("other animations came back: %s" % sorted(kept.sequences))
    for title, clip in clips.items():
        back = kept.motion(title)
        if back.frames != len(clip.poses):
            raise ValueError("%s has %d pictures" % (title, back.frames))
        for frame, pose in enumerate(clip.poses):
            for bone, (q, p) in back.pose(frame).items():
                if bone in pose:
                    worst = max(worst, 2 * math.degrees(math.acos(min(1.0, abs(sum(a * b for a, b in zip(q, motion.unit(pose[bone][0]))))))))
                    if p is not None and pose[bone][1] is not None:
                        far = max(far, max(abs(a - b) for a, b in zip(p, pose[bone][1])))
    return worst, far
