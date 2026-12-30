"""The tree for being on foot, of the server's own: walking, jogging and running have a move for every direction.

It is a copy of DCUO's tree for people on foot (ANIMTREE_NORMALMOVEMENT) with other pieces where it walks: one of the engine's
own that mixes four moves by the way somebody goes and the way it looks, and above it one that plays them as fast as it
goes. The tree for walking hangs in the one for fighting (ANIMTREE_COMBAT), so there is a copy of that too, with nothing else
new. A body names its trees in a definition (field 34 of who somebody is), so every body a hero can have gets one of ours, with
DCUO's own sizes and our tree for fighting, as DCUO's gorillas have theirs. (The definition's place for movement is not for
walking: the game puts the tree for flying there.) tools/rebirth_anims.py puts all of it into the file with the moves.

    python tools/foot_tree.py [FILE.UPK]
"""
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import flight_tree  # noqa: E402
from flight_tree import Name, Reader, SOURCE, get, of, put, trees  # noqa: E402
from package import Package  # noqa: E402

NAME = "ANIMTREE_FOOTREBIRTH"
THEIRS = "ANIMTREE_NORMALMOVEMENT"
MASTER = "ANIMTREE_MASTER"
FIGHTS, OUR_FIGHTS = "ANIMTREE_COMBAT", "ANIMTREE_COMBATREBIRTH"
# What a body's definition is called in DCUO, and what ours is then called.
BODIES, OURS = "ANIMTREEDEF_PLAYER", "ANIMTREEDEF_REBIRTH"
GROUP = "MOVEGROUP"
# The slots that walk: (the speed at which its moves are right, ahead, back, left, right). Zenith City walks a little slower
# aside and back than ahead, and so does the hero (crates/ingame/src/ways.rs).
WALK, JOG = ("REBIRTHWALKBACK", "REBIRTHWALKLEFT", "REBIRTHWALKRIGHT"), ("REBIRTHJOGBACK", "REBIRTHJOGLEFT", "REBIRTHJOGRIGHT")
SLOTS = {"PHYSICAL_WALK": (200.0, "WALK01", *WALK), "PHYSICAL_JOG": (500.0, "JOG01", *JOG), "PHYSICAL_RUN": (700.0, "RUN01", *JOG), "PHYSICAL_BACKPEDAL": (500.0, "JOG01", *JOG), "PHYSICAL_STRAFEAIM": (500.0, "JOG01", *JOG)}
# How long somebody has to fall for the big landing. DCUO's is for falls of over a second and a half.
BIG_FALL = 1.15

for _known in ("BlendOutTime", "NumberOfThings"):
    flight_tree.NUMBERS.add(_known)
flight_tree.STRUCTURES.update({"ChildInfo", "RunSpeedNodeChildInfo", "CombatLocomotionSpeed", "NormalLocomotionSpeed", "LowerBodyBranchStartBoneNameAndWeight", "Samples"})


def number(value):
    return struct.pack("<f", value)


def truth(value):
    return struct.pack("<i", int(value))


def child(name, piece, weight=0.0):
    return [of("NameProperty", Name((name, 0)), "Name"), of("ObjectProperty", piece, "Anim"), of("FloatProperty", number(weight), "Weight"), of("FloatProperty", number(1.0 if weight else 0.0), "TotalWeight"),
            of("BoolProperty", truth(0), "bMirrorSkeleton"), of("BoolProperty", truth(0), "bIsAdditive"), of("IntProperty", truth(0), "DrawY")]


class Copy:
    """Pieces of the game's trees, numbered anew from 1 in the order they are taken. Below 0: something of another file."""

    def __init__(self, reader):
        self.reader, self.out, self.known, self.imports = reader, [], {}, []

    def take(self, there, name, outer):
        if there in self.known:
            return self.known[there]
        one = self.reader.p.objects[there - 1]
        self.out.append([one.kind, name, outer, None])
        mine = self.known[there] = len(self.out)
        values = self.reader.thing(there)
        self.out[mine - 1][3] = values
        self.follow(values, mine if outer == 0 else outer)
        return mine

    def follow(self, values, outer):
        for one in values:
            if one[1][0].upper() == "OBJECTPROPERTY" and isinstance(one[4], int) and one[4] > 0:
                kind = self.reader.p.objects[one[4] - 1].kind
                one[4] = self.take(one[4], "Rebirth%s_%s" % (kind.replace("DCAnimNode", "").replace("AnimNode", ""), chr(65 + len(self.out) // 26) + chr(65 + len(self.out) % 26)), outer)
            elif isinstance(one[4], list):
                for part in one[4]:
                    if isinstance(part, list) and part and isinstance(part[0], list):
                        self.follow(part, outer)
                if one[4] and isinstance(one[4][0], list) and len(one[4][0]) == 5 and isinstance(one[4][0][0], Name):
                    self.follow(one[4], outer)

    def add(self, kind, name, outer, values):
        self.out.append([kind, name, outer, values])
        return len(self.out)

    def of_another(self, file, kind, name):
        """Something that stands in another file, by the file's name there."""
        if (file, kind, name) not in self.imports:
            self.imports.append((file, kind, name))
        return -1 - self.imports.index((file, kind, name))


def plays(name):
    return [of("NameProperty", Name((name, 0)), "AnimSeqName"), of("BoolProperty", truth(1), "bPlaying"), of("BoolProperty", truth(1), "bLooping"), of("NameProperty", Name((GROUP, 0)), "SynchGroupName")]


def pieces():
    """(the pieces, what they need of other files)."""
    package = Package(SOURCE)
    reader, known = Reader(package), trees(package)
    copy = Copy(reader)
    top = reader.thing(known[THEIRS])
    # The walking slots are left out before anything is copied, and get pieces of our own.
    states_there = get(get(top, "Children")[4][0], "Anim")[4]
    states = reader.thing(states_there)
    asked = {}
    for one in get(states, "Children")[4]:
        slot = get(one, "Name")[4][0].split(" ")[0].upper()
        if slot in SLOTS:
            put(one, "Anim", 0)
            asked[slot] = one
    assert set(asked) == set(SLOTS), set(SLOTS) - set(asked)
    put(states, "fLargeLandingFallWaitTime", number(BIG_FALL))
    copy.add("AnimTree", NAME, 0, top)
    get(get(top, "Children")[4][0], "Anim")[4] = 0
    mine = copy.add(package.objects[states_there - 1].kind, "RebirthFootStates", 1, states)
    copy.follow(states, 1)
    get(get(top, "Children")[4][0], "Anim")[4] = mine
    for slot, (speed, *moves) in SLOTS.items():
        word = slot.title().replace("_", "")[8:]
        four = [copy.add("AnimNodeSequence", "Rebirth%s%s" % (word, way), 1, plays(move)) for way, move in zip(("Ahead", "Back", "Left", "Right"), moves)]
        mix = copy.add("AnimNodeBlendDirectional", "Rebirth%sWays" % word, 1, [of("FloatProperty", number(540.0), "DirDegreesPerSecond"),
              ["children"], of("NameProperty", Name(("REBIRTH" + word.upper(), 0)), "NodeName")])
        copy.out[mix - 1][3][1] = [Name(("Children", 0)), Name(("ArrayProperty", 0)), 0, None, [child(way, piece, 1.0 if way == "Forward" else 0.0) for way, piece in zip(("Forward", "Backward", "Left", "Right"), four)]]
        fast = copy.add("AnimNodeScaleRateBySpeed", "Rebirth%sPace" % word, 1, [of("FloatProperty", number(speed), "BaseSpeed"), [Name(("Children", 0)), Name(("ArrayProperty", 0)), 0, None, [child("Input", mix, 1.0)]]])
        put(asked[slot], "Anim", fast)
    # The tree for fighting, with this one where DCUO's own for walking is.
    copy.known[known[THEIRS]] = 1
    fights = copy.take(known[FIGHTS], OUR_FIGHTS, 0)
    # The bodies: DCUO's own definitions, with that in them.
    master = copy.of_another("DCANIMTREE", "AnimTree", MASTER)
    for there, one in enumerate(package.objects, 1):
        if one.kind == "DCAnimTreeDefinition" and one.name.upper().startswith(BODIES):
            values = reader.thing(there)
            if any(get(values, own) and get(values, own)[4] for own in ("AnimTreeTemplateMovement", "AnimTreeTemplateCombat")) or package.objects[get(values, "AnimTreeTemplate")[4] - 1].name.upper() != MASTER:
                # A gorilla walks like one.
                continue
            put(values, "AnimTreeTemplate", master)
            values[1:1] = [of("ObjectProperty", fights, "AnimTreeTemplateCombat"), of("BoolProperty", truth(1), "OverrideCBD_AnimTreeCombat")]
            copy.add("DCAnimTreeDefinition", OURS + one.name.upper()[len(BODIES):], 0, values)
    return copy.out, copy.imports


def bodies():
    """The names of the bodies we have."""
    return [piece[1] for piece in pieces()[0] if piece[0] == "DCAnimTreeDefinition"]


if __name__ == "__main__":
    if len(sys.argv) > 1:
        package = Package(sys.argv[1])
        print("\n".join(flight_tree.shown(package, trees(package)[NAME], 1)))
    else:
        found, others = pieces()
        kinds = {}
        for kind, name, _, _ in found:
            kinds.setdefault(kind, []).append(name)
        for kind, names in kinds.items():
            print("%-34s %3d  %s" % (kind, len(names), ", ".join(names[:9])))
        print("from other files:", others)
