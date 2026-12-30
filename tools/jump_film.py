"""A film of the super jump (tools/superjump.py) in Blender: python tools/jump_film.py OUT-FOLDER [picture numbers for stills]

The body is DCUO's art, for private use on this PC: never share what this makes. The second half runs inside Blender.
"""
import json
import math
import os
import random
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
RATE = 60


def main():
    sys.path.insert(0, HERE)
    sys.dont_write_bytecode = True
    import motion
    import superjump as jump
    from package import COOKED
    from preview import BLENDER, BODY
    body = motion.Skeleton(os.path.join(COOKED, BODY))
    points, _, holds, faces = body.mesh()

    def rows(poses):
        out = []
        for pose in poses:
            row = []
            for bone, _, turn, place in body.bones:
                q, p = pose.get(bone, (turn, None))
                row.append([*q, *(p if p is not None else place)])
            out.append(row)
        return out
    data = {"bones": [[n, p, *q, *a] for n, p, q, a in body.bones], "points": points, "faces": faces, "holds": holds, "frames": rows(jump.clip("jump", RATE)),
            "rise": [jump.height(n / RATE) for n in range(int(jump.LENGTH * RATE))], "launch": int(jump.HOLD * RATE)}
    path = os.path.join(os.environ["TEMP"], "jump-%d.json" % os.getpid())
    json.dump(data, open(path, "w"))
    os.makedirs(sys.argv[1], exist_ok=True)
    try:
        done = subprocess.run([BLENDER, "-b", "--factory-startup", "--python-exit-code", "3", "-P", os.path.abspath(__file__), "--", path, os.path.abspath(sys.argv[1]), *sys.argv[2:]], capture_output=True, text=True)
        print("\n".join([line for line in done.stdout.splitlines() if line.startswith("film:")]))
        if done.returncode:
            sys.exit(done.stdout[-600:] + done.stderr[-2000:])
    finally:
        os.remove(path)


def in_blender():
    import time

    import bpy
    from mathutils import Matrix, Quaternion, Vector
    path, folder, *stills = sys.argv[sys.argv.index("--") + 1:]
    data, began, scene = json.load(open(path)), time.time(), bpy.context.scene
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)
    count, launch, rise = len(data["frames"]), data["launch"], data["rise"]
    random.seed(4)

    def local(row):
        x, y, z, w, px, py, pz = row
        return Matrix.Translation((px, -py, pz)) @ Quaternion((w, -x, y, -z)).to_matrix().to_4x4()

    def paint(name, colour, rough=0.5, metal=0.0, glow=0.0, see=1.0):
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        node = m.node_tree.nodes["Principled BSDF"]
        node.inputs["Base Color"].default_value = (*colour, 1)
        node.inputs["Roughness"].default_value, node.inputs["Metallic"].default_value = rough, metal
        node.inputs["Emission Color"].default_value, node.inputs["Emission Strength"].default_value = (*colour, 1), glow
        m.diffuse_color = (*colour, 1)
        if see < 1:
            node.inputs["Alpha"].default_value = see
            m.surface_render_method = "BLENDED"
        return m

    def shape(name, points, faces, material, place=(0, 0, 0)):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(points, [], faces)
        mesh.materials.append(material)
        thing = bpy.data.objects.new(name, mesh)
        thing.location = place
        scene.collection.objects.link(thing)
        return thing

    def keys(thing, what, rows):
        for frame, value in rows:
            setattr(thing, what, value)
            thing.keyframe_insert(what, frame=frame)

    # The hero.
    bones, rest, whole = data["bones"], [local(b[2:]) for b in data["bones"]], []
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
    mesh = bpy.data.meshes.new("body")
    mesh.from_pydata([(p[0], -p[1], p[2]) for p in data["points"]], [], [tuple(f[:3]) for f in data["faces"]])
    for m in skins:
        mesh.materials.append(m)
    mesh.polygons.foreach_set("material_index", [f[3] % len(skins) for f in data["faces"]])
    mesh.polygons.foreach_set("use_smooth", [True] * len(data["faces"]))
    skin = bpy.data.objects.new("body", mesh)
    scene.collection.objects.link(skin)
    groups = [skin.vertex_groups.new(name=b[0]) for b in bones]
    for v, holds in enumerate(data["holds"]):
        for bone, weight in holds:
            groups[bone].add([v], weight, "REPLACE")
    skin.modifiers.new("bones", "ARMATURE").object = rig
    skin.parent = rig
    action = bpy.data.actions.new("super jump")
    rig.animation_data_create().action = action
    slot = action.slots.new(id_type="OBJECT", name="hero")
    rig.animation_data.action_slot = slot
    bag = action.layers.new("all").strips.new(type="KEYFRAME").channelbag(slot, ensure=True)

    def curve(what, index, values):
        c = bag.fcurves.new(what, index=index)
        c.keyframe_points.add(len(values))
        c.keyframe_points.foreach_set("co", [x for f, v in enumerate(values) for x in (1 + f, v)])
        c.keyframe_points.foreach_set("interpolation", [1] * len(values))
        c.update()
    for b in range(len(bones)):
        rig.pose.bones[b].rotation_mode = "QUATERNION"
        turned, values, before = rest[b].inverted(), [], None
        for row in data["frames"]:
            basis = turned @ local(row[b])
            q = basis.to_quaternion()
            if before is not None and q.dot(before) < 0:
                q.negate()
            before = q
            values.append((*q, *basis.to_translation()))
        for i in range(4):
            curve('pose.bones["%s"].rotation_quaternion' % bones[b][0], i, [v[i] for v in values])
        if max(abs(v[4 + i]) for v in values for i in range(3)) > 0.01:
            for i in range(3):
                curve('pose.bones["%s"].location' % bones[b][0], i, [v[4 + i] for v in values])
    curve("location", 2, rise)

    # A street, for a feeling of height.
    ground, walls = paint("ground", (0.045, 0.05, 0.06), 0.35), [paint("wall %d" % n, c, 0.6) for n, c in enumerate([(0.10, 0.11, 0.15), (0.14, 0.12, 0.13), (0.07, 0.09, 0.13)])]
    lit = [paint("window %d" % n, c, 0.5, 0, 3.5) for n, c in enumerate([(1.0, 0.55, 0.2), (0.55, 0.75, 1.0)])]
    shape("ground", [(-30000, -30000, 0), (30000, -30000, 0), (30000, 30000, 0), (-30000, 30000, 0)], [(0, 1, 2, 3)], ground)
    line = paint("line", (0.5, 0.5, 0.45), 0.6)
    for n in range(-12, 13):
        shape("line", [(-90, -6, 0.5), (90, -6, 0.5), (90, 6, 0.5), (-90, 6, 0.5)], [(0, 1, 2, 3)], line, (n * 330, 260, 0))
    BOX = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    for row, near in ((1, 900), (2, 2500), (3, 4600)):
        x = -7000
        while x < 7000:
            wide, tall, deep = random.uniform(600, 1100), random.uniform(700, 1500) * (0.75 + 0.35 * row), 900
            corners = [(a, b, c) for a in (0, wide) for b in (0, deep) for c in (0, tall)]
            shape("house", corners, BOX, random.choice(walls), (x, near, 0))
            some, sides = [], []
            for floor in range(1, int(tall // 130)):
                for col in range(1, int(wide // 110)):
                    if random.random() < 0.3:
                        a, c, at = col * 110 - 25, floor * 130, len(some)
                        some += [(a, -3, c), (a + 50, -3, c), (a + 50, -3, c + 70), (a, -3, c + 70)]
                        sides.append((at, at + 1, at + 2, at + 3))
            if sides:
                shape("windows", some, sides, random.choice(lit), (x, near, 0))
            x += wide + random.uniform(60, 220)

    # Held down: small stones lift off. Let go: a ring, dust, and streaks along the way up.
    stone, air = paint("stone", (0.12, 0.12, 0.13), 0.8), paint("air", (0.75, 0.85, 1.0), 0.5, 0, 2.2, 0.3)
    dust, streak = paint("dust", (0.42, 0.40, 0.38), 1, 0, 0, 0.3), paint("streak", (0.6, 0.8, 1.0), 0.5, 0, 7, 0.55)
    for _ in range(26):
        angle, far, size = random.uniform(0, 6.283), random.uniform(45, 170), random.uniform(1.5, 5)
        cube = [(a * size, b * size, c * size) for a in (-1, 1) for b in (-1, 1) for c in (-1, 1)]
        thing, start = shape("stone", cube, BOX, stone), random.randint(45, 110)
        x, y = math.cos(angle) * far, math.sin(angle) * far
        keys(thing, "location", [(start, (x, y, size)), (launch, (x * 0.95, y * 0.95, random.uniform(12, 65))), (launch + 22, (x * 3.6, y * 3.6, random.uniform(40, 130))), (launch + 55, (x * 4.6, y * 4.6, size))])
        keys(thing, "rotation_euler", [(start, (0, 0, 0)), (launch, (1, 2, 1)), (launch + 55, (9, 7, 5))])
    # The ground gives way: cracks run out from the feet, and slabs of it fly.
    hot = paint("crack", (1.0, 0.35, 0.08), 0.5, 0, 9)
    for k in range(17):
        angle, far = k * 2 * math.pi / 17 + random.uniform(-0.14, 0.14), random.uniform(190, 520)
        left, right, bend, steps = [], [], angle, 9
        x = y = 0.0
        for n in range(steps + 1):
            broad = 7.5 * (1 - n / steps) + 0.3
            left.append((x - math.sin(bend) * broad, y + math.cos(bend) * broad, 0.9))
            right.append((x + math.sin(bend) * broad, y - math.cos(bend) * broad, 0.9))
            bend = angle + random.uniform(-0.55, 0.55)
            x, y = x + math.cos(bend) * far / steps, y + math.sin(bend) * far / steps
        thing = shape("crack", left + right, [(n, n + 1, n + steps + 2, n + steps + 1) for n in range(steps)], hot)
        keys(thing, "scale", [(95, (0, 0, 1)), (launch - 8, (0.2, 0.2, 1)), (launch, (0.34, 0.34, 1)), (launch + 4, (1, 1, 1))])
    hot_strength = hot.node_tree.nodes["Principled BSDF"].inputs["Emission Strength"]
    for f, v in ((95, 2), (launch, 6), (launch + 2, 30), (launch + 30, 5), (launch + 110, 0.4)):
        hot_strength.default_value = v
        hot_strength.keyframe_insert("default_value", frame=f)
    for _ in range(34):
        angle, size, thick = random.uniform(0, 6.283), random.uniform(9, 30), random.uniform(3, 8)
        thing = shape("slab", [(a * size, b * size * 0.7, c * thick) for a in (-1, 1) for b in (-1, 1) for c in (-1, 1)], BOX, stone)
        out, up, at0 = random.uniform(240, 900), random.uniform(420, 1150), random.uniform(30, 120)
        x, y = math.cos(angle), math.sin(angle)
        rows, turns, spin = [(launch, (x * at0, y * at0, -thick))], [(launch, (0, 0, 0))], [random.uniform(-7, 7) for _ in range(3)]
        for f in range(3, 130, 5):
            s = f / RATE
            z = max(thick, up * s - 520 * s * s)
            rows.append((launch + f, (x * (at0 + out * min(s, up / 520)), y * (at0 + out * min(s, up / 520)), z)))
            turns.append((launch + f, tuple(v * min(s, up / 520) for v in spin)))
        keys(thing, "location", rows)
        keys(thing, "rotation_euler", turns)
    burst = bpy.data.lights.new("burst", "POINT")
    burst.color, burst.shadow_soft_size = (1, 0.72, 0.45), 40
    flash = bpy.data.objects.new("burst", burst)
    flash.location = (0, -60, 60)
    scene.collection.objects.link(flash)
    for f, v in ((90, 0), (launch - 2, 2e5), (launch + 1, 1.8e7), (launch + 5, 8e6), (launch + 24, 0)):
        burst.energy = v
        burst.keyframe_insert("energy", frame=f)
    many = 72
    ring_points = [(math.cos(k * 2 * math.pi / many) * r, math.sin(k * 2 * math.pi / many) * r, z) for r, z in ((0.8, 0), (1, 9), (1.06, 0)) for k in range(many)]
    ring_faces = [(a * many + k, a * many + (k + 1) % many, (a + 1) * many + (k + 1) % many, (a + 1) * many + k) for a in range(2) for k in range(many)]
    for late, most in ((0, 2300), (5, 1300), (12, 800)):
        ring = shape("ring", ring_points, ring_faces, air, (0, 0, 4 + late))
        keys(ring, "scale", [(launch + 1 + late, (0, 0, 0)), (launch + 3 + late, (160, 160, 5)), (launch + 13 + late, (most * 0.72, most * 0.72, 3)), (launch + 34 + late, (most, most, 0))])
    # He goes through his own noise: a second boom, up in the air.
    mist = paint("mist", (0.8, 0.88, 1.0), 1, 0, 0.7, 0.16)
    thin = [(math.cos(k * 2 * math.pi / many) * r, math.sin(k * 2 * math.pi / many) * r, z) for r, z in ((0.93, 0), (1, 5), (1.03, 0)) for k in range(many)]
    boom = next(f for f in range(launch, count) if rise[f] > 950)
    for late, most, up in ((0, 620, 0), (3, 380, -110)):
        ring = shape("boom", thin, ring_faces, mist, (0, 0, rise[boom] + 60 + up))
        keys(ring, "scale", [(boom + late, (0, 0, 0)), (boom + 2 + late, (110, 110, 3)), (boom + 14 + late, (most * 0.8, most * 0.8, 2)), (boom + 38 + late, (most, most, 0))])
    for n in range(110):
        angle, size = random.uniform(0, 6.283), random.uniform(26, 78)
        bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=2, radius=1)
        puff = bpy.context.object
        puff.data.materials.append(dust)
        for p in puff.data.polygons:
            p.use_smooth = True
        x, y, far = math.cos(angle), math.sin(angle), random.uniform(260, 1050) if n % 3 else random.uniform(15, 80)
        tall = 60 if n % 3 else random.uniform(150, 700)
        keys(puff, "location", [(launch, (x * 20, y * 20, 6)), (launch + 14, (x * far * 0.75, y * far * 0.75, tall * 0.55)), (launch + 95, (x * far, y * far, tall))])
        keys(puff, "scale", [(launch, (0, 0, 0)), (launch + 10, (size, size, size * 0.7)), (launch + 45, (size * 1.4, size * 1.4, size)), (launch + 95, (0, 0, 0))])
    speed = [0] + [(b - a) * RATE for a, b in zip(rise, rise[1:])]
    for _ in range(38):
        angle, far, low = random.uniform(0, 6.283), random.uniform(28, 120), random.uniform(-190, -20)
        thing = shape("streak", [(-0.9, 0, 0), (0.9, 0, 0), (0, 0.9, 0), (0, 0, -1)], [(0, 1, 2), (0, 3, 1), (1, 3, 2), (2, 3, 0)], streak)
        thing.parent = rig
        thing.location = (math.cos(angle) * far, math.sin(angle) * far, 134 + low)
        keys(thing, "scale", [(f + 1, (1, 1, max(0.0, speed[f] / 9000) * random.uniform(500, 1000))) if speed[f] > 350 else (f + 1, (0, 0, 0)) for f in range(launch - 1, count, 4)])

    # Evening light.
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
    for name, strength, colour, turn in (("sun", 3.2, (1, 0.62, 0.36), (62, 0, 38)), ("rim", 2.4, (0.45, 0.65, 1), (68, 0, 205))):
        lamp = bpy.data.lights.new(name, "SUN")
        lamp.energy, lamp.color, lamp.angle = strength, colour, 0.02
        thing = bpy.data.objects.new(name, lamp)
        thing.rotation_euler = [math.radians(a) for a in turn]
        scene.collection.objects.link(thing)

    def noise(s, seed):
        return sum(math.sin(s * f + seed * g) * h for f, g, h in ((23.1, 1.7, 0.45), (41.7, 2.9, 0.33), (67.3, 4.3, 0.22))) if seed < 10 else sum(math.sin(s * f + seed * g) * h for f, g, h in ((1.3, 1.1, 0.6), (2.9, 2.3, 0.4)))

    def held(thing, at, aim, s, jolt):
        """Holds a camera like a person does whose ground shakes: it moves, and it tilts and rolls even more."""
        thing.location = at + Vector([noise(s, k) * 15 * jolt + noise(s, 10 + k) * 2.2 for k in (1, 2, 3)])
        way = (at - aim).to_track_quat("Z", "Y")
        for axis, k, most in (((1, 0, 0), 4, 2.6), ((0, 1, 0), 5, 2.2), ((0, 0, 1), 6, 4.2)):
            way = way @ Quaternion(axis, math.radians(noise(s * 0.93, k) * most * jolt + noise(s, 10 + k) * 0.5))
        thing.rotation_quaternion = way

    def felt(after):
        """The rumble while it is held, the blow, the boom overhead, and the wind for as long as it is fast."""
        if after < 0:
            return 0.55 * ease((after + 2.6) / 2.6) ** 2 + 0.35 * ease((after + 0.3) / 0.3)
        there = after - (boom - launch) / RATE
        wind = 0.42 * min(speed[min(launch + int(after * RATE), count - 1)] / 5000, 1)
        return 2.3 * math.exp(-4.2 * after) + 0.5 * math.exp(-1.4 * after) + (1.1 * math.exp(-5 * there) if there > 0 else 0) + wind

    # The camera is a person on the street that gets left behind, then catches up.
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera, camera.data.clip_end, camera.data.clip_start = camera, 60000, 5
    lift, look = 0.0, 95.0
    ease = lambda x: min(max(x, 0), 1) ** 2 * (3 - 2 * min(max(x, 0), 1))  # noqa: E731
    camera.rotation_mode = "QUATERNION"
    for f in range(count):
        t, after = f / RATE, (f - launch) / RATE
        body_at = rise[f] + (92 - 22 * ease(t / 0.6) if after < 0 else 70 + 64 * ease(after / 0.15))
        lift += (rise[f] - lift) * (1 - math.exp(-(2.3 + 4.5 * ease((after - 0.25) / 0.5)) / RATE))
        look += (body_at - look) * (1 - math.exp(-(24 if after > 0 else 6) / RATE))
        far = 560 - 190 * ease(t / 3) if after < 0 else 370 + 190 * ease(after / 0.5) - 110 * ease((after - 1.4) / 1.8)
        side = math.radians(32 - 12 * t if after < 0 else -4 - 26 * ease(after / 3.2))
        shake = 0
        at = Vector((math.sin(side) * far + shake * math.sin(57 * t), -math.cos(side) * far + shake * 0.6 * math.sin(71 * t + 2), 52 + lift + 60 * ease((after - 0.8) / 2) + shake * math.sin(83 * t + 1)))
        held(camera, at, Vector((0, 0, look)), t, felt(after))
        camera.data.lens = 33 if after < 0 else 33 - 14 * math.exp(-2 * after) * ease(after / 0.08)
        camera.keyframe_insert("location", frame=f + 1)
        camera.keyframe_insert("rotation_quaternion", frame=f + 1)
        camera.data.keyframe_insert("lens", frame=f + 1)

    scene.frame_start, scene.frame_end, scene.render.fps = 1, count, RATE
    scene.render.engine = "BLENDER_EEVEE"
    scene.eevee.taa_render_samples = 12
    scene.render.resolution_x, scene.render.resolution_y = 1280, 720
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = 0.15
    name = "super-jump"
    if "--slow" in stills:
        # The same moment again from down the street, two and a half times slower.
        stills.remove("--slow")
        name = "super-jump-slow"
        other = bpy.data.objects.new("street", bpy.data.cameras.new("street"))
        scene.collection.objects.link(other)
        scene.camera, other.data.lens, other.data.clip_end = other, 26, 60000
        other.rotation_mode = "QUATERNION"
        for f in range(launch - 24, launch + 76):
            after = (f - launch) / RATE
            shake = 0
            at = Vector((430 + shake * math.sin(50 * after), -860 + 60 * after, 34 + shake * 0.7 * math.sin(77 * after + 1)))
            # The blow needs a moment to get down the street.
            late = after - 0.05
            held(other, at, Vector((0, 0, 150 + 190 * ease(after / 0.35))), after * 0.8 + 5, 0.3 if late < 0 else 0.25 + 2.4 * math.exp(-3.2 * late))
            other.keyframe_insert("location", frame=f + 1)
            other.keyframe_insert("rotation_quaternion", frame=f + 1)
        if not stills:
            scene.render.frame_map_old, scene.render.frame_map_new = 100, 250
            scene.frame_start, scene.frame_end = int((launch - 22) * 2.5), int((launch + 74) * 2.5)
    if stills:
        for n in stills:
            scene.frame_set(int(n))
            scene.render.image_settings.file_format = "PNG"
            scene.render.filepath = os.path.join(folder, name + "-%03d.png" % int(n))
            bpy.ops.render.render(write_still=True)
    else:
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(folder, name + ".blend"))
        kept = scene.render.image_settings
        kept.media_type = "VIDEO"
        kept.file_format = "FFMPEG"
        scene.render.ffmpeg.format, scene.render.ffmpeg.codec, scene.render.ffmpeg.constant_rate_factor = "MPEG4", "H264", "HIGH"
        scene.render.filepath, scene.render.use_file_extension = os.path.join(folder, name + ".mp4"), False
        bpy.ops.render.render(animation=True)
    print("film: %d pictures, %.0f s" % (len(stills) or count, time.time() - began))


if __name__ == "__main__":
    in_blender() if "--" in sys.argv and "bpy" in sys.modules else main()
