"""Makes the two skies of the day and night cycle: rebirth/crates/ingame/assets/night.bin (over Metropolis) and day.bin (over Gotham).

    python tools/skies.py FOLDER

FOLDER has both pictures, "Tonemapped JPG", 8K, from Poly Haven (CC0, free for any use):
    https://polyhaven.com/a/rogland_clear_night                       Greg Zaal
    https://polyhaven.com/a/kloofendal_48d_partly_cloudy_puresky      Greg Zaal, sky edits by Jarod Guest

Only the upper half of each is kept: from the zenith down to the horizon, once around. A file is its width and height, and then DXT5
blocks, with the brightness where DXT5 keeps how see-through a picture is: there it has eight steps of its own in every block, so a
smooth sky stays smooth. The colour (orange against blue, green against purple) is in red and green, twice as strong.
"""
import os
import struct
import sys

import cv2
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ASSETS = os.path.join(os.path.dirname(HERE), "rebirth", "crates", "ingame", "assets")
# Where the hills begin in the night picture: how far around, and how many degrees below the zenith.
HILLS = [(0, 79), (.033, 82), (.1, 85), (.133, 82), (.172, 79), (.192, 79), (.222, 84), (.261, 83), (.311, 85.5), (.344, 85.5), (.356, 81), (.389, 81.5), (.411, 87), (.472, 87), (.5, 83), (.533, 80), (.561, 84), (.606, 82), (.639, 78), (.694, 73.5), (.75, 72), (.778, 68.6), (.806, 69), (.833, 66.6), (.861, 68), (.889, 71), (.911, 71.5), (.944, 69), (.978, 71.5), (1, 79)]


def blocks(channel):
    """4 x 4 dots each, as rows of 16."""
    h, w = channel.shape
    return channel.reshape(h // 4, 4, w // 4, 4).transpose(0, 2, 1, 3).reshape(-1, 16)


def dxt5(y, a, b):
    """y, a and b between 0 and 1: into the see-through part, red and green."""
    n = y.size // 16
    out = np.zeros((n, 16), np.uint8)
    # Eight steps between the brightest and the darkest dot.
    v = blocks(np.clip(np.round(y * 255), 0, 255).astype(np.int32))
    top, low = v.max(1), v.min(1)
    step = np.round((top[:, None] - v) * 7 / np.maximum(top - low, 1)[:, None]).astype(np.uint64)
    code = np.where(step == 0, 0, np.where(step == 7, 1, step + 1)).astype(np.uint64)
    bits = (code << (np.arange(16, dtype=np.uint64) * np.uint64(3))).sum(1).astype(np.uint64)
    out[:, 0], out[:, 1] = top, low
    out[:, 2:8] = bits.view(np.uint8).reshape(-1, 8)[:, :6]
    # Four steps of colour between two ends, along the way the colours of the block lie.
    c = np.stack([blocks(a), blocks(b)], 2)
    middle = c.mean(1, keepdims=True)
    d = c - middle
    xx, yy, xy = (d[..., 0] ** 2).sum(1), (d[..., 1] ** 2).sum(1), (d[..., 0] * d[..., 1]).sum(1)
    turn = 0.5 * np.arctan2(2 * xy, xx - yy)
    way = np.stack([np.cos(turn), np.sin(turn)], 1)[:, None]
    along = (d * way).sum(2)
    ends = [np.clip(middle[:, 0] + way[:, 0] * along.max(1)[:, None], 0, 1), np.clip(middle[:, 0] + way[:, 0] * along.min(1)[:, None], 0, 1)]
    packed = [(np.round(e[:, 0] * 31).astype(np.uint16) << 11) | (np.round(e[:, 1] * 63).astype(np.uint16) << 5) for e in ends]
    swap = packed[0] < packed[1]
    first, second = np.where(swap, packed[1], packed[0]), np.where(swap, packed[0], packed[1])
    real = lambda p: np.stack([(p >> 11) / 31, ((p >> 5) & 63) / 63], 1)  # noqa: E731
    one, two = real(first)[:, None], real(second)[:, None]
    four = np.stack([one, two, (2 * one + two) / 3, (one + 2 * two) / 3], 2)
    pick = ((c[:, :, None] - four) ** 2).sum(3).argmin(2).astype(np.uint32)
    pick[first == second] = 0
    out[:, 8:10], out[:, 10:12] = first.view(np.uint8).reshape(-1, 2), second.view(np.uint8).reshape(-1, 2)
    out[:, 12:16] = (pick << (np.arange(16, dtype=np.uint32) * np.uint32(2))).sum(1).astype(np.uint32).view(np.uint8).reshape(-1, 4)
    return out.tobytes()


def write(name, picture):
    """picture: height x width x (blue, green, red), 0 to 1."""
    b, g, r = [picture[..., n].astype(np.float32) for n in range(3)]
    y, orange, green = (r + 2 * g + b) / 4, (r - b) / 2, (2 * g - r - b) / 4
    data = struct.pack("<2I", picture.shape[1], picture.shape[0]) + dxt5(y, np.clip(orange * 2 * .5 + .5, 0, 1), np.clip(green * 2 * .5 + .5, 0, 1))
    with open(os.path.join(ASSETS, name), "wb") as file:
        file.write(data)
    print("%s: %d x %d, %.1f MB" % (name, picture.shape[1], picture.shape[0], len(data) / 1e6))


def night(folder):
    whole = cv2.imread(os.path.join(folder, "rogland_clear_night.jpg"))
    h, w = whole.shape[:2]
    top = whole[:h // 2].astype(np.float32) / 255
    # The hills go: what is right above them is there once more, upside down, and gets fainter towards the horizon.
    around = np.arange(w) / w
    edge = (np.interp(around, [p[0] for p in HILLS], [p[1] for p in HILLS]) - 2.2) / 90 * (h // 2)
    rows = np.arange(h // 2)[:, None]
    from_ = np.where(rows > edge[None], np.maximum(2 * edge[None] - rows, 0), rows).astype(np.float32)
    top = cv2.remap(top, np.broadcast_to(np.arange(w, dtype=np.float32)[None], from_.shape).copy(), from_, cv2.INTER_LINEAR)
    small = cv2.resize(top, (4096, 1024), interpolation=cv2.INTER_AREA)
    # Without the veil over everything: dark between the stars. And blue, not brown.
    soft = cv2.GaussianBlur(small, (0, 0), 90)
    grey = small.mean(2, keepdims=True)
    veil = 0.80 * soft.mean(2, keepdims=True)
    lit = np.clip((grey - 0.72 * np.minimum(veil, 0.34)) / (1 - 0.24), 0, 1)
    colour = np.clip(1 + 1.35 * (small / np.maximum(grey, 0.02) - 1), 0.2, 2.2)
    down = np.linspace(0, 1, 1024, dtype=np.float32)[:, None, None]
    brown = np.clip((down - 0.55) / 0.35, 0, 1)
    colour = colour * (1 - 0.7 * brown) + 0.7 * brown
    out = lit * colour * np.array([1.22, 0.98, 0.86], np.float32)
    # Light of the city along the horizon.
    out = out * (1 - 0.65 * np.clip((down - 0.75) / 0.25, 0, 1)) + np.array([0.20, 0.125, 0.115], np.float32) * np.clip((down - 0.70) / 0.30, 0, 1) ** 2
    write("night.bin", np.clip(out, 0, 1))
    return out


def day(folder):
    whole = cv2.imread(os.path.join(folder, "kloofendal_48d_partly_cloudy_puresky.jpg"))
    h = whole.shape[0]
    out = cv2.resize(whole[:h // 2], (6144, 1536), interpolation=cv2.INTER_AREA).astype(np.float32) / 255
    write("day.bin", out)
    return out


if __name__ == "__main__":
    made = [night(sys.argv[1]), day(sys.argv[1])]
    if len(sys.argv) > 2:
        cv2.imwrite(sys.argv[2], np.vstack([cv2.resize(np.clip(one, 0, 1), (1800, 450), interpolation=cv2.INTER_AREA) for one in made]) * 255)
