"""Well-known characters without their suits, so that any style can be put on them (menu, Spawn): python tools/bare.py OUT-FOLDER [whole names] [sheet]    or only the server's list bare.json: python tools/bare.py list

DCUO paints a suit right onto such a body. This takes the character's own material and its two pictures (the colours, and the one that says what shines and
what is skin), turns everything that is not skin, face or hair into the skin the character has, and keeps that as a package of its own, which the game lays over the
body (field 39 of who somebody is: `cast::bare`). Plain shorts stay, and a top on a woman. It is made on the computer of whoever plays, out of the DCUO that is
installed there; nothing of it is passed on.
"""
import collections
import concurrent.futures
import functools
import glob
import gzip
import json
import os
import re
import struct
import sys

import numpy as np
from PIL import Image, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import custom_hero  # noqa: E402
import motion  # noqa: E402
import textures  # noqa: E402
from package import COOKED  # noqa: E402

# What is in the game's files of pictures is looked up three times for everybody: once read, it stays.
textures.index = functools.lru_cache(None)(textures.index)
LISTS = os.environ.get("REBIRTH_LISTS", os.path.join(HERE, "..", "rebirth", "server", "world"))
PLAIN = np.array([204.0, 152.0, 122.0])
SHORTS = np.array([38.0, 40.0, 46.0])
# What a package is called: as the one it is made of, but for its beginning.
NAME = "DCHRREBBARE"
# Whose plain bodies were seen in the game. Others closed it when they came (Wonder Woman (Classic), Doctor Fate): a new one is tried there first.
SAFE = ["ICOHER182", "ICOVIL332", "ICOHER294", "ICOHER262", "ICOHER309", "ICOHER285", "ICOVIL347", "ICOHER255", "ICOHER266", "ICOHER264"]
# Whose skin is not marked as such, and is that of the face.
FACES = ("MARTIAN", "BRAINIAC", "CAPTAIN ATOM", "STEEL", "RED TORNADO")
# The materials that show a picture as it is, and whether they have a third one, which says what is skin, what mirrors and what is not there.
PARENTS = {"DNPCDIFFUSE_MAT": False, "DNPCDIFFUSEOPACITY_MAT": False, "DNPCDIFFUSE_TWOSIDED_MAT": False, "DNPCDIFFUSE_2_MAT": True}


def who(everybody=False):
    """[(number of the model, its file and object, name, whether it is well known)] of everybody who is built like a person; or of those in the list whose suit comes off."""
    with open(os.path.join(LISTS, "cast-names.json"), encoding="utf-8") as file:
        names = json.load(file)
    if not everybody:
        # The list says it, as it does to the server.
        with open(os.path.join(LISTS, "bare.json"), encoding="utf-8") as file:
            return [(int(n), "DCHRNPC" + one[0].split(".")[0][len(NAME):], names[n][0]) for n, one in json.load(file).items() if one[0]]
    there = os.path.join(LISTS, "baked", "cast.json.gz")
    with gzip.open(there if os.path.isfile(there) else os.path.join(LISTS, "cast.json.gz")) as file:
        models = json.load(file)["models"]
    return [(int(n), models[int(n)], one[0], one[1] in ("Heroes", "Villains") and one[3] == 2) for n, one in names.items() if one[2]]


def dots(skeleton, size, hair):
    """For every dot of the picture: where on the body it is, and how much of it the head, the hips, the thighs and the arms hold."""
    points, places, holds, faces = skeleton.mesh()
    points, places = np.array(points), np.array(places)
    names = [bone[0] for bone in skeleton.bones]
    sorts = [lambda n: n.startswith(("HEAD", "NECK", "JAW", "HAIR", "EYE", "LIP", "FACE", "TONGUE", "BROW")), lambda n: n.startswith(("HIPS", "PELVIS")), lambda n: re.search("HIP$|THIGH|UPLEG", n) and not n.startswith("HIPS"),
             lambda n: re.search("SHOULDER|ELBOW|WRIST|HAND|ARM", n)]
    share = np.zeros((len(points), len(sorts)))
    for n, some in enumerate(holds):
        for bone, weight in some:
            for k, sort in enumerate(sorts):
                if sort(names[bone]):
                    share[n, k] += weight
    # Hair and whatever else hangs on the head alone belongs to it down to its ends: a part of its own that has nothing of the hips, the legs or the arms.
    same, whose = np.unique(np.round(points, 2), axis=0, return_inverse=True)
    whose, leads = whose.ravel(), np.arange(len(same))
    faces3 = np.array([face[:3] for face in faces])
    for _ in range(200):
        low = leads[whose[faces3]].min(1)
        before = leads.copy()
        for k in range(3):
            np.minimum.at(leads, whose[faces3[:, k]], low)
        leads = leads[leads]
        if (leads == before).all():
            break
    part_of = leads[whose]
    for one in np.unique(part_of):
        some = part_of == one
        if share[some, 0].max() > 0.6 and share[some, 0].mean() > 0.2 and share[some, 1:].max() < 0.5:
            share[some, 0] = 1
    wide, high = size
    out = np.full((high, wide, 3 + len(sorts)), np.nan, "f4")
    data = np.concatenate([points, share], 1)
    for a, b, c, part in faces:
        uv = (places[[a, b, c]] % 1.0 if np.ptp(np.floor(places[[a, b, c]]), 0).max() < 1 else places[[a, b, c]]) * [wide, high]
        x0, y0 = np.floor(uv.min(0)).astype(int) - 1
        x1, y1 = np.ceil(uv.max(0)).astype(int) + 1
        x0, y0, x1, y1 = max(x0, 0), max(y0, 0), min(x1, wide), min(y1, high)
        if x1 <= x0 or y1 <= y0:
            continue
        (ax, ay), (bx, by), (cx, cy) = uv
        whole = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
        if abs(whole) < 1e-6:
            continue
        x, y = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
        u = ((bx - x) * (cy - y) - (cx - x) * (by - y)) / whole
        v = ((cx - x) * (ay - y) - (ax - x) * (cy - y)) / whole
        w = 1 - u - v
        # A little over the edge, so that no seam keeps the suit.
        inside = (u > -0.12) & (v > -0.12) & (w > -0.12)
        there = u[..., None] * data[a] + v[..., None] * data[b] + w[..., None] * data[c]
        if part in hair:
            there[..., 3] = 1
        spot = out[y0:y1, x0:x1]
        better = inside & (np.isnan(spot[..., 0]) | ((u >= 0) & (v >= 0) & (w >= 0)))
        spot[better] = there[better]
    return out


def soft(a, wide):
    return np.asarray(Image.fromarray(np.clip(a * 255, 0, 255).astype("u1")).filter(ImageFilter.GaussianBlur(wide)), "f4") / 255


def repaint(skeleton, colours, effects, third, hair, name=""):
    """The pictures with skin in the place of the suit."""
    size = colours.size
    d, fx = np.asarray(colours.convert("RGB"), "f4"), np.array(effects.convert("RGB").resize(size, Image.BILINEAR), "f4")
    sheet = None if third is None else np.array(third.convert("RGB").resize(size, Image.BILINEAR), "f4")
    at = dots(skeleton, size, hair)
    there = ~np.isnan(at[..., 0])
    at = np.nan_to_num(at)
    head, hips, thighs, arms = (at[..., 3 + k] for k in range(4))
    place = {name: np.array(spot) for name, spot in skeleton.rest_places().items()}
    neck, joint = place["NECK"], (place["LEFTHIP"] + place["RIGHTHIP"]) / 2
    up = neck - joint
    long = np.linalg.norm(up)
    up = up / long
    high = ((at[..., :3] - joint) @ up) / long
    skin = fx[..., 2] / 255 if sheet is None else np.clip(sheet[..., 0] / 110, 0, 1)
    light = d @ [0.299, 0.587, 0.114]
    # The skin there is, first that of the face.
    found = None
    for where in ([there & (head > 0.5)] if any(one in name.upper() for one in FACES) else []) + [there & (head > 0.5) & (skin > 0.5), there & (skin > 0.5)]:
        if where.sum() > 1500:
            some = d[where]
            bright = light[where]
            found = np.median(some[(bright > np.percentile(bright, 35)) & (bright < np.percentile(bright, 90))], 0)
            break
    # Painted stripes of a suit can be marked as skin too: nobody's skin is as blue or red as that, unless the face is.
    tone = PLAIN if found is None else found
    tone = tone * np.clip(150 / max(tone @ [0.299, 0.587, 0.114], 1), 0.85, 1.5) if (tone @ [0.299, 0.587, 0.114]) < 60 else tone
    keep = np.clip((head - 0.35) / 0.3, 0, 1)
    suit = there & (skin < 0.5)
    away = np.linalg.norm(d / np.maximum(light[..., None], 8) - tone / max(tone @ [0.299, 0.587, 0.114], 8), axis=-1)
    bare = soft(np.where(~suit & there & (away < 0.55), 1.0, 0.0), 1.2)
    # What was painted into the suit as light and shadow stays, its patterns don't.
    around = soft(np.where(there, light, 128) / 255, size[0] / 90) * 255
    wider = soft(np.where(there, light, 128) / 255, size[0] / 22) * 255
    shade = np.clip((around + 24) / (wider + 24), 0.8, 1.2) ** 0.4
    flesh = np.clip(tone * shade[..., None] * 0.98, 0, 255)
    change = ((1 - keep) * (1 - bare))[..., None]
    out = d * (1 - change) + flesh * change
    woman = skeleton.is_woman()
    cloth = (arms < 0.3) & there & (((high > -0.10) & (high < 0.20) & (hips + thighs > 0.25)) | (woman & (high > 0.52) & (high < 0.86) & (head < 0.3)))
    cloth = soft(np.where(cloth, 1.0, 0.0), 0.8)[..., None]
    out = out * (1 - cloth) + SHORTS * shade[..., None] * cloth
    face = there & (skin > 0.5) & (head > 0.5)
    face = face if face.sum() > 1500 else there & (skin > 0.5)
    like = lambda sheet, usual: np.median(sheet[face], 0) if face.sum() > 1500 else np.array(usual)  # noqa: E731
    over = lambda sheet, usual, plain: sheet * (1 - change) * (1 - cloth) + np.array(usual) * change * (1 - cloth) + np.array(plain) * cloth  # noqa: E731
    said = [out, over(fx, [0.0, like(fx, [0, 40, 255])[1], 255.0] if sheet is None else like(fx, [0, 60, 40]) * [0, 1, 1], [0.0, 12.0, 0.0])]
    if sheet is not None:
        said.append(over(sheet, [like(sheet, [130, 0, 255])[0], 0.0, 255.0], [0.0, 0.0, 255.0]))
    return [Image.fromarray(np.clip(one, 0, 255).astype("u1")) for one in said], at, there


class Elsewhere:
    """Something in another package: only its name is known here."""
    kind = ""

    def __init__(self, name):
        self.name = name


class Somebody(motion.Skeleton):
    def __init__(self, path):
        super().__init__(path)
        package = self.package
        package.refer = lambda number: package.objects[number - 1] if number > 0 else Elsewhere(package.imports[-number - 1][0]) if number < 0 else None

    def rest_places(self):
        """Where each bone is as the body is kept."""
        out = {}
        whole = []
        for name, parent, q, p in self.bones:
            q = np.array(q, float)
            m = custom_hero.matrix(q)
            if parent < 0 or not whole or parent >= len(whole):
                whole.append((m, np.array(p, float)))
            else:
                big, spot = whole[parent]
                whole.append((big @ m, spot + big @ np.array(p, float)))
            out[name] = whole[-1][1]
        return out

    def is_woman(self):
        """Her shoulders are not twice as wide as her hips."""
        place = {name: np.array(spot) for name, spot in self.rest_places().items()}
        return np.linalg.norm(place["LEFTSHOULDER"] - place["RIGHTSHOULDER"]) < 2.2 * np.linalg.norm(place["LEFTHIP"] - place["RIGHTHIP"])


# The plain shirt of each build of a hero that `wardrobe-bodies.json` has; it brings the build's bones along. The first is the one `wardrobe.json` is for.
SHIRTS = {"DSHIRTTSHIRTSTK": "", "DSHIRTTSHIRTTHG": "THG", "DSHIRTTSHIRTACR": "ACR", "DSHIRTTSHIRTFEMMON": "MON", "DSHIRTTSHIRTFEMSPR": "SPR", "DSHIRTTSHIRTFEMMES": "MES"}
JOINTS = re.compile("SHOULDER|ELBOW|WRIST|HIP|KNEE|ANKLE|^NECK$|^HEAD$")


@functools.lru_cache(None)
def builds():
    """[(number of the build, whether it is a woman's, where its joints are)]"""
    with open(os.path.join(LISTS, "wardrobe-bodies.json"), encoding="utf-8") as file:
        ends = {one["end"]: int(number) for number, one in json.load(file).items()}
    paths = {os.path.basename(path).upper()[:-4]: path for path in glob.glob(os.path.join(COOKED, "CHARACTER", "**", "DSHIRTTSHIRT*.UPK"), recursive=True)}
    shirts = [(ends.get(end, 0), Somebody(paths[name])) for name, end in SHIRTS.items() if name in paths]
    return [(number, shirt.is_woman(), shirt.rest_places()) for number, shirt in shirts]


def build(body):
    """Whose clothes fit: the build whose joints are where this body has them."""
    its = body.rest_places()
    def far(there):
        both = [name for name in its if name in there and JOINTS.search(name)]
        return np.sqrt(np.mean([((its[name] - there[name]) ** 2).sum() for name in both])) if len(both) > 8 else 1e9
    best = min((far(there), number) for number, woman, there in builds() if woman == body.is_woman())
    if best[0] > 16:
        raise LookupError("no build is like that")
    return best[1]


def files():
    return {os.path.basename(path).upper()[:-4]: path for path in glob.glob(os.path.join(COOKED, "CHARACTER", "NPC", "**", "*.UPK"), recursive=True)}


def pictures(package, thing):
    """The pictures of a material, by what they are for, and the material it is a kind of."""
    if thing is None or thing.kind != "MaterialInstanceConstant":
        return {}, ""
    values = package.values(thing)
    many, at, end = values.get("TextureParameterValues", (0, 0, 0))
    told = {}
    for _ in range(many):
        one, at = package.tagged(at, end)
        told[str(one.get("ParameterName")).upper().replace("_", " ").replace(" ", "")] = one.get("ParameterValue")
    parent = values.get("Parent")
    return told, parent.name.upper() if parent is not None else ""


def material(body):
    """(the body's material, its colours, what shines, the parts that are hair). Nothing if it has more than one picture: a cover lies over all of it."""
    package, thing = body.package, body.thing
    _, at = package.tagged(thing.at + 4, thing.at + thing.size)
    many = struct.unpack_from("<i", package.data, at + 28)[0]
    worn = [package.refer(number) for number in struct.unpack_from("<%di" % many, package.data, at + 32)]
    counts = collections.Counter(face[3] for face in body.mesh()[3])
    first = counts.most_common(1)[0][0]
    told, parent = pictures(package, worn[first])
    colours, effects = told.get("DIFBASETEX"), told.get("FXTEX")
    if colours is None or effects is None or parent not in PARENTS:
        raise LookupError("no material of that sort (%s)" % parent)
    hair = set()
    for part, size in counts.items():
        if part == first:
            continue
        other, kind = pictures(package, worn[part])
        its = other.get("DIFBASETEX") or other.get("DIFFUSETEX")
        if its is not None and its.name != colours.name and size > 0.04 * sum(counts.values()):
            raise LookupError("more than one picture")
        if "HAIR" in kind or "HAIR" in worn[part].name.upper() if worn[part] is not None else False:
            hair.add(part)
    third = told.get("OPACITYTEX") if PARENTS[parent] else None
    if PARENTS[parent] and getattr(third, "kind", "") != "Texture2D" or colours.kind != "Texture2D" or effects.kind != "Texture2D":
        raise LookupError("its pictures are in another package")
    return worn[first].name, colours, effects, third, hair


def make(job):
    number, model, name, path, out, sheet, known = job
    try:
        body = Somebody(path)
        package, fits = body.package, build(body)
        try:
            if not known:
                raise LookupError("not well known")
            if os.path.basename(path).upper()[7:-4] not in SAFE:
                raise LookupError("not tried in the game")
            called, colours, effects, third, hair = material(body)
            called = called, fits
        except LookupError as why:
            # Styles go on over what it wears.
            return number, name, str(why), ("", fits)
        if not out:
            return number, name, "", called
        olds = [colours, effects] + ([third] if third is not None else [])
        d, fx, *rest = (textures.picture(package, one, 1024) for one in olds)
        made, at, there = repaint(body, d, fx, rest[0] if rest else None, hair, name)
        new = made[0]
        target = os.path.join(out, "DCGAME", "COOKEDPC", "CHARACTER", "REBIRTH", NAME + os.path.basename(path).upper()[7:])
        custom_hero.rewrite(path, target, {one.name.upper(): lambda thing, spot, picture=picture: custom_hero.picture_bytes(package, thing, picture, spot) for one, picture in zip(olds, made)})
        if sheet:
            views = []
            for picture in (d.convert("RGB"), new):
                spots, ink = at[..., :3][there], np.asarray(picture)[there]
                for side in (1, -1):
                    view = np.full((420, 240, 3), 235, "u1")
                    order = np.argsort(-spots[:, sheet[0]] * side)
                    flat = spots[order]
                    x = (flat[:, sheet[1]] * side - (flat[:, sheet[1]] * side).mean()) * 1.9 + 120
                    y = 410 - (flat[:, 2] - spots[:, 2].min()) * 1.95
                    ok = (x >= 0) & (x < 240) & (y >= 0) & (y < 420)
                    view[y[ok].astype(int), x[ok].astype(int)] = ink[order][ok]
                    views.append(view)
            return number, name, np.concatenate(views[2:], 1), called
        return number, name, "", called
    except Exception as why:
        return number, name, "%s: %s" % (type(why).__name__, why), None


def main():
    out, words = sys.argv[1] if sys.argv[1] != "list" else "", [word.lower() for word in sys.argv[2:] if word not in ("sheet", "list")]
    sheet, told = "sheet" in sys.argv[2:], "list" in sys.argv[1:]
    there, jobs, models = files(), {}, collections.defaultdict(list)
    for number, model, name, *known in sorted(who(told), key=lambda one: one[3:] == (False,)):
        file = model.split(".")[0].upper()
        if file in there and (not words or name.lower() in words):
            models[file].append(number)
            jobs.setdefault(file, (number, model, name, there[file], out, (1, 0) if sheet else None, known != [False]))
    done, lines = [], {}
    for cache in ("NPC", "Character", "CHARACTERSPECULAR") if out else ():
        textures.index(cache)
    # What is packed for friends is what this process reads and needs, not its helpers: `crew_extras.py` asks for none of them.
    with concurrent.futures.ProcessPoolExecutor(3) as pool:
        for file, (number, name, said, called) in zip(jobs, (map if os.environ.get("REBIRTH_ALONE") else pool.map)(make, jobs.values())):
            if called:
                if called[0]:
                    done.append((name, said))
                lines.update((one, (called[0] and "%s.%s" % (NAME + file[7:], called[0]), called[1])) for one in models[file])
            elif words or told:
                print(number, name, said)
    print("%d of %d characters without their suits" % (len(done), len(jobs)))
    if told:
        with open(os.path.join(LISTS, "bare.json"), "w", encoding="utf-8", newline="\n") as file:
            file.write("{\n%s\n}\n" % ",\n".join(' "%d": ["%s", %d]' % (number, *one) for number, one in sorted(lines.items())))
    if sheet:
        many = 6
        for part in range(0, len(done), 30):
            rows = [one[1] for one in done[part:part + 30]]
            rows += [np.full_like(rows[0], 235)] * (-len(rows) % many)
            Image.fromarray(np.concatenate([np.concatenate(rows[n:n + many], 1) for n in range(0, len(rows), many)], 0)).save(os.path.join(out, "sheet%d.png" % (part // 30)))
            print(part // 30, [one[0] for one in done[part:part + 30]])


if __name__ == "__main__":
    main()
