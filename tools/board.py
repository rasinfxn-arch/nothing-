"""The crew's silver surfboard for the in-game layer (rebirth/crates/ingame/src/board.rs): takes a board out of a model.

    python tools/board.py MODEL.blend OBJECT [CONTENT-FOLDER]      usually %APPDATA%/dcuo-rebirth/content; writes VFX/BOARD.BIN there

The model is the crew's own copy: neither it nor the file goes on GitHub. Whoever has none gets a board the layer makes itself. The second half
runs inside Blender. The board has to lie flat, its nose along -y.
"""
import json
import os
import struct
import subprocess
import sys

TRIANGLES = 900


def main():
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    from preview import BLENDER
    model, name = sys.argv[1:3]
    content = sys.argv[3] if len(sys.argv) > 3 else os.path.join(os.environ["APPDATA"], "dcuo-rebirth", "content")
    out = os.path.join(os.environ["TEMP"], "board-%d.json" % os.getpid())
    done = subprocess.run([BLENDER, "--background", "--disable-autoexec", os.path.abspath(model), "--python-exit-code", "3", "--python", os.path.abspath(__file__), "--", name, out], capture_output=True, text=True, encoding="utf-8", errors="replace")
    if done.returncode:
        sys.exit(done.stdout[-500:] + done.stderr[-1500:])
    with open(out) as file:
        corners = json.load(file)
    os.remove(out)
    path = os.path.join(content, "VFX", "BOARD.BIN")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as file:
        file.write(b"".join(struct.pack("<6f", *corner) for corner in corners))
    print("%s: %d triangles" % (path, len(corners) // 3))


def in_blender():
    import bpy
    name, out = sys.argv[sys.argv.index("--") + 1:][:2]
    board = bpy.data.objects[name]
    for thing in bpy.data.objects:
        thing.select_set(False)
    board.select_set(True)
    bpy.context.view_layer.objects.active = board
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    board.modifiers.new("less", "DECIMATE").ratio = TRIANGLES / (2 * len(board.data.polygons))
    bpy.ops.object.modifier_apply(modifier="less")
    board.modifiers.new("three", "TRIANGULATE")
    bpy.ops.object.modifier_apply(modifier="three")
    board.data.polygons.foreach_set("use_smooth", [True] * len(board.data.polygons))
    points = [v.co for v in board.data.vertices]
    middle = (min(p.y for p in points) + max(p.y for p in points)) / 2
    top = max(p.z for p in points if abs(p.y - middle) < 0.4 and abs(p.x) < 0.12)
    corners = []
    for face in board.data.polygons:
        for v in face.vertices:
            p, n = points[v], board.data.vertices[v].normal
            # To the left, ahead and up, in centimeters; the feet stand at nothing.
            corners.append([p.x * 100, -(p.y - middle) * 100, (p.z - top) * 100, n.x, -n.y, n.z])
    with open(out, "w") as file:
        json.dump(corners, file)


if __name__ == "__main__":
    in_blender() if "--" in sys.argv else main()
