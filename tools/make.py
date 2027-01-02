"""Makes the crew's own files on the computer of whoever plays, out of the DCUO that is installed there: the animations, the custom
characters, what is above the sky and the lightning of Speed Force. Runs in the folder "extras" of DCUO RP -Dev- (tools/crew_extras.py puts it together; the
launcher starts it: rebirth/launcher/src/extras.rs). DCUO's files are only read, and nothing of them is in "extras".

    python make.py DCUO-FOLDER OUT-FOLDER
"""
import json
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
EXTRAS = os.path.dirname(HERE)
OURS = os.path.join(EXTRAS, "ours")


def main():
    game, out = map(os.path.abspath, sys.argv[1:3])
    work = os.path.join(out, "work")
    os.makedirs(work, exist_ok=True)
    env = dict(
        os.environ, REBIRTH_COOKED=os.path.join(game, "UNREAL3", "DCGAME", "COOKEDPC"), REBIRTH_LZO=os.path.join(EXTRAS, "python", "lzo.dll"), REBIRTH_ANIMS=os.path.join(OURS, "anim"),
        REBIRTH_MOVES=os.path.join(OURS, "moves"), REBIRTH_BORROWED=os.path.join(OURS, "borrowed"), REBIRTH_FLIGHTS=os.path.join(OURS, "HA_.glb"), REBIRTH_TEXTURES=work, CUSTOM_LOOK=os.path.join(work, "look.png"), OPENBLAS_NUM_THREADS="2",
        # No helpers: the Python in here has only what the tools were seen to need.
        REBIRTH_ALONE="1")
    shutil.copytree(os.path.join(OURS, "VFX"), os.path.join(out, "VFX"), dirs_exist_ok=True)
    # Nothing may be written beside the tools: a build is known by what is in its folder.
    tool = lambda name, *words: subprocess.Popen([sys.executable, "-B", os.path.join(HERE, name + ".py"), *words], env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
    beside = [tool("rebirth_anims", out), tool("space", out), tool("bare", out), tool("speed_vfx", os.path.join(out, "VFX")), tool("vehicles", os.path.join(out, "VFX", "CARS.BIN")), tool("ground", os.path.join(out, "VFX", "GROUND.BIN"))]
    with open(os.path.join(OURS, "characters.json"), encoding="utf-8") as file:
        characters = json.load(file)
    wrong = [one["name"] for one in characters if tool("custom_hero", os.path.join(OURS, "characters", one["name"] + ".glb"), one["name"], one["carrier"], out).wait()]
    wrong += [name for name, one in zip(("animations", "sky", "bodies for styles", "lightning", "cars", "streets"), beside) if one.wait()]
    shutil.rmtree(work, ignore_errors=True)
    print("NOT MADE: " + ", ".join(wrong) if wrong else "MADE")
    return bool(wrong)


if __name__ == "__main__":
    sys.exit(main())
