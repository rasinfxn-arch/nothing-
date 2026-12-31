"""Draws ENERGY.DDS: everything the energy power is made of. White, so that it takes any colour.

    python energy_vfx.py OUT-FOLDER KENNEY-FOLDER

2048 x 2048, DXT5, 4 x 4 cells of 512. The colour of a pixel says how HOT it is there (grey): the layer's shader makes the power's own
colour of what is warm, and white of what is hottest. How thick it is says how much of it there is. Most of it is drawn here; five cells
hold pictures of Kenney's Particle Pack 1.1 as well (kenney.nl, CC0 1.0: free for anything, also to pass on).

   0 blade      1 swing        2 crescent    3 star
   4 plasma     5 plasma too   6 beam        7 arcs        (6 and 7 repeat after half their length, from left to right)
   8 shock      9 dome        10 sigil      11 burst
  12 streak    13 glow        14 cloud      15 shard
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
Y, X = np.mgrid[0:B, 0:B].astype("f4")
U, V = (X + .5) / B, (Y + .5) / B              # 0..1
PX, PY = U * 2 - 1, V * 2 - 1                  # -1..1
R, T = np.hypot(PX, PY), np.arctan2(PY, PX)
KENNEY = sys.argv[2]


def soft(a, b, x):
    x = np.clip((x - a) / (b - a), 0, 1)
    return x * x * (3 - 2 * x)


def noise(seed, size, octaves=4, wrap=True):
    """Smooth noise 0..1 that repeats at the edges."""
    dice = np.random.default_rng(seed)
    out, all_ = np.zeros((B, B), "f4"), 0
    for o in range(octaves):
        n = size * 2 ** o
        g = dice.random((n, n)).astype("f4")
        g = np.pad(g, ((1, 2), (1, 2)), mode="wrap")
        im = Image.fromarray(g).resize(((n + 3) * (B // n), (n + 3) * (B // n)), Image.BICUBIC)
        at = B // n
        out += np.asarray(im)[at:at + B, at:at + B] * .5 ** o
        all_ += .5 ** o
    return np.clip(out / all_, 0, 1)


def ridge(n):
    """Thin bright veins where the noise crosses its middle."""
    return 1 - np.abs(n * 2 - 1)


def look(field, x, y):
    """Reads a field at other places (0..1), repeating."""
    x, y = (x % 1) * B, (y % 1) * B
    x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = x - x0, y - y0
    g = lambda a, b: field[b % B, a % B]  # noqa: E731
    return (g(x0, y0) * (1 - fx) + g(x0 + 1, y0) * fx) * (1 - fy) + (g(x0, y0 + 1) * (1 - fx) + g(x0 + 1, y0 + 1) * fx) * fy


def blur(a, r):
    a = np.asarray(a, "f4")
    top = max(float(a.max()), 1e-6)
    # Pillow blurs numbers of 8 bits only: twice, for the high and the low half of 16.
    n = np.clip(a / top * 65535, 0, 65535).astype("u4")
    f = lambda x: np.asarray(Image.fromarray(x.astype("u1")).filter(ImageFilter.GaussianBlur(r * UP)), "f4")  # noqa: E731
    return (f(n >> 8) * 256 + f(n & 255)) / 65535 * top


def path(dice, points, rough, times=6):
    p = np.asarray(points, "f8")
    for _ in range(times):
        step = p[1:] - p[:-1]
        side = np.stack([-step[:, 1], step[:, 0]], 1)
        mid = (p[1:] + p[:-1]) / 2 + side * dice.normal(0, rough, (len(step), 1))
        out = np.empty((len(p) + len(mid), 2))
        out[0::2], out[1::2] = p, mid
        p = out
    return p


def strokes(lines):
    """Each: points, width, brightness."""
    core = Image.new("L", (B, B), 0)
    pen = ImageDraw.Draw(core)
    for points, wide, bright in sorted(lines, key=lambda s: s[2]):
        pen.line([tuple(p) for p in points], fill=int(255 * min(bright, 1)), width=max(1, int(round(wide * UP))), joint="curve")
    return np.asarray(core, "f4") / 255


def glowing(core, near=4, far=16, much=(1., .8, .7)):
    return core * much[0] + blur(core, near) * much[1] * 2 + blur(core, far) * much[2] * 3


def kenney(name, turn=0, size=1.):
    im = Image.open(os.path.join(KENNEY, name + ".png")).convert("RGBA")
    a = Image.fromarray((np.asarray(im, "f4")[..., 3] * np.asarray(im, "f4")[..., 0] / 255).astype("u1"))
    n = int(B * size)
    a = a.resize((n, n), Image.BICUBIC).rotate(turn, Image.BICUBIC)
    out = Image.new("L", (B, B), 0)
    out.paste(a, ((B - n) // 2, (B - n) // 2))
    return np.asarray(out, "f4") / 255


def polar(r, t):
    return np.stack([B / 2 + r * np.cos(t), B / 2 + r * np.sin(t)], 1)


# ---- the cells: how much light there is, 0 to about 1.5; what is above 1 only gets hotter

N1, N2, N3 = noise(1, 4, 5), noise(2, 8, 5), noise(3, 8, 4)


def blade():
    """Its tip at the top, its root at the bottom. The whole width is some 34 cm, the solid part 9."""
    x = np.abs(PX)
    up = 1 - V                                                 # 0 root, 1 tip
    wide = .27 * (1 - np.clip((up - .55) / .43, 0, 1) ** 2.6) * (.80 + .20 * soft(0, .12, up))
    flow = look(N2, U * .35 + .1 * look(N1, U, V * .5), V * .55)
    edge = wide * (1 + .12 * (flow - .5))
    solid = soft(.02, -.02, x - edge)
    core = np.exp(-(x / (wide * .30 + 1e-3)) ** 2) * solid
    rim = np.exp(-((x - edge) / .022) ** 2) * (up < .975)
    veins = soft(.80, .99, ridge(look(N3, U * .8, V * .5))) * solid
    halo = np.exp(-np.maximum(x - edge, 0) / .13) * (1 - soft(.93, 1.0, up)) * .55
    licks = soft(.55, .95, ridge(look(N1, U * .9 + V * .3, V * 1.1))) * np.exp(-np.maximum(x - edge, 0) / .10) * soft(-.02, .02, x - edge) * .6
    out = core * 1.2 + solid * (.24 + .26 * flow) + rim * .75 + veins * .30 + halo + licks
    return out * soft(0, .06, up) * soft(1.0, .955, up)


def swing():
    """What a blade leaves behind: the blade is at the right, its tip at the top."""
    old = 1 - U
    tip = 1 - V
    lines = look(N2, U * .22, V * 2.6 + .05 * look(N1, U, V))
    fine = look(N3, U * .15 + .3, V * 5.2)
    fades = (1 - old) ** 1.5
    streaks = soft(.42 + .4 * old, .75 + .35 * old, lines) * .8 + soft(.5 + .35 * old, .85 + .2 * old, fine) * .55
    front = np.exp(-(old / .035) ** 2) * .7
    top = np.exp(-((tip - .90) / (.045 + .02 * old)) ** 2) * (1 - old) ** .9 * 1.05
    body = .62 * (1 - old) ** 1.15 * soft(0, .80, tip)
    out = (streaks * fades * soft(0, .35, tip) + front * soft(0, .2, tip) + top + body)
    return out * soft(1., .97, tip) * soft(0, .05, tip) * soft(0, .03, U) * soft(1., .985, U)


def crescent():
    """A cut that flies on: it goes to the right."""
    a = np.hypot(PX + .55, PY)
    b = np.hypot(PX + .92, PY * .90)
    outer = 1.32
    t = np.clip(np.abs(PY) / .93, 0, 1)
    ends = (1 - t ** 2.2)
    deep = np.maximum(.50 * ends, .02)                          # how thick it is there
    back = np.clip((outer - a) / deep, 0, 3)                    # 0 at its edge, 1 at its back
    lines = look(N2, V * 2.4 + .08 * N1, (outer - a) * .35)
    fine = look(N3, V * 4.5, (outer - a) * .22 + .3)
    edge = np.exp(-((a - outer) / .018) ** 2) * 1.35 + np.exp(-np.maximum(outer - a, 0) / .07) * (a < outer) * .75
    halo = np.exp(-np.maximum(a - outer, 0) / .045) * (a > outer) * .5
    body = (1 - back.clip(0, 1)) ** 1.3 * (a < outer) * (.35 + .75 * soft(.35, .8, lines) + .5 * soft(.5, .85, fine))
    return (edge + halo + body) * np.sqrt(ends) * soft(1., .90, np.abs(PY)) * soft(1., .93, np.abs(PX))


def star():
    ray = lambda a, w, l: np.exp(-np.abs(-PX * math.sin(a) + PY * math.cos(a)) / w) * np.exp(-((PX * math.cos(a) + PY * math.sin(a)) / l) ** 2)  # noqa: E731
    out = ray(0, .012, .62) * 1.1 + ray(math.pi / 2, .012, .40) + .45 * (ray(math.pi / 4, .010, .26) + ray(-math.pi / 4, .010, .26))
    out += 1.6 * np.exp(-(R / .085) ** 2) + .5 * np.exp(-R / .13) + .35 * kenney("star_09", 15, .8)
    return out * soft(1., .8, R)


def plasma(seed, twist):
    dice = np.random.default_rng(seed)
    # Swirls that go round into the middle, and arcs over them.
    t = T + twist * (1.2 - R) * 2.2
    n = look(N1, t / math.tau * 2, R * .9 + seed * .13) * .55 + look(N3, t / math.tau * 3, R * 1.6 + seed * .31) * .45
    veins = soft(.80, .98, ridge(n))
    ball = soft(.80, .62, R)
    rim = np.exp(-((R - .69) / .055) ** 2)
    lines = []
    for k in range(9):
        a, b = dice.uniform(0, math.tau), dice.uniform(1.2, 2.6) * np.sign(twist)
        s = np.linspace(0, 1, 10)
        lines.append((path(dice, polar(B * .36 * (.25 + .75 * np.sin(s * math.pi * .5 + .3)), a + b * s), .13, 4), dice.uniform(1.2, 3.), dice.uniform(.6, 1)))
    arcs = glowing(strokes(lines), 3, 10, (.9, .5, .3)) * soft(.86, .70, R)
    out = ball * (.22 + .35 * n) + veins * ball * .75 + rim * (.30 + .5 * n) + arcs * .8 + 1.5 * np.exp(-(R / .24) ** 2) + .5 * np.exp(-((R - .69).clip(0)) / .08) * (R > .69) * (.4 + .6 * n)
    out += .35 * kenney("twirl_03", 90 * seed, 1.) * np.sign(1)
    return out * soft(.98, .80, R)


def beam():
    """From left to right; it repeats after half of it."""
    u = (U * 2) % 1
    y = np.abs(PY)
    n = look(N2, u, V * .7)
    m = look(N1, u, V * 1.3 + .4)
    wave = .10 * (look(N1, u, np.full_like(V, .3)) - .5)
    d = np.abs(PY - wave)
    wide = .30 + .10 * (look(N2, u, np.full_like(V, .7)) - .5)
    core = np.exp(-(d / (wide * .34)) ** 2) * 1.2
    body = soft(wide * 1.7, wide * .6, d) * (.22 + .42 * soft(.35, .8, n))
    rim = np.exp(-((d - wide * 1.25) / .026) ** 2) * (.25 + .7 * m)
    streaks = soft(.62, .92, look(N3, u, V * 3.1)) * soft(.62, .30, y) * .5
    halo = np.exp(-(y / .50) ** 2) * .30
    return (core + body + rim + streaks + halo) * soft(1., .82, y)


def arcs():
    """Lightning along a line, from left to right; it repeats after half of it."""
    dice = np.random.default_rng(77)
    lines, H = [], B // 2
    for k in range(7):
        n = 8
        y = B / 2 + dice.normal(0, .115, n) * B * (1 if k else .5)
        y = np.append(y, y[0])
        p = path(dice, np.stack([np.linspace(0, H, n + 1), y], 1), .17, 5)
        for shift in (-H, 0, H, 2 * H):
            lines.append((p + [shift, 0], [3.6, 2.4, 1.8, 1.4, 1.1, 1., 1.][k], [1, .85, .75, .6, .5, .45, .4][k]))
        for _ in range(3 if k < 4 else 1):
            at = p[int(dice.uniform(.1, .9) * len(p))]
            to = at + np.array([dice.uniform(.04, .11), dice.choice((-1, 1)) * dice.uniform(.05, .16)]) * B
            q = path(dice, [at, to], .2, 4)
            for shift in (-H, 0, H):
                lines.append((q + [shift, 0], 1.3, .5))
    core = strokes(lines)
    # Blurred with its neighbours, or the seam would show.
    wide = np.concatenate([core[:, H:], core, core[:, :H]], 1)
    big = Image.fromarray((wide * 255).astype("u1"))
    f = lambda r: np.asarray(big.filter(ImageFilter.GaussianBlur(r * UP)), "f4")[:, H:H + B] / 255  # noqa: E731
    out = core * .9 + f(3) * 1.2 + f(12) * 1.2
    return out * soft(1., .8, np.abs(PY))


def shock():
    dice = np.random.default_rng(5)
    n = look(N1, T / math.tau * 3, R * .3)
    at = .80 + .02 * (n - .5)
    ring = np.exp(-((R - at) / .020) ** 2) * 1.3 + np.exp(-np.maximum(at - R, 0) / .10) * (R < at) * .5 + np.exp(-np.maximum(R - at, 0) / .035) * (R >= at) * .5
    rays = soft(.48, .85, look(N3, T / math.tau * 8, R * .16)) * soft(.25, .80, R) * (R < at) * .75
    lines = []
    for _ in range(5):
        t = np.linspace(0, math.tau, 40)[:-1] + dice.uniform(0, 1)
        r = B * .385 * (1 + dice.normal(0, .018, 39))
        lines.append((path(dice, np.concatenate([polar(r, t), polar(r, t)[:1]]), .10, 3), dice.uniform(.9, 2.2), dice.uniform(.5, .9)))
    out = ring + rays + glowing(strokes(lines), 2, 7, (.7, .4, .2)) * .6
    return out * soft(.99, .90, R)


def hexes(x, y):
    """How far from the nearest side of a hexagon, 0 on it to .5 in the middle; and a number for each of them."""
    s = math.sqrt(3)
    a = np.stack([(x + .5) % 1 - .5, (y + s / 2) % s - s / 2])
    b = np.stack([x % 1 - .5, y % s - s / 2])
    first = (a ** 2).sum(0) < (b ** 2).sum(0)
    g = np.where(first, a, b)
    q = np.abs(g)
    far = np.maximum(q[0] * .5 + q[1] * s / 2, q[0])
    i, j = np.round((x - g[0]) * 2).astype(int), np.round((y - g[1]) * 2 / s).astype(int)
    return .5 - far, ((i * 7919 + j * 104729) % 997) / 997


def dome():
    """A ball of hexagons, seen from outside."""
    r = np.clip(R / .93, 0, .9999)
    z = np.sqrt(1 - r * r)
    stretch = np.arcsin(r) / np.maximum(r, 1e-4)
    x, y = PX / .93 * stretch * 4.2, PY / .93 * stretch * 4.2
    edge, one = hexes(x, y)
    fresnel = (1 - z) ** 1.6
    lines = np.exp(-(edge / .035) ** 2)
    glow = np.exp(-edge / .11) * .4
    fill = (one ** 3) * .5 + .05
    inside = soft(1., .985, R / .93)
    rim = np.exp(-((R - .915) / .014) ** 2) * 1.4 + np.exp(-np.maximum(R - .915, 0) / .02) * (R > .915) * .6
    out = inside * (lines * (.38 + .75 * fresnel) + glow * (.4 + .7 * fresnel) + fill * (.35 + .6 * fresnel) + fresnel * .55) + rim
    return out * soft(1., .975, R)


def sigil():
    im = Image.new("L", (B, B), 0)
    pen = ImageDraw.Draw(im)
    c = B / 2

    def circle(r, w, v):
        pen.ellipse([c - r * c, c - r * c, c + r * c, c + r * c], outline=int(255 * v), width=int(w * UP))

    def at(r, a):
        return (c + r * c * math.cos(a), c + r * c * math.sin(a))
    for r, w, v in [(.93, 3, 1), (.885, 1.4, .7), (.70, 2.2, .9), (.665, 1, .6), (.36, 2, .9), (.33, 1, .5)]:
        circle(r, w, v)
    for k in range(72):
        a = k * math.tau / 72
        pen.line([at(.89, a), at(.925 if k % 3 else .84, a)], fill=230 if k % 3 == 0 else 130, width=2 * UP if k % 3 == 0 else UP)
    for k in range(2):
        pts = [at(.70, a) for a in [k * math.pi / 6 + n * math.tau / 3 * 1. for n in range(4)]]
        pen.line(pts, fill=150, width=int(1.6 * UP))
    for a0 in (0, math.pi):
        pts = [at(.70, a0 + n * math.tau / 3) for n in range(4)]
        pen.line(pts, fill=230, width=int(2.4 * UP))
    for k in range(6):
        a = k * math.tau / 6
        x, y = at(.775, a + math.pi / 6)
        r = .055 * c
        pen.ellipse([x - r, y - r, x + r, y + r], outline=230, width=int(1.8 * UP))
        pen.ellipse([x - r * .4, y - r * .4, x + r * .4, y + r * .4], fill=230)
        pen.arc([c - .79 * c, c - .79 * c, c + .79 * c, c + .79 * c], math.degrees(a) - 17, math.degrees(a) + 17, fill=200, width=int(7 * UP))
    core = np.asarray(im, "f4") / 255
    n = .55 + .6 * look(N1, U, V)
    return (glowing(core, 3, 12, (1.0, .45, .35)) * n + .20 * np.exp(-(R / .62) ** 2) * (R < .93)) * soft(1., .95, R)


def burst():
    dice = np.random.default_rng(9)
    n = look(N3, T / math.tau * 9, R * .10)
    m = look(N1, T / math.tau * 6 + .37, R * .16)
    long = .42 + .55 * look(N2, T / math.tau * 5, np.full_like(R, .2))
    rays = soft(.50, .80, n) * soft(long, long * .25, R) * 1.1 + soft(.55, .9, m) * soft(.95, .1, R) * .5
    lines = []
    for k in range(18):
        t = (k + dice.uniform(-.4, .4)) * math.tau / 18
        p = path(dice, polar(np.array([4., B * dice.uniform(.24, .46)]), np.array([t, t])), .13)
        lines += [(p[:len(p) // 2], 3., 1.), (p, 1.3, .7)]
    out = rays + glowing(strokes(lines), 3, 9, (.8, .5, .3)) * .75 + 1.8 * np.exp(-(R / .15) ** 2) + .6 * np.exp(-R / .18) + .5 * kenney("scorch_02", 20, 1.3)
    return out * soft(.99, .75, R)


def streak():
    """One spark that flies to the right."""
    x = U
    wide = .012 + .10 * x ** 2.2 * soft(.97, .84, x)
    core = np.exp(-(PY / (wide + 1e-3)) ** 2) * x ** 1.4 * 1.5
    head = np.exp(-((x - .85) / .055) ** 2 - (PY / .13) ** 2) * 1.0
    halo = np.exp(-(PY / (.08 + .26 * x)) ** 2) * x ** 2 * .34
    return (core + head + halo) * soft(0, .06, x) * soft(1., .93, x) * soft(1., .7, np.abs(PY))


def glow():
    return (np.exp(-(R / .30) ** 2) * .55 + np.exp(-(R / .10) ** 2) * .8 + .40 * np.clip(1 - R, 0, 1) ** 2.2) * soft(1., .72, R)


def cloud():
    x, y = PX + .22 * (N1 - .5), PY + .22 * (N2 - .5)
    r = np.hypot(x, y)
    n = look(N2, U * .8 + .15 * N1, V * .8 + .15 * N3)
    veins = soft(.80, .99, ridge(look(N1, U * 1.1 + .2 * N2, V * 1.1)))
    body = soft(.80, .30, r + .35 * (.5 - n))
    out = body * (.22 + .55 * n) + veins * body * .85 + kenney("fire_01", 0, 1.35) * .55 + kenney("smoke_09", 40, 1.1) * .30
    return out * soft(.97, .62, R)


def shard():
    """A splinter of hard light."""
    pts = np.array([(.50, .05), (.70, .40), (.56, .95), (.33, .52)]) * B
    im = Image.new("L", (B, B), 0)
    pen = ImageDraw.Draw(im)
    mid = np.array((.52, .46)) * B
    for k, v in enumerate((90, 150, 60, 120)):
        pen.polygon([tuple(pts[k]), tuple(pts[(k + 1) % 4]), tuple(mid)], fill=v)
    fill = np.asarray(im, "f4") / 255
    ring = strokes([(np.concatenate([pts, pts[:1]]), 4, 1.)] + [(np.array([p, mid]), 1.6, .7) for p in pts])
    return fill * .7 + glowing(ring, 4, 16, (1., .6, .5))


def cells():
    return [blade(), swing(), crescent(), star(), plasma(1, 1.), plasma(2, -1.), beam(), arcs(), shock(), dome(), sigil(), burst(), streak(), glow(), cloud(), shard()]


REPEATS = (6, 7)


def split(light, n):
    """How hot and how thick, so that the two together are the light."""
    small = np.asarray(Image.fromarray(np.clip(light, 0, 1.8).astype("f4")).resize((S, S), Image.BOX), "f4")
    at = np.arange(S)
    near = np.clip(np.minimum(at, at[::-1]) / 7, 0, 1)
    small = small * (near[:, None] if n in REPEATS else np.minimum.outer(near, near))
    thick = np.clip(small, 0, 1) ** .85
    hot = .40 + .60 * soft(.45, 1.25, small)
    return hot, thick


def write(name, rgb, thick):
    a = np.dstack([rgb, thick])
    picture = Image.fromarray((np.clip(a, 0, 1) * 255).round().astype("u1"), "RGBA")
    head, body = None, b""
    for level in range(5):
        out = io.BytesIO()
        (picture if level == 0 else picture.resize((2048 >> level,) * 2, Image.BOX)).save(out, "DDS", pixel_format="DXT5")
        data = out.getvalue()
        head = head or bytearray(data[:128])
        body += data[128:]
    assert head[84:88] == b"DXT5"
    struct.pack_into("<I", head, 28, 5)
    with open(os.path.join(sys.argv[1], name + ".DDS"), "wb") as file:
        file.write(bytes(head) + body)


def seen(hot, thick, colour, under=.06):
    """What the layer's shader makes of it."""
    c = np.asarray(colour, "f4")
    lit = c * hot[..., None] * 1.9 + hot[..., None] ** 3 * .8
    return under * (1 - thick[..., None] * .35) + lit * thick[..., None]


def main():
    os.makedirs(sys.argv[1], exist_ok=True)
    both = [split(light, n) for n, light in enumerate(cells())]
    whole = [np.concatenate([np.concatenate([c[k] for c in both[n:n + 4]], 1) for n in range(0, 16, 4)], 0) for k in (0, 1)]
    write("ENERGY", np.repeat(whole[0][..., None], 3, 2), whole[1])
    Image.fromarray((np.clip(seen(*whole, (.10, .42, 1.)), 0, 1) * 255).astype("u1")).resize((1400, 1400), Image.LANCZOS).save(os.path.join(sys.argv[1], "ENERGY preview.png"))


if __name__ == "__main__":
    main()
