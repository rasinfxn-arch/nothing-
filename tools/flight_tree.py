"""The flight tree of the server's own: which animation plays for which way of flying.

DCUO's tree for flying knows hover and forward, and the other directions only with a weapon drawn. Its tree for skimming is
of the same kind and also has slots for turning, going up and down, and stopping. This makes one with all of them, out of
the pieces of both, and tools/rebirth_anims.py puts it into the file with the animations: the game loads that file for the
animations first and then looks for the tree by its name.

    python tools/flight_tree.py [FILE.UPK]      shows what is in the trees of the game, or in ours
"""
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import COOKED, Package  # noqa: E402

SOURCE = os.path.join(COOKED, "STARTUP", "STARTUPANIMATION.UPK")
NAME = "ANIMTREE_FLIGHTREBIRTH"
# Lists of structures, and lists of plain numbers. Any other list stops the work: guessing would make a broken file.
STRUCTURES = {"Children", "LocomotionSpeed", "AnimGroups", "SkelControlLists", "Profiles", "AimComponents"}
NUMBERS = {"TargetWeight"}
# Structures that are plain numbers.
PLAIN = {"VECTOR", "VECTOR2D", "QUAT", "ROTATOR", "COLOR", "LINEARCOLOR", "GUID"}
# The slots by number, with the animation each plays, and whether it goes round. None: as in the game's tree.
SLOTS = {
    "FLIGHT_HOVER": ("FLYIDLE01", True), "FLIGHT_FLYSLOW": ("REBIRTHCRUISE", True), "FLIGHT_FLYFAST": ("FLYBOOST01", True),
    "FLIGHT_LIFT_HOVER": ("LIFTHOVERHEAVYIDLE01", True), "FLIGHT_LIFT_FLY": ("LIFTHOVERFLY01", True),
    # With a weapon drawn.
    "FLIGHT_COMBAT_FLY_FORWARD": ("FLYIDLE01", True), "FLIGHT_COMBAT_FLY_LEFT": ("FLYSIDEL01", True), "FLIGHT_COMBAT_FLY_RIGHT": ("FLYSIDER01", True), "FLIGHT_COMBAT_FLY_BACK": ("FLYBACK01", True),
    "FLIGHT_FLYSLOW_LEFT": ("REBIRTHLEANLEFT", True), "FLIGHT_FLYSLOW_RIGHT": ("REBIRTHLEANRIGHT", True),
    "FLIGHT_FLYFAST_LEFT": ("REBIRTHBANKLEFT", True), "FLIGHT_FLYFAST_RIGHT": ("REBIRTHBANKRIGHT", True),
    "FLIGHT_ASCEND": ("REBIRTHUP", True), "FLIGHT_DESCEND": ("REBIRTHDIVE", True), "FLIGHT_STOP_TRANSITION": ("REBIRTHBRAKE", False),
}
# The fast one is the boost: the layer in the game says how fast it is only while the hero boosts (inside.rs), else it cruises.
# (all of the slower one until, its own speed, all of it up to) for hover, slow and fast, in the game's units: 1690 is DCUO's
# own speed for flying, and twice that is this server's.
SPEEDS = [(0.0, 0.0, 100.0), (700.0, 1690.0, 2100.0), (2900.0, 3375.0, 3500.0)]


class Name(tuple):
    """A name of the game and the number behind it."""


class Values(list):
    """The values of a piece, and what the game keeps behind them in a form of its own."""
    tail = b""


class Reader:
    def __init__(self, package):
        self.p, self.d = package, package.data

    def name(self, at):
        index, number = struct.unpack_from("<2i", self.d, at)
        return Name((self.p.names[index], number))

    def tagged(self, at, end):
        """[(name, kind, place in a list, name behind it, value)]; values that are made of others are read as well."""
        out = []
        while True:
            name = self.name(at)
            at += 8
            if name[0].upper() == "NONE":
                return out, at
            kind, (size, place) = self.name(at), struct.unpack_from("<2i", self.d, at + 8)
            at, extra, word = at + 16, None, kind[0].upper()
            if word in ("STRUCTPROPERTY", "BYTEPROPERTY"):
                extra = self.name(at)
                at += 8
            size = 4 if word == "BOOLPROPERTY" else size
            stop = at + size
            if stop > end:
                raise ValueError("%s goes past its end" % name[0])
            if word == "STRUCTPROPERTY" and extra[0].upper() not in PLAIN:
                value, stopped = self.tagged(at, stop)
                assert stopped == stop, name
            elif word == "NAMEPROPERTY" or word == "BYTEPROPERTY" and size == 8:
                value = self.name(at)
            elif word == "OBJECTPROPERTY":
                value = struct.unpack_from("<i", self.d, at)[0]
            elif word == "ARRAYPROPERTY":
                count, here, value = struct.unpack_from("<i", self.d, at)[0], at + 4, []
                if name[0] in STRUCTURES:
                    for _ in range(count):
                        one, here = self.tagged(here, stop)
                        value.append(one)
                    assert here == stop, name
                elif name[0] in NUMBERS or count == 0:
                    value = self.d[at:stop]
                else:
                    raise ValueError("a list nobody knows: %s" % name[0])
            else:
                value = self.d[at:stop]
            out.append([name, kind, place, extra, value])
            at = stop

    def thing(self, number):
        one = self.p.objects[number - 1]
        out, at = self.tagged(one.at + 4, one.at + one.size)
        out = Values(out)
        if one.kind == "ForceFeedbackWaveform":
            out.tail = self.d[at:one.at + one.size]
        else:
            assert at == one.at + one.size, one.name
        return out


def write(values, names, refer):
    """The bytes of read values. names.number: the place of a name in the new file; refer: an object's new number."""
    def name(one):
        return names.number(one[0])[:4] + struct.pack("<i", one[1])
    out = []
    for title, kind, place, extra, value in values:
        word, size = kind[0].upper(), None
        if word == "ARRAYPROPERTY" and isinstance(value, list):
            body = struct.pack("<i", len(value)) + b"".join(write(one, names, refer) for one in value)
        elif isinstance(value, list):
            body = write(value, names, refer)
        elif isinstance(value, Name):
            body = name(value)
        elif isinstance(value, int):
            body = struct.pack("<i", refer(value) if value else 0)
        else:
            body = value
            size = 0 if word == "BOOLPROPERTY" else None
        out.append(name(title) + name(kind) + struct.pack("<2i", len(body) if size is None else size, place) + (name(extra) if extra else b"") + body)
    return b"".join(out) + names.number("None") + getattr(values, "tail", b"")


def get(values, name):
    return next((one for one in values if one[0][0].upper() == name.upper()), None)


def put(values, name, value):
    get(values, name)[4] = value


def of(kind, value, name):
    """A value of its own: a name, a truth or a number."""
    return [Name((name, 0)), Name((kind, 0)), 0, None, value]


def trees(package):
    out = {}
    for number, one in enumerate(package.objects, 1):
        if one.kind == "AnimTree":
            out[one.name.upper()] = number
    return out


def pieces():
    """[(kind, name, number of the piece it is in, its values)]: the tree first. Pieces name each other by their place here, from 1."""
    package = Package(SOURCE)
    reader, known = Reader(package), trees(package)
    inside = lambda tree, kind: next(n for n, one in enumerate(package.objects, 1) if one.outer == known[tree] and one.kind == kind)  # noqa: E731
    top = reader.thing(known["ANIMTREE_FLIGHT"])
    usual = reader.thing(inside("ANIMTREE_FLIGHT", "DCAnimNodeBlendByFlightState"))
    states = reader.thing(inside("ANIMTREE_FLIGHT_DISC", "DCAnimNodeBlendByFlightState"))
    lean = reader.thing(inside("ANIMTREE_FLIGHT", "AnimNodeAimOffset"))
    put(states, "WeaponizeLocomotionSpeed", get(usual, "WeaponizeLocomotionSpeed")[4])
    for one, (low, own, high) in zip(get(states, "LocomotionSpeed")[4], SPEEDS):
        for name, value in (("fNoBlendLow", low), ("fActorSpeed", own), ("fNoBlendHigh", high)):
            if get(one, name) is None:
                one.append(of("FloatProperty", b"", name))
            put(one, name, struct.pack("<f", value))
    out = [["AnimTree", NAME, 0, top], ["DCAnimNodeBlendByFlightState", "RebirthFlightStates", 1, states], ["AnimNodeAimOffset", "RebirthFlightLean", 1, lean]]
    # What the tree itself points to is its first and only child.
    for child in get(top, "Children")[4]:
        if get(child, "Anim"):
            put(child, "Anim", 2)
    seen = set()
    for child in get(states, "Children")[4]:
        slot = get(child, "Name")[4][0].split(" ")[0].upper()
        anim = get(child, "Anim")
        if slot == "FLIGHT_BANK_NODE":
            piece = 3
        elif slot in SLOTS:
            seen.add(slot)
            name, round_and_round = SLOTS[slot]
            out.append(["AnimNodeSequence", "RebirthFlight" + slot.title().replace("_", "")[6:], 1, [
                of("NameProperty", Name((name, 0)), "AnimSeqName"), of("BoolProperty", struct.pack("<i", 1), "bPlaying"), of("BoolProperty", struct.pack("<i", round_and_round), "bLooping")]])
            piece = len(out)
        else:
            assert anim is None or anim[4] == 0, slot
            continue
        if anim is None:
            child.insert(1, of("ObjectProperty", piece, "Anim"))
        else:
            anim[4] = piece
    assert seen == set(SLOTS), set(SLOTS) - seen
    return out


def check(path, tree, clips):
    """Reads the tree out of a file we wrote: it must hold what was put in, and every animation it plays must be in the file
    or be one every hero has. How many slots play something."""
    package = Package(path)
    reader, start = Reader(package), trees(package)[NAME]
    for number, (kind, title, outer, values) in enumerate(tree, start):
        one = package.objects[number - 1]
        assert (one.kind.upper(), one.name.upper(), one.outer) == (kind.upper(), title.upper(), outer + start - 1 if outer else 0), (one.kind, one.name)

        class Same:
            names = {name.upper(): n for n, name in reversed(list(enumerate(package.names)))}

            def number(self, name):
                return struct.pack("<2i", self.names[name.upper()], 0)
        assert write(values, Same(), lambda n: n + start - 1) == package.data[one.at + 4:one.at + one.size], one.name
        reader.thing(number)
    usual, playing = Package(SOURCE), [line.split()[-1].upper() for line in shown(package, start) if "AnimNodeSequence" in line]
    every = {str(usual.values(one).get("SequenceName", "")).upper() for one in usual.objects if one.kind == "AnimSequence"} | {name.upper() for name in clips}
    assert set(playing) <= every, set(playing) - every
    return len(playing)


def shown(package, number, depth=0):
    """What a tree plays, slot by slot."""
    reader, lines = Reader(package), []
    values = reader.thing(number)
    for child in (get(values, "Children") or [0, 0, 0, 0, []])[4]:
        anim = get(child, "Anim")
        one = package.objects[anim[4] - 1] if anim and anim[4] else None
        said = get(reader.thing(anim[4]), "AnimSeqName") if one else None
        lines.append("%s%-34s %-30s %s" % ("  " * depth, get(child, "Name")[4][0], one.kind if one else "nothing", said[4][0] if said else ""))
        if one and one.kind != "AnimNodeSequence":
            lines += shown(package, anim[4], depth + 1)
    return lines


if __name__ == "__main__":
    package = Package(sys.argv[1] if len(sys.argv) > 1 else SOURCE)
    for name, number in trees(package).items():
        if "FLIGHT" in name:
            print(name)
            print("\n".join(shown(package, number, 1)))
