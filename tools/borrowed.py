"""Moves out of any game's model, on the body of a DCUO hero.

The files have other bones, other proportions and another pose at rest, so no turn can be copied. What is read instead is where the joints are
in every picture: a limb points where theirs points, and it is turned around itself the way their elbow or knee bends. `Source(path)` opens
what tools/borrow.py took out of a downloaded model; `clip(name)` gives pictures as tools/anim_file.py takes them. Private use only.
"""
import functools
import math
import os
import re
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import flight  # noqa: E402
import motion  # noqa: E402
import superjump  # noqa: E402

FOLDER = os.environ.get("REBIRTH_BORROWED", os.path.expanduser(r"~\rebirth-build\borrowed"))
# For `hands`: flat and open all the time.
OPEN = -1.0
RATE = 30
SIDES = ("LEFT", "RIGHT")


def sided(middle, left, right, parts):
    """The bones of a body: those in the middle, and the same words for both sides."""
    out = dict(middle)
    for side, one in (("LEFT", left), ("RIGHT", right)):
        out.update({side + part: name.replace("@", one) for part, name in parts.items()})
    return out


BIPED = sided({"PELVIS": "Bip01 Pelvis", "CHEST": "Bip01 Spine2", "NECK": "Bip01 Neck", "HEAD": "Bip01 Head"}, "L", "R",
              {"CLAVICLE": "Bip01 @ Clavicle", "SHOULDER": "Bip01 @ UpperArm", "ELBOW": "Bip01 @ Forearm", "WRIST": "Bip01 @ Hand", "FINGER": "Bip01 @ Finger1", "FINGER2": "Bip01 @ Finger11", "THUMB": "Bip01 @ Finger0",
               "HIP": "Bip01 @ Thigh", "KNEE": "Bip01 @ Calf", "ANKLE": "Bip01 @ Foot", "TOE": "Bip01 @ Toe0"})
NEMESIS = sided({"PELVIS": "Hips", "CHEST": "Chest", "NECK": "Neck", "HEAD": "Head"}, "L", "R",
                {"CLAVICLE": "@ Clavicle", "SHOULDER": "@ Upper arm", "ELBOW": "@ Forearm", "WRIST": "@ Hand", "FINGER": "@ Fingers (front) 1", "FINGER2": "@ Fingers (front) 2", "THUMB": "@ Thumb 1",
                 "HIP": "@ Thigh", "KNEE": "@ Calf", "ANKLE": "@ Foot", "TOE": "@ Toe"})
UNREAL = sided({"PELVIS": "pelvis", "CHEST": "spine_03", "NECK": "neck_01", "HEAD": "head"}, "_l", "_r",
               {"CLAVICLE": "clavicle@", "SHOULDER": "upperarm@", "ELBOW": "lowerarm@", "WRIST": "hand@", "FINGER": "middle_01@", "FINGER2": "middle_02@", "THUMB": "thumb_01@", "HIP": "thigh@", "KNEE": "calf@", "ANKLE": "foot@", "TOE": "ball@"})
HULK = sided({"PELVIS": "Pelvis", "CHEST": "Spine_3", "NECK": "Neck", "HEAD": "Head"}, "L", "R",
             {"CLAVICLE": "Clavicle_@", "SHOULDER": "Shoulder_@", "ELBOW": "Elbow_@", "WRIST": "Wrist_@", "HIP": "Hip_@", "KNEE": "Knee_@", "ANKLE": "Ankle_@", "TOE": "Ball_@"})
MIXAMO = sided({"PELVIS": "Hips", "CHEST": "Spine1", "NECK": "Neck", "HEAD": "Head"}, "Left", "Right",
               {"CLAVICLE": "@Shoulder", "SHOULDER": "@Arm", "ELBOW": "@ForeArm", "WRIST": "@Hand", "FINGER": "@HandIndex1", "FINGER2": "@HandIndex2", "THUMB": "@HandThumb1",
                "HIP": "@UpLeg", "KNEE": "@Leg", "ANKLE": "@Foot", "TOE": "@ToeBase"})
RIVALS = dict(UNREAL, CHEST="spine_05", HEAD="Head")
KINDS = (BIPED, NEMESIS, UNREAL, HULK, MIXAMO, RIVALS)
# Models that don't look along the usual way while they rest: how far they are turned.
# Most models out of one game: their moves lie on their side next to how they rest.
ONE_GAME = ("spidermua", "deadpool", "wolverine", "captain", "ironman", "panther", "storm", "nightcrawler")
TURNED = {"thor": 90.0, **dict.fromkeys(ONE_GAME, 90.0)}
# And one whose moves lie on their side next to its rest: what is left, ahead and up in them.
LYING = dict.fromkeys(ONE_GAME, np.array([[0, 0, 1.0, 0], [0, 1, 0, 0], [-1, 0, 0, 0], [0, 0, 0, 1]]))
# Who holds the head lower at rest than it was meant: so many degrees up again.
LOOKS_UP = {"thor": 16.0}
# How they stand on the ground.
STANDS = ("idle", "Stand", "Spiderman_Stand", "hlk_amb_a")


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def frame(ahead, beside):
    """Three ways at right angles as the columns of a turn: along the first, and the third as near to `beside` as can be."""
    x = unit(ahead)
    z = unit(beside - x * (x * beside).sum(-1, keepdims=True))
    return np.stack([x, np.cross(z, x), z], -1)


def flipped(m):
    return np.swapaxes(m, -1, -2)


def quats(m):
    """Turns as four numbers, one after the other without a jump."""
    m = np.asarray(m).reshape(-1, 3, 3)
    xx, yy, zz = m[:, 0, 0], m[:, 1, 1], m[:, 2, 2]
    k = np.empty((len(m), 4, 4))
    k[:, 0] = np.stack([xx - yy - zz, m[:, 0, 1] + m[:, 1, 0], m[:, 0, 2] + m[:, 2, 0], m[:, 2, 1] - m[:, 1, 2]], -1)
    k[:, 1] = np.stack([k[:, 0, 1], yy - xx - zz, m[:, 1, 2] + m[:, 2, 1], m[:, 0, 2] - m[:, 2, 0]], -1)
    k[:, 2] = np.stack([k[:, 0, 2], k[:, 1, 2], zz - xx - yy, m[:, 1, 0] - m[:, 0, 1]], -1)
    k[:, 3] = np.stack([k[:, 0, 3], k[:, 1, 3], k[:, 2, 3], xx + yy + zz], -1)
    q = np.linalg.eigh(k)[1][:, :, 3]
    for n in range(1, len(q)):
        if (q[n] * q[n - 1]).sum() < 0:
            q[n] = -q[n]
    return q


def matrices(q):
    x, y, z, w = np.moveaxis(np.asarray(q, float), -1, 0)
    return np.stack([np.stack([1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], -1), np.stack([2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], -1),
                     np.stack([2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)], -1)], -2)


def between(a, b):
    """The smallest turn of one way onto another."""
    a, b = np.broadcast_arrays(unit(a), unit(b))
    return matrices(unit(np.concatenate([np.cross(a, b), 1 + (a * b).sum(-1, keepdims=True)], -1)))


def part(m, share):
    """So much of a turn."""
    q = quats(m)
    q = np.where(q[:, 3:] < 0, -q, q)
    angle = np.arctan2(np.linalg.norm(q[:, :3], axis=-1), q[:, 3]) * share
    return matrices(np.concatenate([unit(q[:, :3]) * np.sin(angle)[:, None], np.cos(angle)[:, None]], -1))


@functools.lru_cache(None)
def hero():
    """Our body at rest: {bone: (turn, place)}, its bones, and the three ways of every part of it."""
    body, whole = flight.skeleton()
    at = {bone: np.array(p, float) for bone, (_, p) in whole.items()}
    turns = {bone: matrices(q) for bone, (q, _) in whole.items()}
    return body.bones, at, turns


@functools.lru_cache(None)
def hand(name):
    """The fingers of one of DCUO's own animations."""
    move = motion.Set(superjump.BASE).motion(name)
    return {bone: value[0] for bone, value in move.pose(move.frames // 2).items() if re.match(r"(LEFT|RIGHT)HAND", bone)}


class Source:
    def __init__(self, name):
        self.name = os.path.basename(name).split(".")[0]
        d = np.load(name if os.path.isabs(name) else os.path.join(FOLDER, name + ".npz"))
        # Some files put a number behind every name.
        known = {re.sub(r"^(Bip01.*?)_0\d+$", r"\1", str(b).split(":")[-1]): n for n, b in enumerate(d["names"])}
        self.turned = math.radians(TURNED.get(os.path.basename(name).split(".")[0], 0.0))
        self.bones = max(KINDS, key=lambda kind: sum(b in known for b in kind.values()))
        missing = [b for b in self.bones.values() if b not in known]
        if missing:
            raise ValueError("%s has no %s; it has %s" % (name, missing, list(known)))
        self.index = {ours: known[theirs] for ours, theirs in self.bones.items()}
        self.raw = {key[5:]: d[key] for key in d.files if key.startswith("clip ")}
        lying = LYING.get(os.path.basename(name).split(".")[0])
        if lying is not None:
            # As seen by `opened`, and back again.
            back = self.seen()
            self.raw = {key: np.linalg.inv(back) @ lying @ back @ rows for key, rows in self.raw.items()}
        self.rest = self.opened(d["rest"][None])
        self.measure()

    def seen(self):
        c, s = math.cos(self.turned), math.sin(self.turned)
        return np.array([[c, s, 0, 0], [s, -c, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1.0]])

    def opened(self, rows):
        """{part: (places, turns)}: z up, looking along y, left is x."""
        rows = self.seen() @ np.asarray(rows, float)
        return {part_: (rows[:, n, :3, 3], unit(rows[:, n, :3, :3].swapaxes(1, 2)).swapaxes(1, 2)) for part_, n in self.index.items()}

    def measure(self):
        rest, self.own = self.rest, {}
        local = lambda part_, way: unit((flipped(rest[part_][1]) @ way[..., None])[..., 0].mean(0))  # noqa: E731
        place = lambda part_: rest[part_][0]  # noqa: E731
        up = place("NECK") - place("PELVIS")
        self.own["PELVIS"] = local("PELVIS", up), local("PELVIS", place("LEFTHIP") - place("RIGHTHIP"))
        self.own["CHEST"] = local("CHEST", up), local("CHEST", place("LEFTSHOULDER") - place("RIGHTSHOULDER"))
        self.own["HEAD"] = local("HEAD", np.array([[0, 0, 1.0]])), local("HEAD", np.array([[1.0, 0, 0]]))
        # Around itself a limb is turned the way it bends: which way that is, next to the bone, is the same in all of its moves.
        every = [self.opened(rows[:: max(1, len(rows) // 12)]) for rows in self.raw.values()]
        every = {part_: tuple(np.concatenate([one[part_][k] for one in every]) for k in (0, 1)) for part_ in self.index}
        for side in SIDES:
            for a, b, c, also in (("SHOULDER", "ELBOW", "WRIST", "ELBOW"), ("HIP", "KNEE", "ANKLE", "KNEE")):
                bend = np.cross(unit(every[side + b][0] - every[side + a][0]), unit(every[side + c][0] - every[side + b][0]))
                for bone in (a, also) + (("ANKLE",) if a == "HIP" else ()):
                    self.own[side + bone] = unit((flipped(every[side + bone][1]) @ bend[..., None])[..., 0].mean(0))
            if "LEFTTHUMB" in self.index:
                along, thumb = place(side + "FINGER") - place(side + "WRIST"), place(side + "THUMB") - place(side + "WRIST")
                self.own[side + "WRIST"] = local(side + "WRIST", np.cross(along, thumb))
            chest = self.framed(every, "CHEST")
            self.own[side + "CLAVICLE"] = unit((flipped(chest) @ (every[side + "SHOULDER"][0] - every[side + "CLAVICLE"][0])[..., None])[..., 0].mean(0))
        self.leg = float(np.mean([np.linalg.norm(place(s + "KNEE") - place(s + "HIP")) + np.linalg.norm(place(s + "ANKLE") - place(s + "KNEE")) for s in SIDES]))
        stands = next((self.opened(self.raw[name][:1]) for name in STANDS if name in self.raw), rest)
        self.ground = min(float(stands[s + "ANKLE"][0][0, 2]) for s in SIDES)

    def framed(self, now, part_):
        ahead, beside = self.own[part_]
        return frame(now[part_][1] @ ahead, now[part_][1] @ beside)

    def names(self):
        return sorted(self.raw)

    def length(self, name):
        return (len(self.raw[name]) - 1) / RATE

    def rows(self, name, begin=0.0, end=None, seconds=None, loops=False):
        """Their pictures from one second of a move to another, taking so long."""
        rows = self.raw[name]
        end = self.length(name) if end is None else min(end, self.length(name))
        count = max(2, round((seconds or end - begin) * RATE))
        at = (begin + (end - begin) * np.arange(count if loops else count + 1) / count) * RATE
        low = np.minimum(at.astype(int), len(rows) - 1)
        high, share = np.minimum(low + 1, len(rows) - 1), (at - low)[:, None, None, None]
        return rows[low] * (1 - share) + rows[high] * share

    def clip(self, name, begin=0.0, end=None, seconds=None, loops=False, travels=0.0, hands=None, ahead=False, turn=0.0):
        return self.posed(self.rows(name, begin, end, seconds, loops), travels, hands, ahead=loops + 1 if ahead else 0, turn=turn)

    def posed(self, rows, travels=0.0, hands=None, floor=True, ahead=0, turn=0.0):
        now, (bones, at, turns) = self.opened(rows), hero()
        place = {part_: value[0] for part_, value in now.items()}
        way, grips = {}, {}
        # ---- the middle
        up = at["NECK"] - at["HIPS"]
        hips = self.framed(now, "PELVIS") @ flipped(frame(up, at["LEFTHIP"] - at["RIGHTHIP"]))
        chest = self.framed(now, "CHEST") @ flipped(frame(up, at["LEFTSHOULDER"] - at["RIGHTSHOULDER"]))
        nods = math.radians(LOOKS_UP.get(self.name, 0.0)) / 2
        head = self.framed(now, "HEAD") @ matrices(np.array([0.0, 0.0, math.sin(nods), math.cos(nods)])) @ flipped(frame(np.array([0, 0, 1.0]), np.array([1.0, 0, 0])))
        way["HIPS"] = hips
        for n in (1, 2, 3):
            way["SPINE%d" % n] = part(chest @ flipped(hips), n / 3) @ hips
        way["NECK"], way["HEAD"] = part(head @ flipped(chest), 0.45) @ chest, head
        for side in SIDES:
            # ---- shoulders: as far from where they usually are as theirs
            seen = (flipped(self.framed(now, "CHEST")) @ (place[side + "SHOULDER"] - place[side + "CLAVICLE"])[..., None])[..., 0]
            basis = self.framed(now, "CHEST")
            way[side + "CLAVICLE"] = basis @ part(between(self.own[side + "CLAVICLE"], seen), 0.8) @ flipped(basis) @ chest
            # ---- arms and legs
            for a, b, c in (("SHOULDER", "ELBOW", "WRIST"), ("HIP", "KNEE", "ANKLE")):
                bend = np.cross(at[side + b] - at[side + a], at[side + c] - at[side + b])
                for one, to in ((a, b), (b, c)):
                    bone = side + one
                    theirs = frame(place[side + to] - place[bone], now[bone][1] @ self.own[bone])
                    way[bone] = theirs @ flipped(frame(at[side + to] - at[bone], bend))
            bend = np.cross(at[side + "KNEE"] - at[side + "HIP"], at[side + "ANKLE"] - at[side + "KNEE"])
            way[side + "ANKLE"] = frame(place[side + "TOE"] - place[side + "ANKLE"], now[side + "ANKLE"][1] @ self.own[side + "ANKLE"]) @ flipped(frame(at[side + "FOOT"] - at[side + "ANKLE"], bend))
            # ---- hands
            if side + "WRIST" in self.own:
                along = place[side + "FINGER"] - place[side + "WRIST"]
                ours = at[side + "HANDMIDDLE1"] - at[side + "WRIST"]
                way[side + "WRIST"] = frame(along, now[side + "WRIST"][1] @ self.own[side + "WRIST"]) @ flipped(frame(ours, np.cross(ours, at[side + "HANDTHUMB1"] - at[side + "WRIST"])))
                curl = np.degrees(np.arccos(np.clip((unit(along) * unit(place[side + "FINGER2"] - place[side + "FINGER"])).sum(-1), -1, 1)))
            else:
                way[side + "WRIST"], curl = way[side + "ELBOW"], np.zeros(len(rows))
            grips[side] = self.gripped(place, side, curl, hands)
            # The skin of the forearm goes half of the way with the hand.
            bone = side + "ELBOW"
            along = unit(way[bone] @ (at[side + "WRIST"] - at[bone]))
            q = quats(way[side + "WRIST"] @ flipped(way[bone]))
            twist = np.arctan2((q[:, :3] * along).sum(-1), q[:, 3])
            twist = (twist + math.pi / 2) % math.pi - math.pi / 2
            way[bone + "TWIST"] = matrices(np.concatenate([along * np.sin(twist / 2)[:, None], np.cos(twist / 2)[:, None]], -1)) @ way[bone]
        # ---- where the hips are: as high over the ground as theirs, as much as our legs are longer
        leg = np.mean([np.linalg.norm(at[s + "KNEE"] - at[s + "HIP"]) + np.linalg.norm(at[s + "ANKLE"] - at[s + "KNEE"]) for s in SIDES])
        middle = (place["LEFTHIP"] + place["RIGHTHIP"]) / 2 - np.array([0, 0, self.ground])
        # What they travel the game does itself: only how the body sways around its way stays.
        reach = np.arange(-15, 16)
        bell = np.exp(-(reach / 6.0) ** 2)
        path = np.stack([(middle[np.clip(n + reach, 0, len(middle) - 1)] * bell[:, None]).sum(0) / bell.sum() for n in range(len(middle))])
        middle = (middle - path * np.array([1 - travels, 1 - travels, 0])) * leg / self.leg + np.array([0, 0, at["LEFTANKLE"][2]])
        # Nothing of the body goes through the ground: legs of other lengths would put a deep crouch into it.
        hang = (at["LEFTHIP"] + at["RIGHTHIP"]) / 2 - at["HIPS"]
        place = middle - (hips @ hang)
        spots = {"HIPS": np.zeros((len(rows), 3))}
        for a, b in [("HIPS", "SPINE1"), ("SPINE1", "SPINE2"), ("SPINE2", "SPINE3"), ("SPINE3", "NECK"), ("NECK", "HEAD")] + [(side + a, side + b) for side in SIDES for a, b in (("CLAVICLE", "SHOULDER"), ("SHOULDER", "ELBOW"), ("ELBOW", "WRIST"), ("HIP", "KNEE"), ("KNEE", "ANKLE"), ("ANKLE", "FOOT"))]:
            if a not in spots:
                above = "HIPS" if a.endswith("HIP") else "SPINE3"
                spots[a] = spots[above] + way[above] @ (at[a] - at[above])
            spots[b] = spots[a] + way[a] @ (at[b] - at[a])
        thick = {"FOOT": at["LEFTFOOT"][2], "ANKLE": at["LEFTANKLE"][2] * 0.6, "WRIST": 4.0, "HEAD": 12.0, "KNEE": 7.0}
        low = np.min([place[:, 2] + spots[b][:, 2] - next((v for k, v in thick.items() if b.endswith(k)), 10.0) for b in spots], 0)
        if floor:
            around = np.arange(-4, 5)
            lift = np.maximum(-low, 0)
            lift = np.array([(lift[np.clip(n + around, 0, len(lift) - 1)] * np.exp(-(around / 2.0) ** 2)).sum() for n in range(len(lift))]) / np.exp(-(around / 2.0) ** 2).sum()
            place = place + np.stack([0 * lift, 0 * lift, np.maximum(lift, -low * (low < 0))], -1)
        if ahead or turn:
            # `turn`: so many degrees to the left, for walls that are beside them and ahead of ours.
            half = math.radians(turn) / 2
            about = self.straight(hips, at, ahead == 2) if ahead else matrices(np.array([0.0, 0.0, math.sin(half), math.cos(half)]))
            way, place = {bone: about @ m for bone, m in way.items()}, (about @ place[..., None])[..., 0]
        if ahead:
            # And the head: theirs lean and look past their shoulder while they stand and fly. Of a glance aside a third stays.
            looks = self.level(way["HEAD"], ahead == 2)
            way["HEAD"], way["NECK"] = looks @ way["HEAD"], part(looks, 0.5) @ way["NECK"]
            if ahead == 2:
                way["HEAD"] = part(way["HEAD"], 0.35)
        return self.handed(self.local(way, place, bones, turns), {side: 0 * grip for side, grip in grips.items()} if hands == OPEN else grips, self.bones["CHEST"] == RIVALS["CHEST"], hands == OPEN)

    @staticmethod
    def level(head, loops):
        """What brings a head back to looking straight ahead: of a round the middle of it, of a blow how it begins and ends."""
        def back(some):
            u, _, v = np.linalg.svd(some.mean(0))
            q = quats((u @ np.diag([1, 1, np.linalg.det(u @ v)]) @ v).T[None])[0]
            q = q if q[3] >= 0 else -q
            half = math.acos(min(q[3], 1.0))
            return half, q[:3] / max(math.sin(half), 1e-9)
        t = np.linspace(0, 1, len(head))
        soft = lambda t: np.clip(t, 0, 1) ** 2 * (3 - 2 * np.clip(t, 0, 1))  # noqa: E731
        whole = lambda some, much: matrices(np.concatenate([np.sin(back(some)[0] * much)[:, None] * back(some)[1], np.cos(back(some)[0] * much)[:, None]], -1))  # noqa: E731
        if loops:
            return whole(head, np.ones(len(head)))
        return whole(head[:2], 1 - soft(t / 0.3)) @ whole(head[-2:], soft((t - 0.6) / 0.4))

    @staticmethod
    def straight(bone, at, loops):
        """Turns whoever stands aside to where it looks. A blow starts and ends so, and lands where theirs does."""
        side = bone @ (at["LEFTHIP"] - at["RIGHTHIP"])
        own = at["LEFTHIP"] - at["RIGHTHIP"]
        yaw = np.unwrap(np.arctan2(side[:, 1], side[:, 0])) - math.atan2(own[1], own[0])
        yaw -= 2 * math.pi * round(yaw[0] / (2 * math.pi))
        if loops:
            off = np.full(len(yaw), yaw.mean())
        else:
            soft = lambda t: np.clip(t, 0, 1) ** 2 * (3 - 2 * np.clip(t, 0, 1))  # noqa: E731
            t = np.linspace(0, 1, len(yaw))
            last = yaw[-1] - 2 * math.pi * round(yaw[-1] / (2 * math.pi))
            off = yaw[0] * (1 - soft(t / 0.3)) + last * soft((t - 0.6) / 0.4)
        return matrices(np.stack([0 * off, 0 * off, np.sin(-off / 2), np.cos(-off / 2)], -1))

    def gripped(self, place, side, curl, hands):
        """How far each hand is closed, 0 to 1: as theirs, where the body has real fingers; most have mittens, and there a hand that strikes is a fist."""
        around = np.arange(-6, 7)
        bell = np.exp(-(around / 3.0) ** 2)
        if self.bones["CHEST"] == RIVALS["CHEST"]:
            grip = np.clip(curl / 70, 0, 1)
        else:
            reach = (place[side + "WRIST"] - (place["NECK"] + place["PELVIS"]) / 2) / self.leg
            speed = np.linalg.norm(np.gradient(reach, axis=0), axis=1) * RATE if len(reach) > 2 else np.zeros(len(reach))
            fast = np.array([speed[np.clip(n + around, 0, len(speed) - 1)].max() for n in range(len(speed))])
            grip = np.maximum(hands or 0.0, np.clip((fast - 2.6) / 2.6, 0, 1))
        return np.array([(grip[np.clip(n + around, 0, len(grip) - 1)] * bell).sum() for n in range(len(grip))]) / bell.sum()

    @staticmethod
    def handed(poses, grips, real, flat=False):
        """The hands are DCUO's own: loose as in its jog (open, where theirs can tell), and its fist."""
        loose, fist = hand("REACTHITRANGED02" if real or flat else "JOG01"), hand("EMOTECHESTPUFF01")
        for side, grip in grips.items():
            for bone in loose:
                if bone.startswith(side):
                    for pose, g in zip(poses, grip):
                        pose[bone] = (motion.blend(loose[bone], fist[bone], float(g)), None)
        return poses

    @staticmethod
    def local(way, hips, bones, turns):
        count, whole, out = len(hips), {}, [{} for _ in range(len(hips))]
        root = np.broadcast_to(turns["ROOT"], (count, 3, 3))
        for bone, parent, q, _ in bones:
            above = whole[bones[parent][0]] if parent >= 0 else None
            still = (above @ matrices(q)) if parent >= 0 else root
            whole[bone] = way[bone] @ turns[bone] if bone in way else still
            turn = quats(whole[bone] if above is None else flipped(above) @ whole[bone])
            for n in range(count):
                out[n][bone] = (tuple(map(float, turn[n])), None)
        for n in range(count):
            out[n]["ROOT"] = (out[n]["ROOT"][0], (0.0, 0.0, 0.0))
            out[n]["HIPS"] = (out[n]["HIPS"][0], tuple(map(float, turns["ROOT"].T @ hips[n])))
        return out


if __name__ == "__main__":
    for word in sys.argv[1:]:
        one = Source(word)
        print(word, len(one.raw), "moves", "leg %.2f" % one.leg, {k: [round(float(x), 2) for x in np.ravel(v)] for k, v in one.own.items()})
