"""Swinging through a street in Blender: python tools/swing_film.py OUT-FOLDER BODY.UPK [stills]

The body is the one the game shows (tools/custom_hero.py), in the poses of tools/swing.py. SWING_PART is "which/of how many": several Blenders can
share the work. The second half runs inside Blender.
"""
import json
import math
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
RATE = 30
# (how it is seen, from when to when on the swing's own clock, how fast that goes by)
SHOTS = [("game", 0.0, 11.0, 1.0), ("side", 11.0, 22.0, 1.0)]
STILLS = ((0, 0.10), (0, 0.70), (0, 1.26), (0, 1.84), (0, 2.20), (1, 0.70), (1, 1.28), (1, 1.92), (1, 2.30), (2, 0.34), (2, 1.26), (2, 2.14), (3, 0.70), (3, 1.26), (3, 2.16), (3, 2.50))


def main():
    sys.path.insert(0, HERE)
    sys.dont_write_bytecode = True
    import motion
    import swing
    from preview import BLENDER
    from textures import picture as shown
    folder, package = map(os.path.abspath, sys.argv[1:3])
    stills = "stills" in sys.argv
    who = motion.Skeleton(package)
    # Its own bones carry it, as in the game: they are as long as they are in this body, only their turns come from the move.
    points, places, holds, faces = who.mesh()
    os.makedirs(folder, exist_ok=True)
    picture = os.path.join(folder, "skin.png")
    if not os.path.isfile(picture):
        shown(who.package, next(thing for thing in who.package.objects if thing.kind == "Texture2D" and thing.name.upper().endswith("_D")), 8192).convert("RGB").save(picture)
    clock, shots = [], []
    if stills:
        clock = [swing.ROUND + swing.BEGINS[n] + t for n, t in STILLS]
        shots = ["still"] * len(clock)
    else:
        for name, begins, ends, pace in SHOTS:
            many = round((ends - begins) / pace * RATE)
            clock += [begins + (ends - begins) * k / many for k in range(many)]
            shots += [name] * many
    way, pictures = swing.swings(16), []
    for t in clock:
        pose, (hips, line) = swing.at(t), swing.where(way, t)
        joints = {side: swing.wrist(pose, side, who.bones) for side in ("LEFT", "RIGHT")}
        # What let go hangs there for a moment.
        n, s = swing.found(t)
        since, loose = s - way[n]["holds"], None
        if since > 0:
            hand = "RIGHT" if way[n]["side"] < 0 else "LEFT"
            let = swing.wrist(swing.at(t - since), hand, who.bones)[0]
            loose = [way[n]["top"], [way[n]["end"][k] + (let[k] - (100 if k == 2 else 0)) / 100 for k in range(3)], since]
        # For how long it sticks already, and how much it hangs through: only tight while there is weight on it.
        stuck = s + swing.STICKS
        slack = 0.5 * max(0.0, 1 - s / 0.16) if since <= 0 else 0.5
        pictures.append({"stuck": stuck, "slack": slack, "clock": t, "frame": [[*(pose[b][0] if b in pose else q), *(pose[b][1] if b in pose and pose[b][1] is not None else p)] for b, _, q, p in who.bones], "hips": hips, "loose": loose,
                         "line": line and [joints[line[0]][0], joints[line[0]][1], line[1], line[2]]})
    data = {"bones": [[n, p, *q, *a] for n, p, q, a in who.bones], "points": points, "faces": [f[:3] for f in faces], "holds": holds, "places": places, "picture": picture, "pictures": pictures, "shots": shots, "street": swing.STREET, "rate": RATE}
    path = os.path.join(os.environ["TEMP"], "swing-%d.json" % os.getpid())
    json.dump(data, open(path, "w"))
    os.makedirs(folder, exist_ok=True)
    try:
        done = subprocess.run([BLENDER, "-b", "--factory-startup", "--python-exit-code", "3", "-P", os.path.abspath(__file__), "--", path, folder], capture_output=True, text=True, encoding="utf-8", errors="replace")
        print("\n".join(line for line in done.stdout.splitlines() if line.startswith("film:")))
        if done.returncode:
            sys.exit(done.stdout[-600:] + done.stderr[-2500:])
    finally:
        os.remove(path)


def in_blender():
    import random

    import bpy
    import numpy as np
    from mathutils import Matrix, Quaternion, Vector
    path, folder = sys.argv[sys.argv.index("--") + 1:][:2]
    data, scene = json.load(open(path)), bpy.context.scene
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)
    # Ours to Blender's: y the other way round, meters.
    here = lambda p: Vector((p[0], -p[1], p[2]))  # noqa: E731

    def turned(row):
        x, y, z, w, px, py, pz = row
        return np.array(Matrix.Translation((px, -py, pz)) @ Quaternion((w, -x, y, -z)).to_matrix().to_4x4())

    def paint(name, colour, rough=0.5, metal=0.0, glow=0.0):
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        node = m.node_tree.nodes["Principled BSDF"]
        node.inputs["Base Color"].default_value, node.inputs["Roughness"].default_value, node.inputs["Metallic"].default_value = (*colour, 1), rough, metal
        node.inputs["Emission Color"].default_value, node.inputs["Emission Strength"].default_value = (*colour, 1), glow
        return m

    def shape(name, points, faces, material):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(points, [], faces)
        mesh.materials.append(material)
        thing = bpy.data.objects.new(name, mesh)
        scene.collection.objects.link(thing)
        return thing
    bones, whole = data["bones"], []
    for b in bones:
        m = turned(b[2:])
        whole.append(m if b[1] < 0 else whole[b[1]] @ m)
    away = [np.linalg.inv(m) for m in whole]
    base = np.array([(p[0], -p[1], p[2], 1) for p in data["points"]])
    hold, much = np.zeros((len(base), 4), int), np.zeros((len(base), 4))
    for n, one in enumerate(data["holds"]):
        for k, (bone, weight) in enumerate(one[:4]):
            hold[n, k], much[n, k] = bone, weight
    much /= np.maximum(much.sum(1, keepdims=True), 1e-9)

    def skinned(frame):
        now = []
        for n, b in enumerate(bones):
            m = turned(frame[n])
            now.append(m if b[1] < 0 else now[b[1]] @ m)
        by = np.array([now[n] @ away[n] for n in range(len(bones))])
        return np.einsum("nk,nkij,nj->ni", much, by[hold], base)[:, :3] / 100
    skin = paint("skin", (1, 1, 1), 0.55)
    image = skin.node_tree.nodes.new("ShaderNodeTexImage")
    image.image = bpy.data.images.load(data["picture"])
    image.image.alpha_mode = "NONE"
    skin.node_tree.links.new(image.outputs["Color"], skin.node_tree.nodes["Principled BSDF"].inputs["Base Color"])
    body = shape("body", [tuple(v[:3] / 100) for v in base], [tuple(f) for f in data["faces"]], skin)
    layer = body.data.uv_layers.new(name="uv")
    for loop in body.data.loops:
        u, v = data["places"][loop.vertex_index]
        layer.data[loop.index].uv = (u, 1 - v)
    body.data.polygons.foreach_set("use_smooth", [True] * len(body.data.polygons))
    # ---- the web: two strands around each other
    web = paint("web", (0.93, 0.95, 1.0), 0.4, 0, 0.55)
    strands = []
    for n in range(3):
        curve = bpy.data.curves.new("web", "CURVE")
        curve.dimensions, curve.bevel_depth, curve.bevel_resolution = "3D", (0.011, 0.007, 0.010)[n], 2
        curve.materials.append(web)
        thing = bpy.data.objects.new("web", curve)
        scene.collection.objects.link(thing)
        strands.append(thing)
    splash = []
    for n in range(7):
        curve = bpy.data.curves.new("splash", "CURVE")
        curve.dimensions, curve.bevel_depth, curve.bevel_resolution = "3D", 0.012, 1
        curve.materials.append(web)
        splash.append(bpy.data.objects.new("splash", curve))
        scene.collection.objects.link(splash[-1])

    def drawn(thing, points):
        curve = thing.data
        curve.splines.clear()
        thing.hide_render = not points
        if points:
            line = curve.splines.new("POLY")
            line.points.add(len(points) - 1)
            for q, p in zip(line.points, points):
                q.co = (*p, 1)

    def strung(w, a, b, curls=0.0, swings_=0.0, sags=0.0, t=0.0):
        """Out of the wrist w, through the palm a, to b. `curls`: it spins like a corkscrew while it flies; `swings_`: it is plucked like a string
        when it goes tight; `sags`: how far it hangs through."""
        along = (b - a)
        side = along.cross(Vector((0, 0, 1))).normalized()
        up = side.cross(along).normalized()
        one, two, many = [w], [w], 72
        for k in range(many + 1):
            s = k / many
            belly = math.sin(math.pi * s)
            turn = s * along.length * 1.1 - t * 26
            p = a + along * s
            p += (side * math.cos(turn) + up * math.sin(turn)) * curls * min(1, 5 * s) * (0.35 + 0.65 * s)
            p += side * swings_ * (belly * math.sin(t * 34) + 0.6 * math.sin(2 * math.pi * s) * math.sin(t * 52 + 1) + 0.3 * math.sin(3 * math.pi * s) * math.sin(t * 71))
            p += Vector((0, 0, -sags * belly))
            turn = s * along.length * 5.5
            wide = 0.020 * min(1, 6 * s)
            one.append(p)
            two.append(p + side * wide * math.cos(turn) + up * wide * math.sin(turn))
        return one, two
    # ---- the street
    random.seed(11)
    street, sides = data["street"], [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    walls = []
    for n, (wall, glass) in enumerate((((0.42, 0.26, 0.19), (0.10, 0.14, 0.20)), ((0.50, 0.44, 0.36), (0.09, 0.13, 0.18)), ((0.25, 0.28, 0.33), (0.13, 0.20, 0.28)), ((0.36, 0.20, 0.16), (0.10, 0.13, 0.18)))):
        m = paint("wall %d" % n, wall, 0.75)
        tree, node = m.node_tree, m.node_tree.nodes["Principled BSDF"]
        coords, brick = tree.nodes.new("ShaderNodeTexCoord"), tree.nodes.new("ShaderNodeTexBrick")
        part, both, swap = tree.nodes.new("ShaderNodeSeparateXYZ"), tree.nodes.new("ShaderNodeCombineXYZ"), tree.nodes.new("ShaderNodeMath")
        # Windows on all four sides: across is x and y together.
        tree.links.new(coords.outputs["Object"], part.inputs[0])
        tree.links.new(part.outputs[0], swap.inputs[0])
        tree.links.new(part.outputs[1], swap.inputs[1])
        tree.links.new(swap.outputs[0], both.inputs[0])
        tree.links.new(part.outputs[2], both.inputs[1])
        tree.links.new(both.outputs[0], brick.inputs["Vector"])
        brick.offset, brick.inputs["Scale"].default_value, brick.inputs["Mortar Size"].default_value = 0.0, 1.0, 0.55
        brick.inputs["Brick Width"].default_value, brick.inputs["Row Height"].default_value = 2.6, 3.4
        brick.inputs["Color1"].default_value, brick.inputs["Color2"].default_value, brick.inputs["Mortar"].default_value = (*glass, 1), (*[v * 1.7 for v in glass], 1), (*wall, 1)
        tree.links.new(brick.outputs["Color"], node.inputs["Base Color"])
        rough = tree.nodes.new("ShaderNodeMath")
        rough.operation, rough.inputs[1].default_value, rough.inputs[2].default_value = "MULTIPLY_ADD", 0.65, 0.12
        tree.links.new(brick.outputs["Fac"], rough.inputs[0])
        tree.links.new(rough.outputs[0], node.inputs["Roughness"])
        walls.append(m)
    towers = {-1: [], 1: []}
    for side in (-1, 1):
        y = -90.0
        while y < 480:
            long, deep, high = 16 + random.random() * 16, 14 + random.random() * 10, 46 + random.random() * 46
            xs = sorted((side * street, side * (street + deep)))
            corners = [(x, -(y + b * long), c * high) for x in xs for b in (1, 0) for c in (0, 1)]
            towers[side].append(shape("tower", corners, sides, walls[random.randrange(4)]))
            if random.random() < 0.8:
                ledge = [(x, -(y + b * long), high + c * 1.2) for x in sorted((side * (street - 0.7), side * (street + deep))) for b in (1, 0) for c in (0, 1)]
                towers[side].append(shape("ledge", ledge, sides, walls[random.randrange(4)]))
            y += long + (7 if random.random() < 0.25 else 0.4)
    shape("street", [(-400, 200, 0), (400, 200, 0), (400, -700, 0), (-400, -700, 0)], [(3, 2, 1, 0)], paint("street", (0.09, 0.09, 0.10), 0.55))
    for y in range(-90, 480, 9):
        shape("mark", [(-0.12, -y, 0.02), (0.12, -y, 0.02), (0.12, -y - 4, 0.02), (-0.12, -y - 4, 0.02)], [(3, 2, 1, 0)], paint("mark", (0.75, 0.6, 0.2), 0.6))
    cars = [paint("car %d" % n, c, 0.25, 0.3) for n, c in enumerate(((0.75, 0.55, 0.05), (0.5, 0.05, 0.05), (0.08, 0.12, 0.3), (0.6, 0.6, 0.62)))]
    for n in range(84):
        x, y = random.choice((-6.2, -2.6, 2.6, 6.2)), -80 + n * 6.7
        shape("car", [(x + a * 0.95, -(y + b * 4.4), 0.3 + c * 1.1) for a in (-1, 1) for b in (1, 0) for c in (0, 1)], sides, random.choice(cars))
    world = bpy.data.worlds.new("sky")
    scene.world, world.use_nodes = world, True
    world.node_tree.nodes["Background"].inputs[0].default_value, world.node_tree.nodes["Background"].inputs[1].default_value = (0.42, 0.58, 0.86, 1), 0.9
    for name, turn, power, colour in (("sun", (-0.80, 0.30, 0.0), 6.5, (1, 0.88, 0.70)), ("back", (0.95, 0.0, 0.3), 3.0, (0.75, 0.85, 1.0))):
        light = bpy.data.lights.new(name, "SUN")
        light.energy, light.color, light.angle = power, colour, 0.03
        thing = bpy.data.objects.new(name, light)
        thing.rotation_euler = turn
        scene.collection.objects.link(thing)
    scene.render.engine = "BLENDER_EEVEE"
    scene.eevee.taa_render_samples = 10
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = 0.45
    scene.render.fps = data["rate"]
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera, camera.data.clip_end = camera, 2000

    def sees(at, to, lens=32):
        camera.location, camera.data.lens = at, lens
        camera.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()

    def dressed(one):
        """The body where its hips are, and its web."""
        middle = here(one["hips"])
        foot = middle - Vector((0, 0, 1))
        body.data.vertices.foreach_set("co", (skinned(one["frame"]) + np.array(foot)).ravel())
        body.data.update()
        if one["line"]:
            wrist, knuckle, out, top = one["line"]
            w, a = foot + here(wrist) / 100, foot + here(knuckle) / 100
            tip = a + (here(top) - a) * out
            since = one["stuck"]
            plucked = 0.16 * math.exp(-since * 7) if out >= 1 else 0.0
            first, second = strung(w, a, tip, 0.30 * (1 - out) ** 0.7 + (0.10 * math.exp(-since * 11) if out >= 1 else 0.06), plucked, one["slack"], one["clock"])
            drawn(strands[0], first)
            drawn(strands[1], second)
            # Where it sticks it is splashed on the wall.
            wall = math.copysign(1, here(top).x)
            for n, thing in enumerate(splash):
                angle = n * 2 * math.pi / len(splash) + 0.3 * math.sin(n * 5)
                far = min(since / 0.05, 1) * (0.55 + 0.25 * math.sin(n * 3.7)) if out >= 1 else 0
                root, end = here(top), here(top) + Vector((-wall * 0.02, math.cos(angle) * far, math.sin(angle) * far))
                drawn(thing, [root - Vector((wall * 0.25, 0, 0)) + (here(top) - tip) * 0, (root + end) / 2 - Vector((wall * 0.10, 0, 0)), end] if far else None)
        else:
            for thing in strands[:2] + splash:
                drawn(thing, None)
        if one["loose"] and one["loose"][2] < 0.62:
            top, end, since = here(one["loose"][0]), here(one["loose"][1]), one["loose"][2]
            down, points = since * since * 9, []
            for k in range(65):
                # What was pulled tight jumps back: a wave runs up the line from the end that is free, and it curls up there.
                s = k / 64
                p = top + (end - top) * s * (1 - 0.35 * since)
                wave = (0.25 + 1.5 * since) * math.exp(-((s - 1 + since * 1.9) / 0.22) ** 2) + 0.5 * since * s * s
                points.append(p + Vector((wave * math.sin(s * 30 - since * 30), wave * 0.8 * math.cos(s * 30 - since * 30), -down * s * (0.4 + 0.6 * math.sin(math.pi * min(s, 0.8))))))
            drawn(strands[2], points)
            strands[2].data.bevel_depth = 0.010 * (1 - since / 0.7)
        else:
            drawn(strands[2], None)
        return middle
    pictures = data["pictures"]
    if data["shots"][0] == "still":
        scene.render.resolution_x, scene.render.resolution_y = 560, 520
        for n, one in enumerate(pictures):
            at = dressed(one)
            for k, (off, to) in enumerate(((Vector((-3.7, 0.5, 0.3)), Vector((0, 0, 0.1))), (Vector((1.6, 4.4, 0.9)), Vector((0, 0, 0.2))), (Vector((-1.5, -4.4, -0.7)), Vector((0, 0, 0.2))))):
                sees(at + off, at + to, 40)
                scene.render.filepath = os.path.join(folder, "still-%d-%d.png" % (n, k))
                bpy.ops.render.render(write_still=True)
        print("film: %d stills" % len(pictures))
        return
    scene.render.resolution_x, scene.render.resolution_y = 1120, 630
    which, many = map(int, os.environ.get("SWING_PART", "0/1").split("/"))
    middles = [here(one["hips"]) for one in pictures]
    for n, one in enumerate(pictures):
        if n * many // len(pictures) != which:
            continue
        at, shot = dressed(one), data["shots"][n]
        # The camera is a little late and doesn't take every step with him.
        some = [middles[k] for k in range(max(0, n - 9), min(len(middles), n + 5)) if data["shots"][k] == shot]
        slow = sum(some, Vector()) / len(some)
        for thing in towers[-1]:
            thing.hide_render = shot == "side"
        if shot == "game":
            sees(Vector((slow.x * 0.6, slow.y + 5.4, slow.z + 0.5)), (at + slow) / 2 + Vector((0, -2.0, 0.5)), 27)
        elif shot == "side":
            # Close beside him, a little behind: the houses on that side are out of the way.
            sees(Vector((slow.x - 4.4, slow.y + 2.3, slow.z - 0.3)), (at + slow) / 2 + Vector((0, -0.5, 0.3)), 29)
        elif shot == "front":
            sees(Vector((slow.x * 0.4 + 1.6, slow.y - 6.2, slow.z - 1.6)), (at + slow) / 2 + Vector((0, 0, 0.4)), 32)
        else:
            sees(at + Vector((-3.4, 2.2, 0.3)), at + Vector((0, 0, 0.25)), 36)
        scene.render.filepath = os.path.join(folder, "f%04d.png" % n)
        bpy.ops.render.render(write_still=True)
    print("film: %d pictures" % len(pictures))


if __name__ == "__main__":
    in_blender() if "--" in sys.argv else main()
