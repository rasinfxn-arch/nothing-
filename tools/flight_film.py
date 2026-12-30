"""One flight through a city with every flying animation of tools/flight_set.py: python tools/flight_film.py OUT-FOLDER [stills]

The body is DCUO's art, for private use on this PC: never share the scene. The second half runs inside Blender.
"""
import json
import math
import os
import random
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
RATE, LENGTH = 60, 15.0


def soft(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


def along(points, t):
    """A value over time, smooth from point to point."""
    for (a, x), (b, y) in zip(points, points[1:]):
        if t <= b:
            return x + (y - x) * soft((t - a) / (b - a))
    return points[-1][1]


# What happens when. Speeds in m/s, angles in degrees; turning left counts up.
SPEED = [(0, 0), (1.6, 0), (3.0, 26), (6.3, 36), (6.95, 9), (7.3, 100), (9.6, 90), (10.4, 78), (11.6, 95), (13.2, 95), (14.1, 0), (LENGTH, 0)]
TURN = [(0, 0), (3.6, 0), (5.0, -62), (5.3, -62), (6.8, 18), (7.4, 18), (13.2, 18), (LENGTH, 40)]
NOSE = [(0, 0), (6.3, 0), (6.9, -5), (7.6, 16), (9.3, 12), (9.9, -58), (10.35, -58), (11.2, 0), (LENGTH, 0)]
MOVES = [("Hover", 0, 0), ("Cruise", 1.6, 0.6), ("Hero Fist", 2.9, 0.4), ("Bank Right", 3.7, 0.45), ("Bank Left", 5.4, 0.55), ("Air Brake", 6.3, 0.28), ("Boost", 6.98, 0.11), ("Dive", 9.4, 0.4), ("Boost", 10.45, 0.45), ("Air Brake", 13.15, 0.2), ("Hover", 14.1, 0.6)]


def main():
    sys.path.insert(0, HERE)
    sys.dont_write_bytecode = True
    import flight_set
    from flight import skeleton
    from preview import BLENDER
    body = skeleton()[0]
    points, _, holds, faces = body.mesh()
    frames, way, at = [], [], [0.0, 0.0, 1500.0]
    for n in range(int(LENGTH * RATE)):
        t, now, down = n / RATE, None, 0.0
        for name, begins, takes in MOVES:
            if t >= begins:
                share = soft((t - begins) / takes) if takes else 1
                pose = flight_set.pose(name, t % flight_set.SET[name][0])
                now = pose if now is None else flight_set.mixed(now, pose, share)
                down = down * (1 - share) + (name == "Dive") * share
        frames.append([[*(now[b][0] if b in now else q), *(now[b][1] if b in now and now[b][1] is not None else p)] for b, _, q, p in body.bones])
        turn, nose, speed = math.radians(along(TURN, t)), math.radians(along(NOSE, t)), along(SPEED, t) * 100 / RATE
        at = [at[0] + math.sin(turn) * math.cos(nose) * speed, at[1] - math.cos(turn) * math.cos(nose) * speed, at[2] + math.sin(nose) * speed]
        way.append([*at, turn, nose + down * math.pi / 2, speed * RATE / 100])
    # So high that he pulls out of the dive six meters over the street.
    lift = 600 - min(w[2] for w in way)
    for w in way:
        w[2] += lift
    print("flight: height from %.0f to %.0f m, %.0f m long" % (min(w[2] for w in way) / 100, max(w[2] for w in way) / 100, sum(w[5] for w in way) / RATE))
    data = {"bones": [[n, p, *q, *a] for n, p, q, a in body.bones], "points": points, "faces": faces, "holds": holds, "frames": frames, "way": way}
    path = os.path.join(os.environ["TEMP"], "flight-%d.json" % os.getpid())
    json.dump(data, open(path, "w"))
    os.makedirs(sys.argv[1], exist_ok=True)
    try:
        done = subprocess.run([BLENDER, "-b", "--factory-startup", "--python-exit-code", "3", "-P", os.path.abspath(__file__), "--", path, os.path.abspath(sys.argv[1]), *sys.argv[2:]], capture_output=True, text=True)
        print("\n".join(line for line in done.stdout.splitlines() if line.startswith("film:")))
        if done.returncode:
            sys.exit(done.stdout[-600:] + done.stderr[-2000:])
    finally:
        os.remove(path)


def in_blender():
    import time

    import bpy
    from mathutils import Euler, Matrix, Quaternion, Vector
    path, folder, *stills = sys.argv[sys.argv.index("--") + 1:]
    data, began, scene = json.load(open(path)), time.time(), bpy.context.scene
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)
    random.seed(11)
    way, count = data["way"], len(data["way"])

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

    # The hero.
    bones, rest, whole = data["bones"], [turned(b[2:]) for b in data["bones"]], []
    for n, b in enumerate(bones):
        whole.append(rest[n] if b[1] < 0 else whole[b[1]] @ rest[n])
    frame = bpy.data.armatures.new("hero")
    rig = bpy.data.objects.new("hero", frame)
    scene.collection.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    made = []
    for b, at in zip(bones, whole):
        bone = frame.edit_bones.new(b[0])
        bone.length, bone.matrix = 6, at
        if b[1] >= 0:
            bone.parent = made[b[1]]
        made.append(bone)
    bpy.ops.object.mode_set(mode="OBJECT")
    skins = [paint("suit", (0.03, 0.09, 0.32), 0.35), paint("gold", (0.85, 0.33, 0.03), 0.3, 0.6), paint("dark", (0.03, 0.035, 0.05), 0.4), paint("light", (0.35, 0.42, 0.55), 0.4)]
    skin = shape("body", [(p[0], -p[1], p[2]) for p in data["points"]], [tuple(f[:3]) for f in data["faces"]], *skins)
    skin.data.polygons.foreach_set("material_index", [f[3] % len(skins) for f in data["faces"]])
    skin.data.polygons.foreach_set("use_smooth", [True] * len(data["faces"]))
    groups = [skin.vertex_groups.new(name=b[0]) for b in bones]
    for v, holds in enumerate(data["holds"]):
        for bone, weight in holds:
            groups[bone].add([v], weight, "REPLACE")
    skin.modifiers.new("bones", "ARMATURE").object = rig
    skin.parent = rig
    action = bpy.data.actions.new("flight")
    rig.animation_data_create().action = action
    slot = action.slots.new(id_type="OBJECT", name="hero")
    rig.animation_data.action_slot = slot
    bag = action.layers.new("all").strips.new(type="KEYFRAME").channelbag(slot, ensure=True)

    def curves(what, rows):
        for i in range(len(rows[0])):
            c = bag.fcurves.new(what, index=i)
            c.keyframe_points.add(len(rows))
            c.keyframe_points.foreach_set("co", [x for f, v in enumerate(rows) for x in (1 + f, v[i])])
            c.keyframe_points.foreach_set("interpolation", [1] * len(rows))
            c.update()

    def same_way(rows):
        for a, b in zip(rows, rows[1:]):
            if a.dot(b) < 0:
                b.negate()
        return rows
    for b in range(len(bones)):
        rig.pose.bones[b].rotation_mode = "QUATERNION"
        before = rest[b].inverted()
        basis = [before @ turned(row[b]) for row in data["frames"]]
        curves('pose.bones["%s"].rotation_quaternion' % bones[b][0], same_way([m.to_quaternion() for m in basis]))
        if max(abs(v) for m in basis for v in m.to_translation()) > 0.01:
            curves('pose.bones["%s"].location' % bones[b][0], [m.to_translation() for m in basis])
    rig.rotation_mode = "QUATERNION"
    facing = same_way([Euler((-w[4], 0, w[3]), "XYZ").to_quaternion() for w in way])
    places = [Vector(w[:3]) for w in way]
    curves("rotation_quaternion", facing)
    curves("location", [p - q @ Vector((0, 0, 120)) for p, q in zip(places, facing)])

    # The city: a street grid all along, with room left where he flies.
    walls = [paint("wall %d" % n, c, 0.5) for n, c in enumerate([(0.10, 0.11, 0.15), (0.15, 0.12, 0.12), (0.07, 0.09, 0.13), (0.12, 0.13, 0.14)])]
    lit = [paint("window %d" % n, c, 0.5, 0, 3) for n, c in enumerate([(1.0, 0.55, 0.2), (0.55, 0.75, 1.0)])]
    x0, x1, y0, y1 = (f(p[i] for p in places) + s for i, f, s in ((0, min, -9000), (0, max, 9000), (1, min, -16000), (1, max, 5000)))
    shape("ground", [(x0 - 60000, y0 - 60000, 0), (x1 + 60000, y0 - 60000, 0), (x1 + 60000, y1 + 60000, 0), (x0 - 60000, y1 + 60000, 0)], [(0, 1, 2, 3)], paint("ground", (0.045, 0.05, 0.06), 0.4))
    box, sides = [[], [], [], []], [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    box_faces, panes, pane_faces, few = [[], [], [], []], [[], []], [[], []], places[::4]
    x = x0
    while x < x1:
        y = y0
        while y < y1:
            wide, deep = random.uniform(900, 1500), random.uniform(900, 1500)
            near = [p for p in few if x - 420 < p.x < x + wide + 420 and y - 420 < p.y < y + deep + 420]
            tall = random.uniform(900, 3400) * (1.6 if random.random() < 0.12 else 1)
            if near:
                tall = min(tall, min(p.z for p in near) - 500)
            if tall > 300:
                k = random.randrange(4)
                first = len(box[k])
                box[k] += [(a, b, c) for a in (x, x + wide) for b in (y, y + deep) for c in (0, tall)]
                box_faces[k] += [tuple(first + v for v in s) for s in sides]
                if min((p - Vector((x, y, p.z))).length for p in few) < 7000:
                    for floor in range(1, int(tall // 170)):
                        for wall in range(4):
                            for col in range(1, int((wide if wall < 2 else deep) // 150)):
                                if random.random() < 0.2:
                                    j, u, c = random.random() < 0.35, col * 150 - 40, floor * 170
                                    spot = [lambda u, c: (x + u, y - 4, c), lambda u, c: (x + u, y + deep + 4, c), lambda u, c: (x - 4, y + u, c), lambda u, c: (x + wide + 4, y + u, c)][wall]
                                    v = len(panes[j])
                                    panes[j] += [spot(u, c), spot(u + 70, c), spot(u + 70, c + 95), spot(u, c + 95)]
                                    pane_faces[j].append((v, v + 1, v + 2, v + 3))
            y += deep + random.choice((250, 250, 1100))
        x += 1500 + random.choice((250, 900))
    for k in range(4):
        shape("houses", box[k], box_faces[k], walls[k])
    for j in range(2):
        shape("windows", panes[j], pane_faces[j], lit[j])

    # Air that hangs there: at speed it becomes streaks. Longer where he is faster.
    drops, drop_faces = [], []
    for n in range(0, count - 1):
        speed = way[n][5]
        if speed < 20:
            continue
        ahead = (places[n + 1] - places[n]).normalized()
        across = ahead.cross(Vector((0, 0, 1)))
        across = across.normalized() if across.length > 0.05 else Vector((1, 0, 0))
        above = across.cross(ahead)
        for _ in range(3):
            angle, far, long = random.uniform(0, 6.283), random.uniform(140, 900), speed * random.uniform(1.2, 3.4)
            p = places[n] + (across * math.cos(angle) + above * math.sin(angle)) * far + ahead * random.uniform(-80, 80)
            v, thin = len(drops), 0.5 + far * 0.0012
            drops += [p, p + across * thin, p + above * thin, p + ahead * long]
            drop_faces += [(v, v + 1, v + 3), (v + 1, v + 2, v + 3), (v + 2, v, v + 3)]
    shape("wind", [tuple(p) for p in drops], drop_faces, paint("wind", (0.7, 0.85, 1.0), 0.5, 0, 1.4))

    # He goes off from the wind-up: rings that stay behind in the air.
    many, off = 72, 424
    ring = [(math.cos(k * 2 * math.pi / many) * r, math.sin(k * 2 * math.pi / many) * r, z) for r, z in ((0.9, 0), (1, 0.06), (1.03, 0)) for k in range(many)]
    ring_faces = [(a * many + k, a * many + (k + 1) % many, (a + 1) * many + (k + 1) % many, (a + 1) * many + k) for a in range(2) for k in range(many)]
    mist = paint("ring", (0.75, 0.87, 1.0), 1, 0, 1.6)
    mist.node_tree.nodes["Principled BSDF"].inputs["Alpha"].default_value, mist.surface_render_method = 0.35, "BLENDED"
    for late, most in ((0, 520), (4, 330), (9, 210)):
        thing = shape("ring", ring, ring_faces, mist)
        thing.location = places[off + late]
        thing.rotation_mode, thing.rotation_quaternion = "QUATERNION", (places[off + late + 1] - places[off + late]).to_track_quat("Z", "Y")
        for f, size in ((off + late, 0.01), (off + late + 1, 60), (off + late + 12, most * 0.8), (off + late + 40, most)):
            thing.scale = (size, size, size if f < off + late + 40 else 0.01)
            thing.keyframe_insert("scale", frame=f + 1)

    world = bpy.data.worlds.new("evening")
    scene.world = world
    world.use_nodes = True
    nodes, links = world.node_tree.nodes, world.node_tree.links
    where, split, ramp = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeSeparateXYZ"), nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[0].color = 0.0, (0.85, 0.32, 0.12, 1)
    ramp.color_ramp.elements[1].position, ramp.color_ramp.elements[1].color = 0.55, (0.03, 0.07, 0.22, 1)
    ramp.color_ramp.elements.new(0.16).color = (0.35, 0.20, 0.30, 1)
    links.new(where.outputs["Generated"], split.inputs[0])
    links.new(split.outputs["Z"], ramp.inputs[0])
    links.new(ramp.outputs[0], nodes["Background"].inputs["Color"])
    nodes["Background"].inputs["Strength"].default_value = 0.8
    for name, strength, colour, turn in (("sun", 3.2, (1, 0.62, 0.36), (62, 0, 38)), ("rim", 2.6, (0.45, 0.65, 1), (60, 0, 190))):
        lamp = bpy.data.lights.new(name, "SUN")
        lamp.energy, lamp.color, lamp.angle = strength, colour, 0.02
        thing = bpy.data.objects.new(name, lamp)
        thing.rotation_euler = [math.radians(a) for a in turn]
        scene.collection.objects.link(thing)

    # A chasing camera: behind, falling back when he shoots off, rolling a little into his turns, shaking with the speed.
    def noise(s, seed):
        return sum(math.sin(s * f + seed * g) * h for f, g, h in ((23.1, 1.7, 0.45), (41.7, 2.9, 0.33), (67.3, 4.3, 0.22)))
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera, camera.data.clip_end, camera.data.clip_start, camera.rotation_mode = camera, 200000, 5, "QUATERNION"
    behind, back_by, roll, last, rows, lenses = way[0][3], 330.0, 0.0, None, ([], []), []
    for n, w in enumerate(way):
        t, speed = n / RATE, w[5]
        before = way[max(n - 1, 0)]
        push = max(0.0, (speed - before[5]) * RATE)
        behind += (w[3] - behind) * (1 - math.exp(-3.6 / RATE))
        back_by += (330 + speed * 1.1 + min(push, 90) * 2.2 - back_by) * (1 - math.exp(-5 / RATE))
        roll += ((w[3] - before[3]) * RATE * 0.16 - roll) * (1 - math.exp(-5 / RATE))
        # Around him from the front at first, and again when he stops.
        circle = math.radians(152 * (1 - soft((t - 0.3) / 2.6)) + 26 * soft((t - 2.6) / 1.4) * (1 - soft((t - 9.2) / 0.8)) + 62 * soft((t - 13.2) / 1.5))
        angle = behind + circle
        nose = math.radians(along(NOSE, t))
        away = Vector((-math.sin(angle) * math.cos(nose * 0.8), math.cos(angle) * math.cos(nose * 0.8), -math.sin(nose * 0.8)))
        rough = 0.05 + min(speed / 95, 1) ** 1.6 * 0.55 + min(push / 90, 1) * 0.9
        at = places[n] + away * back_by + Vector((0, 0, 62)) + Vector([noise(t, k) * 9 * rough for k in (1, 2, 3)])
        at.z = max(at.z, 60)
        ahead = Vector((math.sin(w[3]) * math.cos(nose), -math.cos(w[3]) * math.cos(nose), math.sin(nose)))
        q = (at - (places[n] + ahead * min(speed * 2.2, 190))).to_track_quat("Z", "Y") @ Quaternion((0, 0, 1), roll)
        for axis, k, most in (((1, 0, 0), 4, 1.5), ((0, 1, 0), 5, 1.3), ((0, 0, 1), 6, 2.4)):
            q = q @ Quaternion(axis, math.radians(noise(t * 0.93, k) * most * rough))
        if last is not None and q.dot(last) < 0:
            q.negate()
        last = q
        rows[0].append(at)
        rows[1].append(q)
        lenses.append(34 - 13 * min(speed / 95, 1))
    for n in range(count):
        camera.location, camera.rotation_quaternion, camera.data.lens = rows[0][n], rows[1][n], lenses[n]
        camera.keyframe_insert("location", frame=n + 1)
        camera.keyframe_insert("rotation_quaternion", frame=n + 1)
        camera.data.keyframe_insert("lens", frame=n + 1)

    scene.frame_start, scene.frame_end, scene.render.fps, scene.render.engine = 1, count, RATE, "BLENDER_EEVEE"
    scene.eevee.taa_render_samples = 8
    scene.render.resolution_x, scene.render.resolution_y, scene.view_settings.view_transform, scene.view_settings.exposure = 1280, 720, "AgX", 0.35
    ready = time.time() - began
    if stills:
        for n in stills:
            scene.frame_set(int(n))
            scene.render.image_settings.file_format = "PNG"
            scene.render.filepath = os.path.join(folder, "flight-%03d.png" % int(n))
            bpy.ops.render.render(write_still=True)
    else:
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(folder, "flight.blend"))
        kept = scene.render.image_settings
        kept.media_type = "VIDEO"
        kept.file_format = "FFMPEG"
        scene.render.ffmpeg.format, scene.render.ffmpeg.codec, scene.render.ffmpeg.constant_rate_factor = "MPEG4", "H264", "HIGH"
        scene.render.filepath, scene.render.use_file_extension = os.path.join(folder, "flight.mp4"), False
        bpy.ops.render.render(animation=True)
    print("film: ready after %.0f s, %d pictures in %.0f s" % (ready, len(stills) or count, time.time() - began - ready))


if __name__ == "__main__":
    in_blender() if "--" in sys.argv and "bpy" in sys.modules else main()
