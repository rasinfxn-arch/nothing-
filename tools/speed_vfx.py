"""Draws the lightning of Speed Force (rebirth/crates/ingame/src/force.rs): FLASH.DDS in red and yellow, and TRAIL.DDS, the same in blue, for the
trail behind the hero. Everything is drawn here, nothing comes from DCUO or from a pack, so every computer draws its own (tools/make.py).

    python speed_vfx.py OUT-FOLDER

Both 1024 x 1024, DXT5, 4 x 4 cells of 256. They have their colours in them, so they are drawn with paint 0 and colour [1, 1, 1].
  row 0: lightning ring, four moments     row 1: bolt from top to bottom, four of them
  row 2: burst of arcs from the middle, two; swirl of arcs, two     row 3: speed streaks from left to right, four of them
"""
import io
import math
import os
import struct
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

S, UP = 512, 2
B = S * UP


def path(dice, points, rough, times=6):
    """A line with ever smaller kinks."""
    p = np.asarray(points, "f8")
    for _ in range(times):
        step = p[1:] - p[:-1]
        side = np.stack([-step[:, 1], step[:, 0]], 1)
        mid = (p[1:] + p[:-1]) / 2 + side * dice.normal(0, rough, (len(step), 1))
        out = np.empty((len(p) + len(mid), 2))
        out[0::2], out[1::2] = p, mid
        p = out
    return p


def light(strokes):
    """The strokes with the glow around them. Each: points, width, brightness."""
    core = Image.new("L", (B, B), 0)
    pen = ImageDraw.Draw(core)
    for points, wide, bright in sorted(strokes, key=lambda s: s[2]):
        pen.line([tuple(p) for p in points], fill=int(255 * bright), width=max(1, int(round(wide * UP))), joint="curve")
    blur = lambda r: np.asarray(core.filter(ImageFilter.GaussianBlur(r * UP)), "f4") / 255  # noqa: E731
    out = np.clip(blur(0.6) * 1.1 + blur(4) * 0.9 + blur(14) * 0.8, 0, 1)
    out = np.asarray(Image.fromarray((out * 255).astype("u1")).resize((S, S), Image.LANCZOS), "f4") / 255
    # Nothing at the edge of a cell, or its neighbour would show.
    n = np.arange(S)
    near = np.clip(np.minimum(n, n[::-1]) / 22, 0, 1)
    return out * np.minimum.outer(near, near)


def polar(r, t):
    return np.stack([B / 2 + r * np.cos(t), B / 2 + r * np.sin(t)], 1)


def ring(seed):
    dice = np.random.default_rng(seed)
    strokes = []
    for k in range(6):
        t = np.linspace(0, math.tau, 26)[:-1] + dice.uniform(0, 1)
        r = B * (0.30 + 0.022 * k) * (1 + dice.normal(0, 0.035, 25))
        p = path(dice, np.concatenate([polar(r, t), polar(r, t)[:1]]), 0.13, 4)
        strokes.append((p, [4.5, 3, 2.2, 1.6, 1.2, 1][k], [1, .9, .75, .65, .5, .45][k]))
    for _ in range(9):
        t, r = dice.uniform(0, math.tau), B * 0.36
        ends = polar(np.array([r, r + B * dice.uniform(0.04, 0.09)]), np.array([t, t + dice.uniform(-0.4, 0.4)]))
        strokes.append((path(dice, ends, 0.2, 5), 1.3, 0.6))
    return light(strokes)


def bolt(seed):
    dice = np.random.default_rng(seed)
    y = np.linspace(0.05, 0.95, 7) * B
    x = B / 2 + dice.normal(0, 0.055, 7) * B
    x[0] = x[-1] = B / 2
    main = path(dice, np.stack([x, y], 1), 0.14)
    strokes = [(main, 5, 1.0), (path(dice, np.stack([x + dice.normal(0, 0.012, 7) * B, y], 1), 0.16), 1.6, 0.6)]
    for _ in range(7):
        at = main[int(dice.uniform(0.1, 0.8) * len(main))]
        to = at + np.array([dice.choice((-1, 1)) * dice.uniform(0.08, 0.24), dice.uniform(0.06, 0.2)]) * B
        strokes.append((path(dice, [at, to], 0.17, 5), 1.7, 0.6))
    return light(strokes)


def burst(seed):
    dice = np.random.default_rng(seed)
    strokes = []
    for k in range(20):
        t = (k + dice.uniform(-0.4, 0.4)) * math.tau / 20
        long = B * dice.uniform(0.2, 0.44)
        p = path(dice, polar(np.array([4., long]), np.array([t, t])), 0.15)
        strokes += [(p[:len(p) // 2], 3.6, 1.0), (p, 1.5, 0.75)]
    return light(strokes)


def swirl(seed):
    dice = np.random.default_rng(seed)
    strokes = []
    for k in range(9):
        t = np.linspace(0, dice.uniform(1.8, 2.8), 14) + k * math.tau / 9
        r = B * np.linspace(0.07, dice.uniform(0.36, 0.44), 14)
        p = path(dice, polar(r, t), 0.12, 4)
        strokes += [(p, 1.8, 0.7), (p[:len(p) * 2 // 3], 3.4, 1.0)]
    return light(strokes)


def streaks(seed):
    dice = np.random.default_rng(seed)
    y, x = np.mgrid[0:S, 0:S].astype("f4") / S
    out = np.zeros((S, S), "f4")
    for _ in range(46):
        at, thick, start = dice.normal(0.5, 0.14), dice.uniform(0.0012, 0.007), dice.uniform(0.03, 0.4)
        end = start + dice.uniform(0.3, 0.57)
        along = np.clip((x - start) / (end - start), 0, 1)
        out += dice.uniform(0.25, 0.9) * np.exp(-((y - at) / thick) ** 2) * (along ** 1.6) * np.clip((end - x) / 0.03, 0, 1)
    out += 0.28 * np.exp(-((y - 0.5) / 0.13) ** 2) * np.sin(np.clip(x, 0, 1) * math.pi) ** 1.5
    near = np.clip(np.minimum(x, 1 - x) / 0.04, 0, 1) * np.clip(np.minimum(y, 1 - y) / 0.06, 0, 1)
    return np.clip(out, 0, 1) * near


def main():
    cells = [ring(n) for n in range(4)] + [bolt(10 + n) for n in range(4)] + [burst(20), burst(21), swirl(30), swirl(31)] + [streaks(40 + n) for n in range(4)]
    sheet = np.concatenate([np.concatenate(cells[n:n + 4], 1) for n in range(0, 16, 4)], 0)
    os.makedirs(sys.argv[1], exist_ok=True)
    # Red and yellow: the brighter, the hotter. The red around it is kept up, or nobody would see it.
    red = np.clip(sheet, 0, 1) ** 0.8
    fire = np.stack([np.interp(sheet, HEAT, [row[n] for row in COLOURS]) for n in range(3)], 2)
    write("FLASH", fire, red)
    # Blue, as light on a dark picture: the brighter, the whiter. The colour is taken apart into how bright and which.
    blue = np.clip(sheet[..., None] * np.array([0.42, 0.78, 1.2], "f4") + sheet[..., None] ** 3 * 0.8, 0, 1)
    strong = np.clip(blue.max(2), 0, 1)
    hue = np.where(strong[..., None] > 0.004, blue / np.maximum(strong[..., None], 0.004), np.array([0.35, 0.65, 1.0]))
    write("TRAIL", hue, strong)


HEAT = [0.0, 0.12, 0.35, 0.65, 0.88, 1.0]
COLOURS = [(1, .08, .01), (1, .16, .02), (1, .36, .04), (1, .66, .10), (1, .86, .32), (1, .97, .74)]


def write(name, rgb, thick):
    a = np.dstack([rgb, thick])
    picture = Image.fromarray((np.clip(a, 0, 1) * 255).round().astype("u1"), "RGBA")
    head, body = None, b""
    # Drawn twice as large, so the largest is the picture made smaller once.
    for level in range(1, 5):
        out = io.BytesIO()
        picture.resize((2048 >> level,) * 2, Image.BOX).save(out, "DDS", pixel_format="DXT5")
        data = out.getvalue()
        head = head or bytearray(data[:128])
        body += data[128:]
    assert head[84:88] == b"DXT5"
    struct.pack_into("<I", head, 28, 4)
    with open(os.path.join(sys.argv[1], name + ".DDS"), "wb") as file:
        file.write(bytes(head) + body)


if __name__ == "__main__":
    main()
