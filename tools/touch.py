"""Keeps arms and legs out of the body. A body is a handful of thick lines here (`SOLID`), as thick as the mesh is; whatever of an arm is inside of
another part is pushed out of it, and the push is spread over the moments before and after, so that nothing jumps.

    apart(tell, make, many, loops)     what has to be added to each picture (`push`), for `swing.pose`
    deepest(pose)                      how far any arm or leg is inside of something, in cm, and what it is
"""
import math

import moves
from flight import back, mul, rot
from surf import add, dot, long, rest, unit

SIDES = ("LEFT", "RIGHT")


def along(a, b, s):
    return tuple(x + (y - x) * s for x, y in zip(a, b))


def solid(now):
    """The parts something can be inside of: {name: (one end, other end, how thick there, how thick here)}."""
    at = lambda bone: now[bone][1]  # noqa: E731
    up = lambda bone, v: add(at(bone), rot(mul(now[bone][0], back(rest(bone)[0])), v))  # noqa: E731
    out = {"belly": (up("HIPS", (0, 0, -4)), up("SPINE2", (0, 1, 2)), 13.5, 13.0), "chest": (up("SPINE2", (0, 1, 4)), up("SPINE3", (0, 1, 13)), 13.5, 14.0),
           "neck": (up("SPINE3", (0, 2, 14)), up("HEAD", (0, 0, 2)), 8.5, 7.0), "head": (up("HEAD", (0, 1, 5)), up("HEAD", (0, 1, 11)), 10.5, 10.0)}
    for side in SIDES:
        # The ribs are wider than they are deep: one more line on each side, which its own upper arm lies against.
        x = 5.0 if side == "LEFT" else -5.0
        out[side + " ribs"] = (up("SPINE2", (x, 1, 2)), up("SPINE3", (x * 1.1, 1, 8)), 12.5, 12.5)
        out[side + " thigh"] = (at(side + "HIP"), at(side + "KNEE"), 11.5, 8.0)
        out[side + " shin"] = (at(side + "KNEE"), at(side + "ANKLE"), 7.5, 5.0)
        out[side + " foot"] = (at(side + "ANKLE"), at(side + "FOOT"), 5.0, 4.5)
    return out


def arm(now, side):
    """Places on an arm: (where, how thick, how far from the elbow (0) to the wrist (1), or before the elbow as less than 0)."""
    s, e, w, h = (now[side + b][1] for b in ("SHOULDER", "ELBOW", "WRIST", "HANDMIDDLE1"))
    tip = add(w, unit(add(h, w, -1)), 15.0)
    return [(along(s, e, 0.7), 5.0, -0.3), (e, 5.0, 0.0)] + [(along(e, w, k), 4.8 - 1.2 * k, k) for k in (0.25, 0.5, 0.75, 1.0)] + [(along(w, tip, 0.5), 3.6, 1.15), (tip, 2.6, 1.3)]


def inside(place, thick, part):
    """How deep something round is in a part, and which way is out."""
    a, b, one, other = part
    d = add(b, a, -1)
    s = min(max(dot(add(place, a, -1), d) / max(dot(d, d), 1e-6), 0.0), 1.0)
    off = add(place, along(a, b, s), -1)
    far = long(off)
    return one + (other - one) * s + thick - far, unit(off) if far > 1e-4 else (0.0, -1.0, 0.0)


def pushes(now):
    """For each arm: which way its wrist and its elbow have to go, and how deep it is at most and in what."""
    parts, out = solid(now), {}
    chest = mul(now["SPINE3"][0], back(rest("SPINE3")[0]))
    for side in SIDES:
        # Where an arm belongs: beside the body and a little behind what is in front of it. What is deep inside goes out there, whichever side is nearer.
        x = 1.0 if side == "LEFT" else -1.0
        beside, over = rot(chest, unit((x, -0.25, 0.1))), rot(chest, unit((0.55 * x, 0.0, 1.0)))
        wrist, elbow, deep, what = (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), 0.0, ""
        for place, thick, k in arm(now, side):
            for name, part in parts.items():
                # An upper arm lies on its own ribs.
                if k < 0.2 and name in ("chest", "belly", side + " ribs", "neck") and (k < 0 or name != "belly"):
                    continue
                much, way = inside(place, thick, part)
                if much <= 0:
                    continue
                if much > deep:
                    deep, what = much, name
                if name != "head" and name != "neck":
                    # Over a knee that comes up, not through it.
                    way = unit(add(way, over if "thigh" in name or "shin" in name else beside, min(much / 7.0, 1.6)))
                # A lever: what is near the hand moves the hand, what is near the elbow turns the elbow.
                hand = min(max(k, 0.0), 1.0)
                if long(wrist) < much * hand:
                    wrist = add(wrist, way, much * hand * 0.6)
                if long(elbow) < much * (1 - hand):
                    elbow = add(elbow, way, much * (1 - hand) * 0.6)
        out[side] = (wrist, elbow, deep, what)
    # Two arms: the forearms and hands of both.
    left, right = arm(now, "LEFT")[1:], arm(now, "RIGHT")[1:]
    for a, thick, k in left:
        for b, other, j in right:
            off = add(a, b, -1)
            # A hand may hold on above or below the other one: fingers can touch.
            much = (thick + other) * (0.75 if k >= 1 and j >= 1 else 1.0) - long(off)
            if much > 0.5:
                way = unit(off) if long(off) > 1e-4 else (1.0, 0.0, 0.0)
                for side, one, way_ in (("LEFT", k, way), ("RIGHT", j, tuple(-x for x in way))):
                    wrist, elbow, deep, what = out[side]
                    hand = min(max(one, 0.0), 1.0)
                    out[side] = (add(wrist, way_, 0.25 * much * hand), add(elbow, way_, 0.25 * much * (1 - hand)), max(deep, much / 2), what if deep > much / 2 else "the other arm")
    return out


def deepest(pose):
    """How far anything is inside of anything, in cm: (how far, which arm, in what)."""
    now = moves.placed(pose)
    return max((deep, side, what) for side, (_, _, deep, what) in pushes(now).items())


def smooth(rows, wide, loops):
    """Each row with its neighbours, `wide` pictures to each side; what is big stays big."""
    weights = [math.exp(-2.5 * (k / (wide + 1)) ** 2) for k in range(-wide, wide + 1)]
    total, many, out = sum(weights), len(rows), []
    for n in range(many):
        near = [rows[(n + k) % many] if loops else rows[min(max(n + k, 0), many - 1)] for k in range(-wide, wide + 1)]
        out.append([sum(w * row[m] for w, row in zip(weights, near)) / total for m in range(len(rows[0]))])
    return out


def apart(make, chest, many, loops=True, wide=4, rounds=12, ease=lambda n: 1.0):
    """What to add to the wrists and the elbows of `many` pictures so that no arm is inside of the body. `make(n, push)`: the pose of picture n
    with `push` = {side: (wrist, elbow)}; `chest(now)`: how the chest is turned, which the pushes are told from."""
    all_ = [[0.0] * 12 for _ in range(many)]
    told = lambda row: {side: (tuple(row[6 * s:6 * s + 3]), tuple(row[6 * s + 3:6 * s + 6])) for s, side in enumerate(SIDES)}  # noqa: E731
    for turn in range(rounds):
        worst = 0.0
        for n in range(many):
            now = moves.placed(make(n, told(all_[n])))
            turned = back(chest(now))
            for s, side in enumerate(SIDES):
                wrist, elbow, deep, _ = pushes(now)[side]
                worst = max(worst, deep)
                if deep > 0.3:
                    more = rot(turned, wrist) + rot(turned, elbow)
                    for m in range(6):
                        all_[n][6 * s + m] += 1.25 * more[m] * ease(n)
        if worst < 0.8:
            break
        # At first wide, so that it comes in time; at the end only as much as keeps it from jumping.
        all_ = smooth(all_, wide if turn < rounds // 2 else 2, loops)
    return [told(row) for row in all_]
