"""Draws moves as stick figures, moment by moment, from the side and from the front: a quick look without Blender.

    python tools/sticks.py OUT.png WHAT [WHAT ...] [--count 12]

WHAT: FILE.UPK|ANIMATION[|from second|to second] of the game (BODY\\DCHRANIMBO103.UPK|IDLE01), or a move of tools/moves.py
(roll_inplace_anim_only, AS_OpenDoor)[|from|to].
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import flight  # noqa: E402
import motion  # noqa: E402
import moves  # noqa: E402

LINES = [("HIPS", "SPINE1", "SPINE2", "SPINE3", "NECK", "HEAD")] + [tuple(side + b for b in chain) for side in ("LEFT", "RIGHT") for chain in (("HIP", "KNEE", "ANKLE", "FOOT"), ("CLAVICLE", "SHOULDER", "ELBOW", "WRIST", "HANDMIDDLE1"))]
_sets = {}


def poses(what, count):
    """[(second, pose)], and how long the whole move is."""
    name, *more = what.split("|")
    if name.upper().endswith(".UPK"):
        animation, *more = more
        kept = _sets.setdefault(name, None) or motion.Set(name)
        _sets[name] = kept
        m = kept.motion(animation)
        length, at = m.length, lambda t: m.pose(min(t * (m.frames - 1) / max(m.length, 1e-3), m.frames - 1))
    else:
        length, at = moves.length(name), lambda t: moves.moved(name, t)
    begin, end = (float(more[0]), float(more[1])) if len(more) > 1 else (0.0, length)
    return [(begin + (end - begin) * n / max(count - 1, 1), at(begin + (end - begin) * n / max(count - 1, 1))) for n in range(count)], length


def draw(out, whats, count=12):
    from PIL import Image, ImageDraw
    wide, high = 130, 170
    picture = Image.new("RGB", (wide * count, (2 * high + 18) * len(whats)), (18, 20, 28))
    pen = ImageDraw.Draw(picture)
    for row, what in enumerate(whats):
        some, length = poses(what, count)
        top = row * (2 * high + 18)
        pen.text((4, top + 2), "%s   %.2f s" % (what, length), fill=(255, 220, 120))
        for n, (t, pose) in enumerate(some):
            at = moves.placed(pose)
            for view in range(2):
                x0, y0 = wide * n + wide / 2, top + 18 + high * view + high - 26
                pen.line((wide * n + 6, y0, wide * (n + 1) - 6, y0), fill=(60, 66, 80))
                for k, chain in enumerate(LINES):
                    spots = [at[b][1] for b in chain if b in at]
                    # From its left side it looks to the right; from the front its left is on the right.
                    flat = [(x0 + (p[1] if view == 0 else p[0]) * 0.6, y0 - p[2] * 0.6) for p in spots]
                    pen.line(flat, fill=(230, 230, 235) if k == 0 else (90, 190, 255) if k in (1, 2) else (255, 140, 90), width=3)
                x, y = (x0 + (at["HEAD"][1][1] if view == 0 else at["HEAD"][1][0]) * 0.6, y0 - at["HEAD"][1][2] * 0.6)
                pen.ellipse((x - 6, y - 13, x + 6, y + 1), outline=(230, 230, 235), width=2)
            pen.text((wide * n + 6, top + 18 + 2 * high - 16), "%.2f" % t, fill=(150, 156, 170))
    picture.save(out)
    print(out, picture.size)


if __name__ == "__main__":
    words = sys.argv[1:]
    many = 12
    if "--count" in words:
        k = words.index("--count")
        many = int(words[k + 1])
        del words[k:k + 2]
    draw(words[0], words[1:], many)
