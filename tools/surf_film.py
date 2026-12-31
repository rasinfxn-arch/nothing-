"""A ride through all moves of tools/surf.py in Blender: python tools/surf_film.py OUT-FOLDER [stills] [--board BOARD.json]

The body is DCUO's art, for private use on this PC: never share the scene. The second half runs inside Blender.
"""
import json
import math
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
RATE = 30
# (move, from when on, seconds to go over into it)
RIDE = [("Idle", 0, 0), ("Ahead", 2.0, 0.5), ("Fast", 4.0, 0.45), ("Left", 6.4, 0.4), ("Right", 8.2, 0.55), ("Up", 10.0, 0.45), ("Down", 11.8, 0.55), ("Fast", 13.4, 0.4), ("Back", 15.0, 0.45), ("Idle", 16.6, 0.6)]
LENGTH = 18.4


def soft(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


def ride(t):
    import flight_set
    import surf
    now, name = None, ""
    for move, begins, takes in RIDE:
        if t < begins:
            break
        pose, share = surf.at(move, t), soft((t - begins) / takes) if takes else 1.0
        now, name = pose if now is None else {**flight_set.mixed(now, pose, share), "HIPS": (flight_set.mixed(now, pose, share)["HIPS"][0], tuple(a + (b - a) * share for a, b in zip(now["HIPS"][1], pose["HIPS"][1])))}, move
    return now, name


def main():
    sys.path.insert(0, HERE)
    sys.dont_write_bytecode = True
    import surf
    from flight import skeleton
    from preview import BLENDER
    import motion
    from package import COOKED
    stills, body = "stills" in sys.argv, skeleton()[0]
    # Somebody whose shape shows what a pose is worth. His bones are the same, by their names.
    who = motion.Skeleton(os.path.join(COOKED, "CHARACTER", "NPC", "ICONIC", "HERO", "DCHRNPCICOHER154.UPK"))
    points, _, holds, faces = who.mesh()
    number = {bone[0]: n for n, bone in enumerate(body.bones)}
    holds = [[[number[who.bones[bone][0]], weight] for bone, weight in one if who.bones[bone][0] in number] for one in holds]
    poses = [(surf.at(name, 0.0), name) for name in surf.SET] if stills else [ride(n / RATE) for n in range(int(LENGTH * RATE))]
    frames = [[[*(pose[b][0] if b in pose else q), *(pose[b][1] if b in pose and pose[b][1] is not None else p)] for b, _, q, p in body.bones] for pose, _ in poses]
    data = {"bones": [[n, p, *q, *a] for n, p, q, a in body.bones], "points": points, "faces": faces, "holds": holds, "frames": frames, "names": [name for _, name in poses], "feet": [surf.feet(pose) for pose, _ in poses], "stills": stills,
            "board": json.load(open(sys.argv[sys.argv.index("--board") + 1])) if "--board" in sys.argv else None, "rate": RATE}
    path = os.path.join(os.environ["TEMP"], "surf-%d.json" % os.getpid())
    json.dump(data, open(path, "w"))
    os.makedirs(sys.argv[1], exist_ok=True)
    try:
        done = subprocess.run([BLENDER, "-b", "--factory-startup", "--python-exit-code", "3", "-P", os.path.abspath(__file__), "--", path, os.path.abspath(sys.argv[1])], capture_output=True, text=True, encoding="utf-8", errors="replace")
        print("\n".join(line for line in done.stdout.splitlines() if line.startswith("film:")))
        if done.returncode:
            sys.exit(done.stdout[-600:] + done.stderr[-2500:])
    finally:
        os.remove(path)


def in_blender():
    import bpy
    from mathutils import Matrix, Quaternion, Vector
    path, folder = sys.argv[sys.argv.index("--") + 1:][:2]
    data, scene = json.load(open(path)), bpy.context.scene
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)

    def turned(row):
        x, y, z, w, px, py, pz = row
        return Matrix.Translation((px, -py, pz)) @ Quaternion((w, -x, y, -z)).to_matrix().to_4x4()

    def paint(name, colour, rough=0.5, metal=0.0, glow=0.0):
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        node = m.node_tree.nodes["Principled BSDF"]
        node.inputs["Base Color"].default_value, node.inputs["Roughness"].default_value, node.inputs["Metallic"].default_value = (*colour, 1), rough, metal
        node.inputs["Emission Color"].default_value, node.inputs["Emission Strength"].default_value = (*colour, 1), glow
        return m

    def shape(name, points, faces, *materials):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(points, [], faces)
        for m in materials:
            mesh.materials.append(m)
        thing = bpy.data.objects.new(name, mesh)
        scene.collection.objects.link(thing)
        return thing
    bones, whole, stills = data["bones"], [], data["stills"]
    rest = [turned(b[2:]) for b in bones]
    for n, b in enumerate(bones):
        whole.append(rest[n] if b[1] < 0 else whole[b[1]] @ rest[n])
    silver, dark = paint("silver", (0.86, 0.89, 0.95), 0.12, 1.0), paint("suit", (0.30, 0.33, 0.38), 0.45, 0.2)
    skins = [dark]
    away = [whole[n].inverted() for n in range(len(bones))]
    # The skin is worked out here, picture for picture: no rig, and nothing that could differ from the game.
    base = [Vector((p[0], -p[1], p[2], 1)) for p in data["points"]]
    faces = [tuple(f[:3]) for f in data["faces"]]

    def skinned(frame):
        now = []
        for n, b in enumerate(bones):
            m = turned(frame[n])
            now.append(m if b[1] < 0 else now[b[1]] @ m)
        by = [now[n] @ away[n] for n in range(len(bones))]
        out = []
        for v, holds in zip(base, data["holds"]):
            at = Vector((0, 0, 0, 0))
            for bone, weight in holds:
                at += (by[bone] @ v) * weight
            out.append((at.x, at.y, at.z))
        return out
    body = shape("body", [tuple(v[:3]) for v in base], faces, *skins)
    body.data.polygons.foreach_set("material_index", [f[3] % len(skins) for f in data["faces"]])
    body.data.polygons.foreach_set("use_smooth", [True] * len(faces))
    if data["board"]:
        board = shape("board", data["board"]["points"], [tuple(f) for f in data["board"]["faces"]], silver)
    else:
        rim = [(34 * math.cos(a) * (1 - 0.10 * math.sin(a)), 158 * math.sin(a)) for a in (2 * math.pi * k / 48 for k in range(48))]
        board = shape("board", [(x, y, 0) for x, y in rim] + [(x * 0.96, y * 0.98, -7) for x, y in rim], [tuple(range(47, -1, -1)), tuple(range(48, 96))] + [(k, (k + 1) % 48, 48 + (k + 1) % 48, 48 + k) for k in range(48)], silver)
    board.data.polygons.foreach_set("use_smooth", [True] * len(board.data.polygons))

    def under(feet):
        """Where the board is, from both feet: as the game's layer lays it (ingame/src/board.rs)."""
        (a, up1), (b, up2) = [[Vector((v[0], -v[1], v[2])) for v in foot] for foot in feet]
        ahead, up = (a - b).normalized(), (up1 + up2).normalized()
        side = up.cross(ahead).normalized()
        up = ahead.cross(side)
        m = Matrix((side, ahead, up)).transposed().to_4x4()
        m.translation = (a + b) / 2
        return m
    world = bpy.data.worlds.new("sky")
    scene.world, world.use_nodes = world, True
    world.node_tree.nodes["Background"].inputs[0].default_value, world.node_tree.nodes["Background"].inputs[1].default_value = (0.42, 0.50, 0.62, 1), 1.0
    for name, turn, power, colour in (("sun", (0.9, 0.1, 0.8), 4.0, (1, 0.92, 0.8)), ("back", (1.1, 0.0, 3.6), 2.5, (0.5, 0.7, 1.0))):
        light = bpy.data.lights.new(name, "SUN")
        light.energy, light.color, light.angle = power, colour, 0.05
        thing = bpy.data.objects.new(name, light)
        thing.rotation_euler = turn
        scene.collection.objects.link(thing)
    scene.render.engine = "BLENDER_EEVEE"
    scene.eevee.taa_render_samples = 16
    scene.view_settings.view_transform = "AgX"
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera, camera.data.clip_end, camera.data.lens = camera, 200000, 40
    scene.render.fps = data["rate"]

    def dressed(n):
        body.data.vertices.foreach_set("co", [x for v in skinned(data["frames"][n]) for x in v])
        body.data.update()
        board.matrix_world = under(data["feet"][n])

    def sees(at, to):
        camera.location = at
        camera.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    if stills:
        shape("ground", [(-9000, -9000, -60), (9000, -9000, -60), (9000, 9000, -60), (-9000, 9000, -60)], [(0, 1, 2, 3)], paint("ground", (0.05, 0.06, 0.09), 0.4))
        scene.render.resolution_x, scene.render.resolution_y = 620, 520
        for n, name in enumerate(data["names"]):
            dressed(n)
            # From his side of the chest, and from behind as in the game.
            for k, at in enumerate(((-430, -160, 150), (190, 420, 230))):
                sees(at, (0, 0, 62))
                scene.render.filepath = os.path.join(folder, "still-%d-%d.png" % (n, k))
                bpy.ops.render.render(write_still=True)
        print("film: %d stills" % len(data["names"]))
        return
    # Towers and lights go by; the hero stays where he is.
    walls = [paint("wall %d" % n, c, 0.35) for n, c in enumerate([(0.08, 0.10, 0.16), (0.12, 0.11, 0.14), (0.05, 0.08, 0.13)])]
    lit = [paint("light %d" % n, c, 0.5, 0, 5) for n, c in enumerate([(1.0, 0.6, 0.25), (0.4, 0.75, 1.0)])]
    import random
    random.seed(4)
    city = bpy.data.objects.new("city", None)
    scene.collection.objects.link(city)
    sides = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    for n in range(90):
        side, far = random.choice((-1, 1)), -n * 900 + 6000
        x, w, d, h = side * (1700 + random.random() * 2200), 350 + random.random() * 500, 400 + random.random() * 400, 1500 + random.random() * 6500
        corners = [(x + a * w, far + b * d, -2600 + c * h) for a in (-1, 1) for b in (-1, 1) for c in (0, 1)]
        shape("tower", corners, sides, random.choice(walls)).parent = city
        for k in range(3):
            z = -2300 + random.random() * h * 0.8
            shape("strip", [(x - side * (w + 4), far - d * 0.8, z), (x - side * (w + 4), far + d * 0.8, z), (x - side * (w + 4), far + d * 0.8, z + 60), (x - side * (w + 4), far - d * 0.8, z + 60)], [(0, 1, 2, 3)], random.choice(lit)).parent = city
    shape("street", [(-60000, 20000, -2600), (60000, 20000, -2600), (60000, -120000, -2600), (-60000, -120000, -2600)], [(3, 2, 1, 0)], paint("street", (0.03, 0.035, 0.05), 0.3)).parent = city
    text = bpy.data.objects.new("title", bpy.data.curves.new("title", "FONT"))
    text.data.materials.append(paint("title", (1, 1, 1), 0.5, 0, 2))
    scene.collection.objects.link(text)
    text.parent, text.location = camera, (-6.2, -3.4, -14)
    text.data.size = 0.7
    says = {"Idle": "FLOATING", "Ahead": "FORWARD", "Fast": "FAST: ARMS BACK", "Left": "LEFT", "Right": "RIGHT", "Back": "BACKWARD", "Up": "UP", "Down": "DOWN"}
    speeds = {"Idle": (0, 0, 0), "Ahead": (0, 1500, 0), "Fast": (0, 4200, 0), "Left": (-700, 1900, 0), "Right": (700, 1900, 0), "Back": (0, -900, 0), "Up": (0, 900, -900), "Down": (0, 1300, 1000)}
    scene.render.resolution_x, scene.render.resolution_y = 960, 540
    go, place, rate = Vector((0, 0, 0)), Vector((0, 0, 0)), data["rate"]
    for n, name in enumerate(data["names"]):
        go = go.lerp(Vector(speeds[name]), 0.12)
        place = place + go / rate
        city.location = place
        # Several Blenders can share the work: SURF_PART is "which/of how many".
        which, many = map(int, os.environ.get("SURF_PART", "0/1").split("/"))
        if n * many // len(data["names"]) != which:
            continue
        dressed(n)
        text.data.body = says[name]
        # Slowly around him, mostly from behind and the side.
        a = math.radians(150 + 75 * math.sin(n / len(data["names"]) * 2 * math.pi * 1.5))
        sees((math.sin(a) * 560, -math.cos(a) * 560, 190), (0, 0, 55))
        scene.render.filepath = os.path.join(folder, "f%04d.png" % n)
        bpy.ops.render.render(write_still=True)
    print("film: %d pictures" % len(data["names"]))


if __name__ == "__main__":
    in_blender() if "--" in sys.argv else main()
