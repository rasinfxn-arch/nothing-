"""Puts together the folder "extras" of DCUO RP -Dev-: everything of the crew's own that is not a part of DCUO, and what makes the rest
out of the DCUO of whoever plays (tools/make.py).

    python tools/crew_extras.py OUT-FOLDER [CONTENT-FOLDER]

In it: the animations from the user's own packs, the user's own characters ("my characters"), finished pictures of effects, our tools,
and as much of Python as they need. For the people who build this together only: the packs must not be posted or passed on.
Which files those are is found out by watching the tools at work. At the end the finished folder makes everything once, by itself, and
that has to be the very same, byte by byte, as what is in use on this computer.
"""
import glob
import hashlib
import json
import os
import re
import runpy
import shutil
import subprocess
import sys
import sysconfig
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
WORLD = os.path.join(ROOT, "rebirth", "server", "world")
CHARACTERS = os.path.join(ROOT, "my characters")
GAME = r"C:\Program Files (x86)\Steam\steamapps\common\DC Universe Online"
PYTHON = sys.base_prefix
PACKAGES = sysconfig.get_paths()["purelib"]
# Pictures that come out of the user's effect packs, not out of DCUO (tools/boss_vfx.py reads nothing of the game).
EFFECTS = ["BOLTS.DDS", "BURST.DDS", "CRACKS.DDS", "FLAMES.DDS", "PARTS.DDS", "SHOTS.DDS", "BOARD.BIN"]
# Pictures of our own tools (tools/speed_vfx.py runs on every computer): they need not be in use here yet.
DRAWN = ["VFX/FLASH.DDS", "VFX/TRAIL.DDS", "VFX/ENERGY.DDS"]
# Free pictures (Kenney, CC0) that tools/energy_vfx.py uses. ENERGY.DDS is drawn here and passed on finished.
KENNEY = os.path.join(HERE, "kenney")


def watch(log, name, *words):
    """Runs one tool and writes down which files it reads and what of Python it needs."""
    sys.dont_write_bytecode = True
    seen = set()
    sys.addaudithook(lambda event, a: seen.add(os.path.abspath(a[0])) if event == "open" and isinstance(a[0], str) else None)
    sys.path.insert(0, HERE)
    sys.argv = [os.path.join(HERE, name + ".py"), *words]
    try:
        runpy.run_path(sys.argv[0], run_name="__main__")
    finally:
        parts = [getattr(module, "__file__", None) for module in list(sys.modules.values())]
        with open(log, "w", encoding="utf-8") as file:
            json.dump([sorted(seen), sorted({os.path.abspath(part) for part in parts if part})], file)


def total(path):
    with open(path, "rb") as file:
        return hashlib.sha256(file.read()).hexdigest()


def below(folder):
    return sorted(os.path.relpath(os.path.join(at, name), folder) for at, _, names in os.walk(folder) for name in names)


def copied(path, *to):
    to = os.path.join(*to)
    os.makedirs(os.path.dirname(to), exist_ok=True)
    shutil.copyfile(path, to)


def tool(path, to):
    """One of our tools without the places on this computer: there make.py says where everything is."""
    with open(path, encoding="utf-8") as file:
        text = file.read()
    os.makedirs(os.path.dirname(to), exist_ok=True)
    with open(to, "w", encoding="utf-8", newline="\n") as file:
        file.write(re.sub(r'os\.path\.expanduser\(r"~[^"]*"\)', '""', text))


def main():
    out = os.path.abspath(sys.argv[1])
    content = sys.argv[2] if len(sys.argv) > 2 else os.path.join(os.environ["APPDATA"], "dcuo-rebirth", "content")
    began = time.time()
    with open(os.path.join(content, "CUSTOM.JSON"), encoding="utf-8") as file:
        characters = json.load(file)
    for one in characters:
        if not os.path.isfile(os.path.join(CHARACTERS, one["name"] + ".glb")):
            sys.exit("the model of %s belongs into the folder \"my characters\", as \"%s.glb\"" % (one["name"], one["name"]))
    with tempfile.TemporaryDirectory(prefix="crew-extras-") as work:
        jobs = [("rebirth_anims", work), ("space", work), ("speed_vfx", os.path.join(work, "VFX"))] + [("custom_hero", os.path.join(CHARACTERS, one["name"] + ".glb"), one["name"], one["carrier"], os.path.join(work, "c%d" % n)) for n, one in enumerate(characters)]
        env = dict(os.environ, CUSTOM_LOOK=os.path.join(work, "look.png"), REBIRTH_TEXTURES=work)
        runs = [subprocess.Popen([sys.executable, "-B", os.path.abspath(__file__), "--watch", os.path.join(work, "log%d.json" % n), *job], env=env, stdout=subprocess.DEVNULL) for n, job in enumerate(jobs)]
        if any([run.wait() for run in runs]):
            sys.exit("a tool failed")
        logs = [json.load(open(os.path.join(work, "log%d.json" % n), encoding="utf-8")) for n in range(len(jobs))]
        read = {path for files, _ in logs for path in files if os.path.isfile(path) and not path.startswith(work)}
        parts = {path for _, files in logs for path in files}
    if os.path.exists(out):
        shutil.rmtree(out)
    # --- ours
    for path in sorted(read):
        folder, name = os.path.split(path)
        kind = os.path.splitext(name)[1].lower()
        if path.lower().startswith(GAME.lower()) or path.lower().startswith(PYTHON.lower()) or kind in (".pyc", ".dll", ".pyd"):
            continue
        if folder == HERE:
            tool(path, os.path.join(out, "tools", name))
        elif folder == WORLD:
            copied(path, out, "rebirth", "server", "world", name)
        elif kind == ".anim":
            copied(path, out, "ours", "anim", name)
        elif name == "HA_.glb":
            copied(path, out, "ours", name)
        elif folder == CHARACTERS:
            copied(path, out, "ours", "characters", name)
        elif kind == ".glb":
            copied(path, out, "ours", "moves", name)
        elif folder.lower() != tempfile.gettempdir().lower():
            sys.exit("what is this for? " + path)
    copied(os.path.join(HERE, "make.py"), out, "tools", "make.py")
    for name in EFFECTS:
        copied(os.path.join(content, "VFX", name), out, "ours", "VFX", name)
    with tempfile.TemporaryDirectory(prefix="crew-extras-") as work:
        subprocess.run([sys.executable, "-B", os.path.join(HERE, "energy_vfx.py"), work, KENNEY], stdout=subprocess.DEVNULL, check=True)
        copied(os.path.join(work, "ENERGY.DDS"), out, "ours", "VFX", "ENERGY.DDS")
    copied(glob.glob(os.path.join(KENNEY, "LICENSE*.txt"))[0], out, "licenses", "Kenney-LICENSE.txt")
    with open(os.path.join(out, "ours", "characters.json"), "w", encoding="utf-8") as file:
        json.dump(characters, file, indent=1)
    # --- as much of Python as that needs
    python = os.path.join(out, "python")
    more = [os.path.join(PYTHON, "Lib", name + ".py") for name in ("runpy", "subprocess", "shutil", "pkgutil")] + glob.glob(os.path.join(PYTHON, "Lib", "encodings", "*.py")) + glob.glob(os.path.join(PACKAGES, "numpy.libs", "*.dll"))
    for path in sorted(parts | set(more)):
        if path.lower().startswith(PACKAGES.lower() + os.sep):
            copied(path, python, "lib", os.path.relpath(path, PACKAGES))
        elif path.lower().startswith(os.path.join(PYTHON, "lib").lower() + os.sep):
            copied(path, python, "lib", os.path.relpath(path, os.path.join(PYTHON, "Lib")))
        elif path.lower().startswith(os.path.join(PYTHON, "dlls").lower() + os.sep):
            copied(path, python, "dlls", os.path.basename(path))
    for name in ("python.exe", "python310.dll", "vcruntime140.dll", "vcruntime140_1.dll"):
        copied(os.path.join(PYTHON, name), python, name)
    for name in ("libffi-7.dll", "_ctypes.pyd", "select.pyd", "_socket.pyd"):
        copied(os.path.join(PYTHON, "DLLs", name), python, "dlls", name)
    copied(os.environ.get("REBIRTH_LZO", os.path.expanduser(r"~\rebirth-build\checks\lzo.dll")), python, "lzo.dll")
    with open(os.path.join(python, "python310._pth"), "w") as file:
        file.write("lib\ndlls\n")
    copied(os.path.join(PYTHON, "LICENSE.txt"), out, "licenses", "Python-LICENSE.txt")
    for name in ("numpy", "pillow"):
        copied(next(path for path in sorted(glob.glob(os.path.join(PACKAGES, name + "-*.dist-info", "**", "LICENSE*"), recursive=True)) if os.path.isfile(path)), out, "licenses", name + "-LICENSE.txt")
    # --- what comes out of it, made by the folder itself, with nothing of this computer's Python in reach
    with tempfile.TemporaryDirectory(prefix="crew-extras-") as work:
        before = {name: total(os.path.join(out, name)) for name in below(out)}
        env = {name: os.environ[name] for name in ("SYSTEMROOT", "TEMP", "TMP", "NUMBER_OF_PROCESSORS") if name in os.environ}
        since = time.time()
        subprocess.run([os.path.join(python, "python.exe"), "-B", os.path.join(out, "tools", "make.py"), GAME, work], env=env, check=True)
        took = time.time() - since
        if before != {name: total(os.path.join(out, name)) for name in below(out)}:
            sys.exit("making it changed the folder itself")
        made = {name.replace(os.sep, "/"): [os.path.getsize(os.path.join(work, name)), total(os.path.join(work, name))] for name in below(work)}
        here = {name.replace(os.sep, "/"): total(os.path.join(content, name)) for name in below(content) if not name.startswith((".", "SOUNDS"))}
        other = sorted(name for name in set(made) | set(here) if name not in DRAWN and made.get(name, [0, ""])[1] != here.get(name))
        if other:
            sys.exit("not the same as on this computer: " + ", ".join(other))
    with open(os.path.join(out, "LIST.json"), "w", encoding="utf-8") as file:
        json.dump({"id": hashlib.sha256(json.dumps(made, sort_keys=True).encode()).hexdigest()[:16], "files": made}, file, indent=1, sort_keys=True)
    sizes = [os.path.getsize(os.path.join(out, name)) for name in below(out)]
    print("extras: %d files, %.1f MB. They made the same %d files as here in %.0f s. (%.0f s in all)" % (len(sizes), sum(sizes) / 1e6, len(made), took, time.time() - began))


if __name__ == "__main__":
    if sys.argv[1] == "--watch":
        watch(*sys.argv[2:])
    else:
        main()
