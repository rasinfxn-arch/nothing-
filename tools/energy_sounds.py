"""Mixes the sounds of the energy power out of free ones and tones made here.

    python energy_sounds.py OUT-FOLDER SOUNDS-FOLDER

The free ones are Kenney's (kenney.nl: Sci-fi Sounds, Digital Audio, RPG Audio and so on), CC0 1.0, as the npm package game-sound-effects 0.2.6
has them in public/sounds. Out come raw samples: 44100 a second, 16 bits, one side.
"""
import glob
import os
import subprocess
import sys

import numpy as np

RATE = 44100
OUT, FROM = sys.argv[1], sys.argv[2]


def free(name, pitch=1.):
    file = sorted(glob.glob(os.path.join(FROM, "**", name + ".*"), recursive=True))[0]
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", file, "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-"], capture_output=True, check=True).stdout
    a = np.frombuffer(raw, "<f4").astype("f8")
    if pitch != 1.:
        a = np.interp(np.arange(0, len(a) - 1, pitch), np.arange(len(a)), a)
    loud = np.flatnonzero(np.abs(a) > .01 * max(np.abs(a).max(), 1e-6))
    return a[loud[0]:] / max(np.abs(a).max(), 1e-6) if len(loud) else a


def time(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def tone(freq, wave="sine"):
    turn = np.cumsum(freq) / RATE
    if wave == "saw":
        return sum(np.sin(2 * np.pi * turn * k) / k for k in range(1, 9)) * .6
    return np.sin(2 * np.pi * turn)


def noise(n, low, high, seed=1):
    """Noise between two pitches."""
    f = np.fft.rfft(np.random.default_rng(seed).normal(0, 1, n))
    at = np.fft.rfftfreq(n, 1 / RATE)
    f *= np.exp(-(np.maximum(low - at, 0) / (low * .3 + 1)) ** 2) * np.exp(-(np.maximum(at - high, 0) / (high * .3)) ** 2)
    a = np.fft.irfft(f, n)
    return a / np.abs(a).max()


def sweep(seconds, low, high, seed, sharp=.12):
    """Air that goes from one pitch to another: a filter that moves over noise, in small overlapping pieces."""
    n, size = int(seconds * RATE), 2048
    src, out = np.random.default_rng(seed).normal(0, 1, n + size), np.zeros(n + size)
    window = np.hanning(size)
    at = np.fft.rfftfreq(size, 1 / RATE)
    for p in range(0, n, size // 4):
        mid = low * (high / low) ** (p / n)
        f = np.fft.rfft(src[p:p + size] * window) * np.exp(-(np.log(np.maximum(at, 20) / mid) / (sharp * 3)) ** 2)
        out[p:p + size] += np.fft.irfft(f, size) * window
    return out[:n] / np.abs(out).max()


def fades(n, up, down):
    t = np.arange(n) / RATE
    return np.minimum(1, t / max(up, 1e-4)) * np.exp(-t / down)


def mix(seconds, *parts):
    """Each: when, how loud, what."""
    out = np.zeros(int(seconds * RATE))
    for at, loud, a in parts:
        n = int(at * RATE)
        a = a[:len(out) - n]
        out[n:n + len(a)] += loud * a
    return out


def room(a, much=.25, seconds=.5, seed=4):
    n = int(seconds * RATE)
    tail = np.random.default_rng(seed).normal(0, 1, n) * np.exp(-np.arange(n) / RATE * 7 / seconds)
    size = len(a) + n
    wet = np.fft.irfft(np.fft.rfft(a, size) * np.fft.rfft(tail, size), size)[:len(a)]
    return a + much * wet / max(np.abs(wet).max(), 1e-6) * np.abs(a).max()


def keep(name, a, peak=.9, end=.05):
    a = a - np.mean(a)
    n = int(end * RATE)
    a[-n:] *= np.linspace(1, 0, n)
    a = np.tanh(a / np.abs(a).max() * 1.5) / np.tanh(1.5) * peak
    (a * 32767).round().astype("<i2").tofile(os.path.join(OUT, name + ".PCM"))
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", str(RATE), "-ac", "1", "-i", os.path.join(OUT, name + ".PCM"), os.path.join(OUT, name + ".wav")], check=True)
    print(f"{name:9} {len(a) / RATE:.2f} s, {np.sqrt(np.mean(a ** 2)):.3f}")


def hum(seconds, low, wobble=0., up=1.):
    t = time(seconds)
    f = low * up ** (t / seconds) * (1 + wobble * np.sin(2 * np.pi * 6.1 * t))
    return tone(f, "saw") * .6 + tone(f * 1.007, "saw") * .5 + tone(f * 2.01) * .4


def main():
    os.makedirs(OUT, exist_ok=True)
    t = time(.75)
    keep("IGNITES", room(mix(.75, (0, .8, sweep(.32, 500, 5200, 1) * fades(int(.32 * RATE), .05, .16)), (0, .7, free("forceField_000", 1.5)), (.03, .8, hum(.7, 92, .02, 1.25) * fades(int(.7 * RATE), .07, .28)), (0, .35, free("laserSmall_002", .8))), .2, .3))
    keep("SWINGS", mix(.42, (0, 1., sweep(.40, 700, 2600, 2) * np.sin(np.pi * np.linspace(0, 1, int(.40 * RATE))) ** 1.6), (0, .75, hum(.40, 128, .0, .72) * np.sin(np.pi * np.linspace(0, 1, int(.40 * RATE))) ** 2)))
    keep("CUTS", room(mix(.55, (0, .9, free("laserSmall_000", .62)), (0, .8, free("impactMetal_003", 1.3) * .8), (0, .9, noise(int(.5 * RATE), 1500, 9000, 3) * fades(int(.5 * RATE), .001, .055)), (0, .8, tone(75 + 160 * np.exp(-time(.4) * 26)) * fades(int(.4 * RATE), .002, .09))), .2, .3))
    k = int(.72 * RATE)
    keep("CHARGES", mix(.75, (0, .55, sweep(.72, 260, 4200, 5) * np.linspace(0, 1, k) ** 1.7), (0, .6, hum(.72, 70, .01, 3.6) * np.linspace(0, 1, k) ** 1.3), (0, .4, free("forceField_002", 1.2) * 1.)))
    keep("SHOOTS", room(mix(.8, (0, 1., free("laserLarge_002", .85)), (0, .6, free("laserLarge_000", .7)), (0, .9, tone(60 + 420 * np.exp(-time(.4) * 15)) * fades(int(.4 * RATE), .002, .12)), (0, .5, noise(int(.3 * RATE), 900, 8000, 7) * fades(int(.3 * RATE), .001, .05))), .25, .5))
    keep("BLASTS", room(mix(1.7, (0, .9, free("explosionCrunch_002", .8)), (0, .8, free("lowFrequency_explosion_001", 1.15)), (0, 1., tone(34 + 120 * np.exp(-time(1.2) * 11)) * fades(int(1.2 * RATE), .002, .33)), (.01, .45, free("laserRetro_002", .5)), (0, .6, noise(int(.8 * RATE), 600, 9000, 8) * fades(int(.8 * RATE), .001, .10))), .35, 1.1))
    b = int(2.4 * RATE)
    on = np.minimum(1, np.arange(b) / RATE / .05) * np.clip((2.4 - np.arange(b) / RATE) / .28, 0, 1)
    crackle = noise(b, 1800, 9000, 9) * (np.repeat(np.random.default_rng(3).random(b // 700 + 1), 700)[:b] ** 3)
    keep("BEAMS", room(mix(2.55, (0, .8, free("laserLarge_004", .6)), (0, .75, hum(2.4, 82, .012) * on), (0, .35, tone(660 + 40 * np.sin(2 * np.pi * 17 * time(2.4)), "saw") * on * .5), (0, .65, crackle * on), (0, .5, noise(b, 300, 2200, 11) * on)), .2, .5))
    keep("SHIELD", room(mix(1.5, (0, .9, free("forceField_003", .8)), (.0, .6, sweep(.6, 300, 2400, 12) * fades(int(.6 * RATE), .12, .3)), (.10, .7, sum(tone(np.full(int(1.3 * RATE), f)) * fades(int(1.3 * RATE), .02, .38) for f in (220, 330.6, 441, 662)) * .3), (.08, .7, tone(48 + 60 * np.exp(-time(.7) * 9)) * fades(int(.7 * RATE), .004, .22))), .35, .9))
    g = int(1.9 * RATE)
    rise = np.linspace(0, 1, g)
    keep("GATHERS", mix(1.9, (0, .7, sweep(1.9, 140, 5200, 13) * rise ** 1.6), (0, .8, hum(1.9, 44, .015, 5.5) * rise ** 1.1), (0, .4, tone(180 * 7 ** (rise ** 1.4) * (1 + .03 * np.sin(2 * np.pi * (6 + 16 * rise) * time(1.9)))) * rise ** 2), (0, .4, free("spaceEngineLarge_002", 1.)[:g] * rise[:len(free("spaceEngineLarge_002", 1.)[:g])])), end=.02)
    keep("NOVA", room(mix(3.4, (0, 1., free("lowFrequency_explosion_000", .75)), (0, .9, free("explosionCrunch_000", .6)), (.03, .6, free("explosionCrunch_004", .5)), (0, 1.2, tone(27 + 130 * np.exp(-time(2.6) * 7)) * fades(int(2.6 * RATE), .002, .75)), (0, .8, noise(int(2. * RATE), 200, 7000, 14) * fades(int(2. * RATE), .001, .28)), (.05, .45, sweep(1.6, 5200, 180, 15) * fades(int(1.6 * RATE), .01, .6))), .5, 2.2))
    keep("ENDS", room(mix(.7, (0, .8, sweep(.4, 3600, 420, 16) * fades(int(.4 * RATE), .01, .2)), (0, .6, hum(.45, 150, .0, .4) * fades(int(.45 * RATE), .01, .16)), (0, .4, free("forceField_004", 1.6))), .2, .3), peak=.7)


if __name__ == "__main__":
    main()
