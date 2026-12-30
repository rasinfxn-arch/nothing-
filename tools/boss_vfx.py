"""The pictures a boss fight burns, smokes and strikes with (rebirth/crates/ingame/src/sprites.rs).

    python tools/boss_vfx.py [CONTENT-FOLDER [SHEET ...]]      usually %APPDATA%/dcuo-rebirth/content; writes its folder VFX

They come out of the player's own effect packs from Fab (Free Fire, Zap and Wind by Vefects, MixedVFX, FreeFlameFx, Free Stylized Laser Beam), taken out of
Unreal by tools/unreal_textures.py. They stay on this computer: the packs must not be passed on, and without them there are simply
no such effects.
"""
import io
import math
import os
import struct
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

Image.MAX_IMAGE_PIXELS = None
FROM = os.environ.get("TEX_OUT", os.path.expanduser(r"~\rebirth-build\vfx-out"))
# The same for FreeStylizedLaserBeamVFX.
BEAMS = os.environ.get("TEX_BEAMS", FROM + "2")


def grey(name, size=None):
    """How bright a picture is, 0 to 1."""
    picture = Image.open(os.path.join(FROM, name + ".png")).convert("RGB")
    if size:
        picture = picture.resize(size, Image.LANCZOS)
    return np.asarray(picture, "f4").max(2) / 255


def shape(bright, body=0.55):
    """A white thing as thick as it is bright, that keeps some of its folds."""
    white = body + (1 - body) * bright
    return np.dstack([white, white, white, bright])


def quarter(name, n, size, mask=None):
    """One of the four things on a picture, seen through its own or another picture's thickness."""
    whole = np.asarray(Image.open(os.path.join(FROM, name + ".png")).convert("RGBA"), "f4") / 255
    if mask:
        whole = np.dstack([whole[..., :3], np.asarray(Image.open(os.path.join(FROM, mask + ".png")).convert("RGB").resize(whole.shape[1::-1]), "f4").max(2) / 255])
    h, w = whole.shape[0] // 2, whole.shape[1] // 2
    part = whole[n // 2 * h:n // 2 * h + h, n % 2 * w:n % 2 * w + w]
    ys, xs = np.nonzero(part[..., 3] > 0.05)
    part = part[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
    # In the middle of a square, with nothing at its edge.
    side = int(max(part.shape[:2]) * 1.08)
    square = np.zeros((side, side, 4), "f4")
    top, left = (side - part.shape[0]) // 2, (side - part.shape[1]) // 2
    square[top:top + part.shape[0], left:left + part.shape[1]] = part
    return np.asarray(Image.fromarray((square * 255).astype("u1"), "RGBA").resize((size, size), Image.LANCZOS), "f4") / 255


def rock(seed, size):
    """A broken piece of stone: a few flat sides, each with its own light, and sharp corners."""
    dice = np.random.default_rng(seed)
    y, x = np.mgrid[-1:1:size * 1j, -1:1:size * 1j].astype("f4")
    # As many cuts as it has corners, each at its own distance.
    many = int(dice.integers(6, 9))
    turns = (np.arange(many) + dice.uniform(-0.32, 0.32, many)) * math.tau / many
    outside = np.max([x * math.cos(t) + y * math.sin(t) - dice.uniform(0.42, 0.86) for t in turns], 0)
    solid = np.clip(-outside * size / 5, 0, 1)
    # Its sides: whichever plane is highest there.
    planes = []
    for n in range(9):
        t, lean = dice.uniform(0, math.tau), dice.uniform(0.25, 1.3)
        planes.append((dice.uniform(0.35, 0.62) - lean * (x * math.cos(t) + y * math.sin(t)) * 0.9, 0.5 + 0.5 * (math.cos(t + 2.2) * lean / 1.3)))
    height = np.stack([plane[0] for plane in planes])
    side = np.array([plane[1] for plane in planes], "f4")[np.argmin(height, 0)]
    two = np.sort(height, 0)
    edge = np.clip(1 - (two[1] - two[0]) * 26, 0, 1)
    grain = 0.78 + 0.44 * (grey("T_VFX_Noise_07", (size, size)) - 0.3)
    tone = np.clip((0.16 + 0.78 * side) * grain + 0.22 * edge, 0, 1)
    return np.dstack([tone, tone, tone, solid])


def parts():
    """Four by four things of 512 dots: smoke, dust, a gust of dust, ashes; a burst of light, a ring, a glow, thick smoke; four
    leaves; four stones."""
    size = 512
    out = np.zeros((4 * size, 4 * size, 4), "f4")
    edge = np.clip(np.minimum.outer(np.minimum(np.arange(size), np.arange(size)[::-1]), np.minimum(np.arange(size), np.arange(size)[::-1])) / 14, 0, 1)
    y, x = np.mgrid[-1:1:size * 1j, -1:1:size * 1j]
    r = np.hypot(x, y)
    ring = np.exp(-((r - 0.86) / 0.045) ** 2) + 0.35 * np.clip(r / 0.86, 0, 1) ** 5 * (r < 0.86)
    things = [shape(grey(name, (size, size))) for name in ("T_VFX_Smoke_01", "T_VFX_Dust_01", "T_VFX_Directional_Dust_01", "T_VFX_Ashes_01", "T_VFX_Scorch_Mark_01")]
    things += [shape(np.clip(ring, 0, 1)), shape(np.clip(1 - r, 0, 1) ** 2.2, 1.0), shape(np.clip(grey("T_Smoke_01", (size, size)) * 2.1, 0, 1))]
    things += [quarter("T_VFX_Wind_Debris_Leaves_Color_01_HD", n, size, "T_VFX_Wind_Debris_Leaves_Color_01_HD_Mask") for n in range(4)]
    things += [rock(n + 40, size) for n in range(4)]
    for n, thing in enumerate(things):
        thing = thing.copy()
        thing[..., 3] *= edge
        out[n // 4 * size:n // 4 * size + size, n % 4 * size:n % 4 * size + size] = thing
    return out


def flames():
    """Eight by eight moments of a standing flame."""
    bright = grey("T_Fire_01")
    return np.dstack([bright, bright, bright, bright])


def burst():
    """Eight by eight moments of a ball of fire, cut to where it is."""
    whole = Image.open(os.path.join(FROM, "T_Flame_4.png")).convert("RGBA").resize((4096, 4096), Image.LANCZOS)
    whole = np.asarray(whole, "f4") / 255
    cells = whole.reshape(8, 512, 8, 512, 4).transpose(0, 2, 1, 3, 4)
    where = cells[..., 3].max((0, 1))
    ys, xs = np.nonzero(where > 0.06)
    middle, half = ((ys.min() + ys.max()) // 2, (xs.min() + xs.max()) // 2), max(np.ptp(ys), np.ptp(xs)) // 2 + 4
    y, x = max(middle[0] - half, 0), max(middle[1] - half, 0)
    out = np.zeros((2048, 2048, 4), "f4")
    for k in range(8):
        for i in range(8):
            cell = cells[k, i, y:y + 2 * half, x:x + 2 * half]
            out[k * 256:k * 256 + 256, i * 256:i * 256 + 256] = np.asarray(Image.fromarray((cell * 255).astype("u1"), "RGBA").resize((256, 256), Image.LANCZOS), "f4") / 255
    return out


def shots():
    """What is shot, thrown and gathered (rebirth/crates/ingame/src/shots.rs): four streams that go on for ever sideways, each twice
    beside itself: fire, silk, lightning, and a plain glow. Below them four by two things: a star of sparks, a flare, a curl of light, a
    ball of energy; a ring, a whirl, a shield, and the head of something that flies."""
    beam = lambda name, size: np.asarray(Image.open(os.path.join(BEAMS, name + ".png")).convert("RGB").resize(size, Image.LANCZOS), "f4").max(2) / 255
    out = np.zeros((2048, 2048, 4), "f4")
    v = np.linspace(-1, 1, 256)[:, None]
    fades = np.clip((1 - np.abs(v)) / 0.25, 0, 1)
    fire = beam("T_FirePilar", (1024, 420))[82:338]
    silk = beam("1645813f-1909-4940-91e3-45188a8afdff", (1024, 256)) ** 0.9
    webs = np.clip(beam("T_NoiseLight_02", (1024, 512))[128:384] * 1.7, 0, 1) * np.exp(-(v / 0.42) ** 2) + 0.25 * np.exp(-(v / 0.16) ** 2)
    plain = np.exp(-(v / 0.30) ** 2) * (0.82 + 0.18 * grey("T_Trail_03", (1024, 256)))
    for n, row in enumerate((fire, silk, webs, plain)):
        row = np.clip(row * fades, 0, 1)
        out[n * 256:n * 256 + 256] = np.tile(shape(row, 0.35 if n != 3 else 1.0), (1, 2, 1))
    size = 512
    y, x = np.mgrid[-1:1:size * 1j, -1:1:size * 1j]
    r, turn = np.hypot(x, y), np.arctan2(y, x)
    net, cells = beam("T_NoiseLight_03", (size, size)), beam("T_NoiseLight_05", (size, size))
    ball = np.clip(1 - (r / 0.80) ** 6, 0, 1) * (0.35 + 0.9 * net * (0.4 + r)) + 0.9 * np.exp(-(r / 0.34) ** 2) + 0.35 * np.clip(1 - r, 0, 1)
    ring = np.exp(-((r - 0.80) / 0.035) ** 2) + 0.55 * np.exp(-((r - 0.80) / 0.11) ** 2) * (0.3 + net) + 0.12 * (r < 0.8) * r ** 3
    whirl = np.clip(np.sin(turn * 3 + 9 * np.sqrt(r + 0.02)) * 0.5 + 0.5, 0, 1) ** 2.4 * np.clip(1 - r, 0, 1) ** 0.7 * (0.5 + 0.8 * net) + 0.8 * np.exp(-(r / 0.16) ** 2)
    shield = np.clip((r / 0.90) ** 5, 0, 1) * (r < 0.93) * (0.55 + 0.45 * cells) + 0.13 * (r < 0.93) * (1 - cells) ** 2 + 0.6 * np.exp(-((r - 0.91) / 0.02) ** 2)
    # It flies to the right: round before, drawn out behind.
    head = np.exp(-(np.hypot(np.where(x > 0.35, (x - 0.35) * 2.2, (x - 0.35) * 0.55), y * 2.6) / 0.42) ** 2) * (0.75 + 0.5 * net)
    edge = np.clip(np.minimum(1 - np.abs(x), 1 - np.abs(y)) / 0.05, 0, 1)
    things = [beam("T_Spark_1", (size, size)), grey("T_Flare", (size, size)), np.clip(beam("T_SpiralArrow_01", (size, size)) * 1.3, 0, 1), ball, ring, whirl, shield, head]
    for n, thing in enumerate(things):
        top, left = 1024 + n // 4 * size, n % 4 * size
        out[top:top + size, left:left + size] = shape(np.clip(thing * edge, 0, 1), 0.5)
    return out


def bolts():
    """Four strokes of lightning beside each other, with the light around them."""
    core, around = grey("T_VFX_Zap_Lightning_01", (1024, 1024)), grey("T_VFX_Zap_Lightning_01_BG", (1024, 1024))
    bright = np.clip(np.maximum(core * 1.3, around * 0.42), 0, 1)
    return np.dstack([bright, bright, bright, np.clip(np.maximum(core, around * 0.8), 0, 1)])


def crack(seed, size=1024):
    """The ground where something heavy came down, seen from above: (the crack itself, the glow in it). Drawn, not taken from anywhere:
    slabs that broke apart, small ones where it hit and large ones around, and long cracks out of there."""
    dice = np.random.default_rng(seed)
    y, x = np.mgrid[-1:1:size * 1j, -1:1:size * 1j].astype("f4")
    rough = np.tile(grey("T_VFX_Noise_07", (512, 512)), (2, 2))[:size, :size]
    fine = np.tile(grey("T_VFX_Noise_01", (256, 256)), (4, 4))[:size, :size]
    # Nothing breaks along a ruler.
    wx, wy = x + 0.030 * (rough - 0.5) + 0.012 * (fine - 0.5), y + 0.030 * (np.roll(rough, 211, 0) - 0.5) + 0.012 * (np.roll(fine, 97, 1) - 0.5)
    turn, far = dice.uniform(0, math.tau, 150), 0.04 + 1.15 * dice.uniform(0, 1, 150) ** 1.45
    first, second, which = np.full((size, size), 9.0, "f4"), np.full((size, size), 9.0, "f4"), np.zeros((size, size), int)
    for n, (px, py) in enumerate(zip(far * np.cos(turn), far * np.sin(turn))):
        d = np.hypot(wx - px, wy - py)
        nearer = d < first
        second = np.where(nearer, first, np.minimum(second, d))
        which[nearer] = n
        first = np.where(nearer, d, first)
    r, way = np.hypot(x, y), np.arctan2(y, x)
    # Where it still broke: further in some ways than in others.
    reach = 0.60 + sum(dice.uniform(0.02, 0.10) * np.sin(k * way + dice.uniform(0, 6)) for k in (2, 3, 5, 7)) + 0.22 * (rough - 0.5)
    broke = np.clip((reach - r) / 0.16, 0, 1)
    gap = (0.020 * (1 - 0.72 * np.clip(r / 0.75, 0, 1))) * (0.45 + 1.1 * np.tile(fine, 1)) * broke
    slabs = np.clip(1.4 - (second - first) / np.maximum(gap, 1e-4), 0, 1) * (gap > 0.0012)
    # The long ones, with sharp kinks.
    long_ = Image.new("L", (2 * size, 2 * size), 0)
    pen = ImageDraw.Draw(long_)
    many = 9
    for n in range(many):
        at, to, px, py = 0.10, (n + dice.uniform(-0.32, 0.32)) * math.tau / many, size, size
        ends, wide = dice.uniform(0.66, 0.97), dice.uniform(15, 25)
        while at < ends:
            at += dice.uniform(0.025, 0.075)
            to += dice.uniform(-0.13, 0.13)
            nx, ny = size + size * at * math.cos(to), size + size * at * math.sin(to)
            thick = max(1.5, wide * max(0.0, 1 - at / ends) ** 0.8)
            pen.line((px, py, nx, ny), fill=255, width=int(thick))
            if dice.random() < 0.38:
                side, long = to + dice.choice((-1, 1)) * dice.uniform(0.6, 1.2), dice.uniform(0.05, 0.17) * size
                mx, my = nx + 0.5 * long * math.cos(side), ny + 0.5 * long * math.sin(side)
                pen.line((nx, ny, mx, my), fill=255, width=max(1, int(0.55 * thick)))
                side += dice.uniform(-0.6, 0.6)
                pen.line((mx, my, mx + 0.5 * long * math.cos(side), my + 0.5 * long * math.sin(side)), fill=230, width=max(1, int(0.3 * thick)))
            px, py = nx, ny
    long_ = np.asarray(long_.resize((size, size), Image.LANCZOS), "f4") / 255
    mask = np.clip(np.maximum(slabs, long_), 0, 1)
    blur = lambda what, much: np.asarray(Image.fromarray((np.clip(what, 0, 1) * 255).astype("u1")).filter(ImageFilter.GaussianBlur(much)), "f4") / 255  # noqa: E731
    # Every slab lies a little askew, so each takes the light in its own way; its edge towards the light is bright.
    tilt = dice.uniform(-1, 1, 150)[which] * broke * (1 - mask)
    lift = np.clip(np.roll(mask, (4, 4), (0, 1)) - mask, 0, 1)
    crushed = np.clip(1 - r / 0.30, 0, 1) ** 1.1 * (0.5 + 0.8 * rough)
    thick = np.clip(np.maximum.reduce([mask * 0.97, lift * 0.60, crushed * 0.85, np.abs(tilt) * 0.34, blur(mask, 8) * 0.50 * broke]), 0, 1) * np.clip((0.985 - r) * 9, 0, 1)
    tone = np.clip(0.03 + 0.80 * lift * (1 - mask) + np.clip(tilt, 0, 1) * 0.62 + 0.10 * rough * crushed, 0, 1)
    glow = np.clip((mask * 0.85 + blur(mask, 5) * 0.45 + blur(mask, 22) * 0.25 + 0.3 * crushed) * np.clip(1.15 - r * 1.35, 0, 1) ** 1.3, 0, 1)
    return np.dstack([tone, tone * 0.97, tone * 0.92, thick]), np.dstack([glow, glow, glow, glow])


def cracks():
    """Two of them, and below each the glow in it."""
    (one, light), (two, bright) = crack(5), crack(21)
    return np.concatenate([np.concatenate([one, two], 1), np.concatenate([light, bright], 1)], 0)


def write(path, picture, levels=5):
    """As a DDS with the card's own packing, and a few smaller ones of it for when it is far away."""
    picture = Image.fromarray((np.clip(picture, 0, 1) * 255).round().astype("u1"), "RGBA")
    head, body = None, b""
    for level in range(levels):
        small = picture if level == 0 else picture.resize((picture.width >> level, picture.height >> level), Image.BOX)
        out = io.BytesIO()
        small.save(out, "DDS", pixel_format="DXT5")
        data = out.getvalue()
        if head is None:
            head = bytearray(data[:128])
            assert head[84:88] == b"DXT5", head[84:88]
        body += data[128:]
    struct.pack_into("<I", head, 28, levels)
    with open(path, "wb") as file:
        file.write(bytes(head) + body)
    return len(body) + 128


def main():
    content = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.environ["APPDATA"], "dcuo-rebirth", "content")
    folder = os.path.join(content, "VFX")
    os.makedirs(folder, exist_ok=True)
    sizes = {name: write(os.path.join(folder, name + ".DDS"), make()) for name, make in (("FLAMES", flames), ("BURST", burst), ("PARTS", parts), ("BOLTS", bolts), ("CRACKS", cracks), ("SHOTS", shots)) if not sys.argv[2:] or name in sys.argv[2:]}
    print("%s in %s" % (", ".join("%s %.1f MB" % (name, size / 1e6) for name, size in sizes.items()), folder))


if __name__ == "__main__":
    main()
