"""What is above the sky (rebirth/crates/ingame/src/space.rs): stars, a galaxy, a nebula and the moon around, and the Earth below.

    python tools/space.py [CONTENT-FOLDER]      usually %APPDATA%/dcuo-rebirth/content; writes SPACE.DDS and EARTH.DDS into its folder VFX

All of it is put together from DCUO's own pictures on this computer (tools/textures.py), and stays here.
"""
import glob
import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from boss_vfx import write  # noqa: E402
from package import COOKED, Package  # noqa: E402
from textures import picture  # noqa: E402

WIDE, HIGH = 4096, 2048


def taken(file, name):
    package = Package(glob.glob(os.path.join(COOKED, "**", file), recursive=True)[0])
    return picture(package, next(thing for thing in package.objects if thing.kind == "Texture2D" and thing.name.upper() == name)).convert("RGB")


def put(sky, image, turn, up, size, roll=0, bright=1.0):
    """Lays a picture onto the sky around: in the middle of it that way (degrees), so many degrees large, adding its light."""
    v, u = np.mgrid[0:HIGH, 0:WIDE].astype("f4")
    a, e = (u + 0.5) / WIDE * math.tau - math.pi, math.pi / 2 - (v + 0.5) / HIGH * math.pi
    ray = np.stack([np.cos(e) * np.cos(a), np.cos(e) * np.sin(a), np.sin(e)], 2)
    t, h = math.radians(turn), math.radians(up)
    ahead = np.array([math.cos(h) * math.cos(t), math.cos(h) * math.sin(t), math.sin(h)], "f4")
    right = np.array([-math.sin(t), math.cos(t), 0], "f4")
    over = np.cross(ahead, right)
    depth = ray @ ahead
    x, y, half = (ray @ right) / np.maximum(depth, 1e-3), (ray @ over) / np.maximum(depth, 1e-3), math.tan(math.radians(size) / 2)
    s, c = math.sin(math.radians(roll)), math.cos(math.radians(roll))
    x, y = (x * c - y * s) / half, (x * s + y * c) / half
    inside = (depth > 0.05) & (np.abs(x) < 1) & (np.abs(y) < 1)
    pixels = np.asarray(image, "f4") / 255
    px, py = ((x[inside] * 0.5 + 0.5) * (pixels.shape[1] - 1)).astype(int), ((0.5 - y[inside] * 0.5) * (pixels.shape[0] - 1)).astype(int)
    edge = np.clip((1 - np.maximum(np.abs(x[inside]), np.abs(y[inside]))) * 8, 0, 1)[:, None]
    sky[inside] = np.maximum(sky[inside], pixels[py, px] * bright * edge)


def space():
    haze = taken("DEPRPHDT0771.UPK", "ETEXHDTCUS0269_SPACE_D").filter(ImageFilter.MedianFilter(9)).filter(ImageFilter.GaussianBlur(6))
    # Only its colours, large and faint, and the same on both sides of the seam.
    half = haze.resize((WIDE // 2, HIGH), Image.BICUBIC)
    both = Image.new("RGB", (WIDE, HIGH))
    both.paste(half, (0, 0))
    both.paste(half.transpose(Image.FLIP_LEFT_RIGHT), (WIDE // 2, 0))
    sky = np.clip((np.asarray(both, "f4") / 255 - 0.07) * 0.75, 0, 1)
    dice = np.random.default_rng(11)
    stars = Image.new("RGB", (WIDE, HIGH))
    pen = ImageDraw.Draw(stars)
    for _ in range(9000):
        z, a, m = dice.uniform(-1, 1), dice.uniform(0, 1), dice.random() ** 7
        x, y = a * WIDE, math.acos(z) / math.pi * HIGH
        tint = dice.choice([(255, 255, 255), (190, 214, 255), (255, 226, 190), (170, 196, 255)])
        shade = 0.22 + 0.78 * min(1, m * 3 + dice.random() * 0.5)
        # Near the top and the bottom of the picture everything is drawn out sideways.
        r = 0.55 + 1.7 * m
        wide = r / max(0.12, math.sqrt(1 - z * z))
        pen.ellipse((x - wide, y - r, x + wide, y + r), fill=tuple(int(part * shade) for part in tint))
    glow = np.asarray(stars.filter(ImageFilter.GaussianBlur(2.2)), "f4") / 255
    sky = np.maximum(sky, np.asarray(stars, "f4") / 255) + 0.8 * glow
    put(sky, taken("MPYR0317.MAP", "ETEXPYRCUS0621_SPACE_NEBULA_D"), -20, 36, 84, 12, 1.0)
    put(sky, taken("DEPRPHDT0745.UPK", "ETEXPYRCUS0493_GALAXY_DIFF"), 128, 42, 46, -25, 0.95)
    # The moon, cut out of its clouds: only its upper half is clear, and a crescent of DCUO's goes over it.
    put(sky, taken("MADV145.MAP", "DETEXCTY0114_STARS_MOON_D"), -112, 27, 13, 0, 1.0)
    return np.dstack([np.clip(sky, 0, 1), np.ones((HIGH, WIDE), "f4")])


def earth():
    day = taken("MPYR0266_SKYDOME.MAP", "ETEXJLACUS0103_CSA_CONTINENT_FLIP_D").transpose(Image.FLIP_LEFT_RIGHT)
    night = taken("MPYR0266_SKYDOME.MAP", "ETEXJLACUS0103_CSA_CONTINENT_NIGHT_FLIP_D").transpose(Image.FLIP_LEFT_RIGHT)
    lights = np.asarray(night, "f4") / 255
    # Its lights are yellow; the blue of the land at night is none.
    lights = np.clip(np.minimum(lights[..., 0], lights[..., 1]) * 1.5, 0, 1)
    return np.dstack([np.asarray(day, "f4") / 255, lights])


def main():
    content = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.environ["APPDATA"], "dcuo-rebirth", "content")
    folder = os.path.join(content, "VFX")
    os.makedirs(folder, exist_ok=True)
    print("SPACE %.1f MB, EARTH %.1f MB in %s" % (write(os.path.join(folder, "SPACE.DDS"), space()) / 1e6, write(os.path.join(folder, "EARTH.DDS"), earth()) / 1e6, folder))


if __name__ == "__main__":
    main()
