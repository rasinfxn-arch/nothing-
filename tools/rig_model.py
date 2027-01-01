"""Gives a person's model that is only a shape its bones, so that tools/custom_hero.py can put it on DCUO's.

    python tools/rig_model.py MODEL.obj PICTURE.png OUT.glb [LOOK.png]

It has to stand upright with its arms half down, looking at you, both sides alike. Where the joints are is measured: how high they are is a
share of how tall somebody is, and where they are in there is the middle of a cut through the body. The fingers are the five ends of a hand.
"""
import heapq
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def outside():
    sys.path.insert(0, HERE)
    sys.dont_write_bytecode = True
    from preview import BLENDER
    run = subprocess.run([BLENDER, "-b", "--factory-startup", "--python-exit-code", "3", "-P", os.path.abspath(__file__), "--", *map(os.path.abspath, sys.argv[1:])], capture_output=True, text=True, errors="replace")
    print("\n".join(line for line in run.stdout.splitlines() if line.startswith("RIG")))
    if run.returncode:
        sys.exit(run.stdout[-600:] + run.stderr[-1800:])


# So high, as a share of the whole, and so far to the side: a guess that the cuts make exact.
TRUNK = {"Hips": 0.535, "Spine": 0.60, "Spine1": 0.67, "Spine2": 0.745, "Neck": 0.855, "Head": 0.895}
ARM = {"Arm": (0.100, 0.793), "ForeArm": (0.198, 0.725), "Hand": (0.307, 0.644)}
LEG = {"UpLeg": (0.050, 0.520), "Leg": (0.055, 0.295), "Foot": (0.055, 0.052)}
FINGERS = ("Thumb", "Index", "Middle", "Ring", "Pinky")


def inside():
    import math

    import bpy
    import numpy as np
    from mathutils import Vector
    args = sys.argv[sys.argv.index("--") + 1:]
    path, picture, out = args[:3]
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    bpy.ops.wm.obj_import(filepath=path)
    body = next(o for o in bpy.data.objects if o.type == "MESH")
    bpy.context.view_layer.objects.active = body
    body.select_set(True)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    # Where the picture has a seam the points are there twice: one skin holds together, the places on the picture stay.
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.remove_doubles(threshold=0.0004)
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    mesh = body.data
    P = np.array([v.co[:] for v in mesh.vertices])
    P -= [(P[:, 0].min() + P[:, 0].max()) / 2, 0, P[:, 2].min()]
    for v, p in zip(mesh.vertices, P):
        v.co = p
    tall = P[:, 2].max()
    ends = np.array([e.vertices[:] for e in mesh.edges])

    def cut(at, along, reach):
        """The middle of a cut through what is that near."""
        at, along = np.array(at, float), np.array(along, float) / np.linalg.norm(along)
        d = (P - at) @ along
        a, b = d[ends[:, 0]], d[ends[:, 1]]
        some = a * b < 0
        t = a[some] / (a[some] - b[some])
        hit = P[ends[some, 0]] + (P[ends[some, 1]] - P[ends[some, 0]]) * t[:, None]
        hit = hit[np.linalg.norm((hit - at) * [1, 0.35, 1], axis=1) < reach]
        return (hit.min(0) + hit.max(0)) / 2 if len(hit) > 3 else at

    J = {}
    for name, high in TRUNK.items():
        c = cut((0, 0, high * tall), (0, 0, 1), 0.20 if name != "Head" else 0.13)
        J[name] = np.array([0, c[1] + (0.02 if name not in ("Neck", "Head") else 0.01), high * tall])
    J["HeadTop"] = np.array([0, J["Head"][1], tall])
    arm = {n: np.array([x * tall, 0, z * tall]) for n, (x, z) in ARM.items()}
    arm["Hand"][1] = arm["ForeArm"][1] = arm["Arm"][1] = cut(arm["ForeArm"], arm["Hand"] - arm["Arm"], 0.09)[1]
    for _ in range(3):
        arm["ForeArm"] = cut(arm["ForeArm"], arm["Hand"] - arm["Arm"], 0.09)
        arm["Hand"] = cut(arm["Hand"], arm["Hand"] - arm["ForeArm"], 0.07)
    # The wrist is where the arm is thinnest, as a hand is long before its fingertips: otherwise DCUO's shorter one pulls it out of shape.
    ahead = (arm["Hand"] - arm["ForeArm"]) / np.linalg.norm(arm["Hand"] - arm["ForeArm"])
    far = ((P - arm["ForeArm"]) @ ahead)[(np.linalg.norm(P - arm["Hand"], axis=1) < 0.30) & (P[:, 0] > arm["ForeArm"][0])].max()
    thin = []
    for away in np.arange(0.205, 0.245, 0.005):
        at = cut(arm["ForeArm"] + ahead * (far - away), ahead, 0.07)
        d = (P - at) @ ahead
        ring = P[(np.abs(d) < 0.009) & (np.linalg.norm(P - at, axis=1) < 0.07)]
        thin.append((np.linalg.norm(ring - ring.mean(0), axis=1).mean() if len(ring) > 5 else 9.0, away, at))
    arm["Hand"] = min(thin, key=lambda one: one[0])[2]
    print("RIG the wrist is %.3f before the fingertips" % min(thin, key=lambda one: one[0])[1])
    arm["Arm"][1] = cut(arm["Arm"] * 0.75 + arm["ForeArm"] * 0.25, arm["ForeArm"] - arm["Arm"], 0.11)[1]
    J.update({"Left" + n: p for n, p in arm.items()})
    J["LeftShoulder"] = np.array([0.018 * tall, J["Neck"][1], arm["Arm"][2] + 0.005 * tall])
    for n, (x, z) in LEG.items():
        J["Left" + n] = cut((x * tall, 0, z * tall), (0, 0, 1), 0.12)
        J["Left" + n][2] = z * tall
    J["LeftUpLeg"][0] = 0.050 * tall
    foot = P[(P[:, 0] > 0) & (P[:, 2] < 0.035 * tall)]
    toe, heel = foot[:, 1].min(), foot[:, 1].max()
    J["LeftToeBase"] = np.array([foot[foot[:, 1] < toe + 0.3 * (heel - toe)][:, 0].mean(), toe + 0.30 * (heel - toe), 0.014 * tall])
    J["LeftToe"] = np.array([J["LeftToeBase"][0], toe, 0.012 * tall])
    # The hand: how far everything is from the wrist along the skin; its five ends are the fingers.
    near = [[] for _ in P]
    for a, b in ends:
        w = float(np.linalg.norm(P[a] - P[b]))
        near[a].append((b, w))
        near[b].append((a, w))

    def ways(seeds, most=0.5):
        D, q = np.full(len(P), np.inf), [(0.0, int(i)) for i in seeds]
        for _, i in q:
            D[i] = 0
        while q:
            x, i = heapq.heappop(q)
            if x > D[i] or x > most:
                continue
            for j, w in near[i]:
                if x + w < D[j]:
                    D[j] = x + w
                    heapq.heappush(q, (x + w, j))
        return D

    along = arm["Hand"] - arm["ForeArm"]
    along /= np.linalg.norm(along)
    wrist = np.where((np.abs((P - arm["Hand"]) @ along) < 0.012) & (np.linalg.norm(P - arm["Hand"], axis=1) < 0.07))[0]
    D = ways(wrist)
    D[((P - arm["Hand"]) @ along < 0) | ~np.isfinite(D)] = -1
    tips = []
    for _ in range(5):
        tips.append(int(np.argmax(D)))
        # As far as to the next finger's root: what is left then is the thumb, the shortest way from the wrist.
        D[ways([tips[-1]], 0.2) < 0.100] = -1
    tips = [tips[4], *sorted(tips[:4], key=lambda i: P[i][1])]
    print("RIG tips", [P[i].round(3).tolist() for i in tips], "from the wrist", arm["Hand"].round(3).tolist())
    # So far from its tip each joint of a finger is, as in DCUO's hands: the first one lies in the palm.
    parts = {f: (0.0, 0.023, 0.049, 0.090) for f in FINGERS}
    parts.update(Thumb=(0.0, 0.026, 0.054, 0.090), Pinky=(0.0, 0.021, 0.042, 0.078))
    for finger, tip in zip(FINGERS, tips):
        d, line = ways([tip], 0.2), []
        for far in np.arange(0.006, 0.062, 0.004):
            a, b = d[ends[:, 0]], d[ends[:, 1]]
            some = np.isfinite(a) & np.isfinite(b) & ((a - far) * (b - far) < 0)
            t = (far - a[some]) / (b[some] - a[some])
            hit = P[ends[some, 0]] + (P[ends[some, 1]] - P[ends[some, 0]]) * t[:, None]
            if len(hit) > 3:
                line.append(hit.mean(0))
        line = np.array(line)
        way = line[len(line) // 2:].mean(0) - line[:3].mean(0)
        way /= np.linalg.norm(way)
        for n, far in zip((4, 3, 2, 1), parts[finger]):
            k = far / 0.004 - 1.5
            J["LeftHand%s%d" % (finger, n)] = P[tip] if n == 4 else line[int(min(max(k, 0), len(line) - 1))] if k < len(line) else line[-1] + way * (far - 0.006 - 0.004 * (len(line) - 1))
    # A thumb begins half way between the wrist and its own middle joint, at the side of the palm.
    J["LeftHandThumb1"] = arm["Hand"] + (J["LeftHandThumb2"] - arm["Hand"]) * 0.52
    for name in [n for n in J if n.startswith("Left")]:
        J["Right" + name[4:]] = J[name] * [-1, 1, 1]
    # ---- the bones
    bones = [("Hips", None, "Spine"), ("Spine", "Hips", "Spine1"), ("Spine1", "Spine", "Spine2"), ("Spine2", "Spine1", "Neck"), ("Neck", "Spine2", "Head"), ("Head", "Neck", "HeadTop")]
    for s in ("Left", "Right"):
        bones += [(s + "Shoulder", "Spine2", s + "Arm"), (s + "Arm", s + "Shoulder", s + "ForeArm"), (s + "ForeArm", s + "Arm", s + "Hand"), (s + "Hand", s + "ForeArm", s + "HandMiddle1")]
        bones += [(s + "UpLeg", "Hips", s + "Leg"), (s + "Leg", s + "UpLeg", s + "Foot"), (s + "Foot", s + "Leg", s + "ToeBase"), (s + "ToeBase", s + "Foot", s + "Toe")]
        for f in FINGERS:
            bones += [("%sHand%s%d" % (s, f, n), s + "Hand" if n == 1 else "%sHand%s%d" % (s, f, n - 1), "%sHand%s%d" % (s, f, n + 1)) for n in (1, 2, 3)]
    # The name tells tools/custom_hero.py that these joints are measured.
    frame = bpy.data.objects.new("Measured", bpy.data.armatures.new("Measured"))
    bpy.context.collection.objects.link(frame)
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = frame
    frame.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    for name, parent, to in bones:
        b = frame.data.edit_bones.new(name)
        b.head, b.tail = Vector(J[name]), Vector(J[to])
        if parent:
            b.parent = frame.data.edit_bones[parent]
    bpy.ops.object.mode_set(mode="OBJECT")
    body.select_set(True)
    bpy.context.view_layer.objects.active = frame
    bpy.ops.object.parent_set(type="ARMATURE_AUTO")
    # Whoever got nothing goes with the nearest bone; and nothing of one side holds on to the other's.
    names = {g.index: g.name for g in body.vertex_groups}
    lost = 0
    for v in mesh.vertices:
        held = {names[g.group]: g.weight for g in v.groups if g.weight > 0.01}
        wrong = [n for n in held if (n.startswith("Left") and v.co.x < -0.02) or (n.startswith("Right") and v.co.x > 0.02)]
        for n in wrong:
            body.vertex_groups[n].remove([v.index])
            held.pop(n)
        if not held:
            lost += 1
            def away(b):
                a, c = np.array(J[b[0]]), np.array(J[b[2]])
                t = np.clip(np.dot(np.array(v.co) - a, c - a) / max(np.dot(c - a, c - a), 1e-9), 0, 1)
                return np.linalg.norm(np.array(v.co) - a - (c - a) * t)
            body.vertex_groups[min(bones, key=away)[0]].add([v.index], 1.0, "REPLACE")
    # What lies behind a knuckle is palm, and stays with the hand when the finger closes.
    for v in mesh.vertices:
        side = "Left" if v.co.x > 0 else "Right"
        moved = 0.0
        for g in list(v.groups):
            name = names[g.group]
            finger = next((f for f in FINGERS if name.startswith("%sHand%s" % (side, f))), None)
            if not finger or g.weight <= 0:
                continue
            root, to = np.array(J["%sHand%s1" % (side, finger)]), np.array(J["%sHand%s2" % (side, finger)])
            past = (np.array(v.co) - root) @ (to - root) / np.linalg.norm(to - root)
            keeps = float(np.clip((past + 0.010) / 0.024, 0, 1))
            moved += g.weight * (1 - keeps)
            body.vertex_groups[name].add([v.index], g.weight * keeps, "REPLACE")
        if moved > 0:
            body.vertex_groups[side + "Hand"].add([v.index], moved, "ADD")
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.vertex_group_limit_total(group_select_mode="ALL", limit=4)
    bpy.ops.object.vertex_group_normalize_all(group_select_mode="ALL", lock_active=False)
    print("RIG %d points, %d faces, %d bones, %d points had none" % (len(P), len(mesh.polygons), len(bones), lost))
    # ---- its picture
    m = bpy.data.materials.new("Skin")
    m.use_nodes = True
    image = m.node_tree.nodes.new("ShaderNodeTexImage")
    image.image = bpy.data.images.load(picture)
    image.image.alpha_mode = "NONE"
    m.node_tree.links.new(image.outputs["Color"], m.node_tree.nodes["Principled BSDF"].inputs["Base Color"])
    mesh.materials.clear()
    mesh.materials.append(m)
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", export_animations=False, export_yup=True)
    if len(args) > 3:
        looks(args[3], frame, body, J, tall, math, Vector, bpy)


def looks(out, frame, body, J, tall, math, Vector, bpy):
    """Four pictures: as it is with its joints, and bent."""
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.render.resolution_x, scene.render.resolution_y = 640, 760
    sh = scene.display.shading
    sh.light, sh.color_type, sh.show_cavity = "STUDIO", "TEXTURE", True
    cam = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.lens = 60

    def shot(name, at, to):
        cam.location, to = Vector(at), Vector(to)
        cam.rotation_euler = (to - cam.location).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = "%s-%s.png" % (out, name)
        bpy.ops.render.render(write_still=True)

    balls = []
    for p in J.values():
        bpy.ops.mesh.primitive_uv_sphere_add(radius=0.008, location=p, segments=8, ring_count=6)
        balls.append(bpy.context.object)
    sh.show_xray, sh.xray_alpha = True, 0.35
    shot("joints", (0.4, -4.2, 1.0), (0, 0, 0.95))
    hand = J["LeftHandMiddle1"]
    # Along the hand from the palm, its back and the thumb's side.
    wrist, index, pinky = (Vector(J[n]) for n in ("LeftHand", "LeftHandIndex1", "LeftHandPinky1"))
    along, across = (Vector(hand) - wrist).normalized(), (index - pinky).normalized()
    normal = along.cross(across).normalized()
    for name, way in (("hand", normal), ("hand2", -normal), ("hand3", across)):
        shot(name, Vector(hand) + way * 0.62 - along * 0.02, Vector(hand) - along * 0.02)
    [bpy.data.objects.remove(o) for o in balls]
    sh.show_xray = False
    pose = frame.pose.bones
    turn = lambda n, x=0, y=0, z=0: (setattr(pose[n], "rotation_mode", "XYZ"), setattr(pose[n], "rotation_euler", [math.radians(v) for v in (x, y, z)]))  # noqa: E731
    for n, v in (("LeftUpLeg", 80), ("LeftLeg", -95), ("RightUpLeg", 30), ("RightLeg", -60), ("LeftArm", -70), ("RightForeArm", 70), ("Spine1", 15), ("Head", -15)):
        turn(n, v)
    for f in ("Middle", "Ring"):
        for k in (1, 2, 3):
            turn("LeftHand%s%d" % (f, k), 60)
    shot("bent", (2.2, -3.6, 1.2), (0, 0, 0.95))
    shot("back", (-1.8, 3.8, 1.4), (0, 0, 0.95))


if "--" in sys.argv:
    inside()
else:
    outside()
