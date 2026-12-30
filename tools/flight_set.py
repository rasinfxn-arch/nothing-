"""The flying animations of the server's own: which pose each is made from, and how much life it gets. Every one is a loop."""
import math

import motion
from flight import BASE, alive, back, frozen, mul, skeleton, spun, zenith

ANGRY, SWIM = r"BASE\DCHRANIMBA145.UPK", r"BASE\DCHRANIMBA141.UPK"
ARMS = ("CLAVICLE", "SHOULDER", "ELBOW", "WRIST", "HAND", "HOLD")


def lean(pose, around, degrees):
    """The whole body turned: 0 sideways axis (nose up or down), 1 the way ahead (bank), 2 upright (turn)."""
    root, (q, p) = pose["ROOT"][0], pose["HIPS"]
    whole = mul(spun([(1, 0, 0), (0, 1, 0), (0, 0, 1)][around], degrees), mul(root, q))
    return dict(pose, HIPS=(mul(back(root), whole), p))


def whole(pose):
    """Every bone's turn in the world."""
    out = {}
    for name, parent, q, _ in skeleton()[0].bones:
        q = pose[name][0] if name in pose else q
        out[name] = mul(out[skeleton()[0].bones[parent][0]], q) if parent >= 0 else q
    return out


def local(turned, like):
    bones, out = skeleton()[0].bones, dict(like)
    for name, parent, _, _ in bones:
        out[name] = (motion.unit(mul(back(turned[bones[parent][0]]), turned[name]) if parent >= 0 else turned[name]), like[name][1] if name in like else None)
    return out


def take(pose, other, *starts):
    """`pose` with these parts turned in the world as they are in `other`: a fist that points ahead still does."""
    mine, theirs = whole(pose), whole(other)
    return local({bone: theirs[bone] if bone.startswith(starts) and (bone in ("NECK", "HEAD") or any(word in bone for word in ARMS)) else turn for bone, turn in mine.items()}, pose)


def mirror(pose):
    """Left becomes right."""
    turned, rest, out = whole(pose), skeleton()[1], {}
    other = lambda bone: bone.replace("LEFT", "*").replace("RIGHT", "LEFT").replace("*", "RIGHT")  # noqa: E731
    for bone in turned:
        x, y, z, w = mul(turned[other(bone)], back(rest[other(bone)][0]))
        out[bone] = mul((x, -y, -z, w), rest[bone][0])
    return local(out, pose)


def mixed(a, b, t):
    return {bone: (motion.blend(a[bone][0], b[bone][0], t), a[bone][1]) for bone in a}


FISTS, FIST = lambda: frozen(ANGRY, "FLYBOOSTANGRY01", 0), lambda: frozen(BASE, "FLYSLOW01", 14)


def boost(t):
    return take(zenith("FlyBoost", t % 0.4), FISTS(), "NECK", "HEAD", "LEFT", "RIGHT")


def cruise(t):
    """Looking ahead, not at the ground."""
    return take(zenith("FlyCruise", t % 0.4), FISTS(), "NECK", "HEAD")


def hero(t):
    return take(cruise(t), FIST(), "RIGHT")


# Into the turn, with the fist on the inside.
BANK = -48
# name: (seconds, wind, sway, pose at a time)
SET = {
    "Hover": (3.8, 0.3, 1.0, lambda t: zenith("Hover", t % 1.9)),
    "Cruise": (3.2, 0.9, 1.0, cruise),
    "Hero Fist": (3.2, 1.0, 1.0, hero),
    "Boost": (2.4, 2.2, 0.7, lambda t: boost(t)),
    # Steering while it boosts: both fists stay ahead.
    "Boost Left": (2.4, 2.2, 0.7, lambda t: lean(boost(t), 1, 36)),
    "Boost Right": (2.4, 2.2, 0.7, lambda t: lean(boost(t), 1, -36)),
    "Bank Left": (3.2, 1.1, 0.9, lambda t: lean(cruise(t), 1, -BANK)),
    "Bank Right": (3.2, 1.1, 0.9, lambda t: lean(cruise(t), 1, BANK)),
    # What it leans in the game while it cruises, with the arms back.
    "Lean Left": (3.2, 0.9, 1.0, lambda t: lean(cruise(t), 1, 38)),
    "Lean Right": (3.2, 0.9, 1.0, lambda t: lean(cruise(t), 1, -38)),
    "Dive": (2.4, 2.0, 0.6, lambda t: frozen(r"ICONIC\DCHRANIMICO136.UPK", "FORTRESSFLYDOWN01", 60)),
    "Air Brake": (3.0, 0.8, 0.8, lambda t: frozen(r"ICONIC\DCHRANIMICO113.UPK", "FLYINGAOE01", 18)),
    # The other ways one can fly: with these, every direction of the controls has a move.
    "Back": (3.2, 0.7, 1.0, lambda t: frozen(BASE, "FLYBACK01", 10)),
    "Side Left": (3.2, 0.7, 0.9, lambda t: lean(frozen(BASE, "FLYSIDEL01", 10), 1, 14)),
    "Side Right": (3.2, 0.7, 0.9, lambda t: lean(frozen(BASE, "FLYSIDER01", 10), 1, -14)),
    "Up": (2.6, 1.5, 0.7, lambda t: lean(hero(t), 0, 82)),
    "Down": (2.94, 0.8, 0.8, lambda t: zenith("Fall", t % 1.47)),
}


def pose(name, t):
    length, wind, sway, make = SET[name]
    return alive(make(t), t, length, wind, sway)


def clip(which, rate):
    length = SET[which][0]
    return [pose(which, n / rate) for n in range(round(length * rate) + 1)]
