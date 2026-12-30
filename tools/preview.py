"""Shows animations of the game on a body, with their names, in Blender: a film and a scene to open.

    python tools/preview.py OUT-FOLDER NAME LIST.json [--one-by-one]

LIST.json: [{"title": ..., "line": ..., "parts": [[file of the set, name of the animation], ...]}, ...]. Parts play one
after the other. The body and the movement are DCUO's own art, for private use on this PC: never share what this makes.
The second half of this file runs inside Blender.
"""
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
BLENDER = r"C:\Program Files\Blender Foundation\Blender 5.2\blender.exe"
BODY = r"CHARACTER\NPC\ICONIC\ASSOCIATE\DCHRNPCICOASC102.UPK"
RATE = 30


def gather(wanted):
    """Turns and places of every bone for every picture, next to its parent, ready for Blender."""
    sys.path.insert(0, HERE)
    sys.dont_write_bytecode = True
    import motion
    from package import COOKED
    body, sets, out = motion.Skeleton(os.path.join(COOKED, BODY)), {}, []
    points, _, holds, faces = body.mesh()
    known = {bone[0]: n for n, bone in enumerate(body.bones)}
    for one in wanted:
        frames, marks = [], []
        for part in one["parts"]:
            file, name = part[:2]
            if file in ("superjump", "flight"):
                maker = __import__(file)
                marks.append([len(frames), name])
                for pose in maker.clip(name, RATE):
                    frames.append([[*q, *(p if p is not None else place)] for bone, _, turn, place in body.bones for q, p in [pose.get(bone, (turn, None))]])
                continue
            path = file if os.path.isabs(file) else os.path.join(motion.ANIMATIONS, file)
            some = sets.setdefault(path, None) or motion.Set(path)
            sets[path] = some
            m = some.motion(name)
            seconds = m.length or m.frames / RATE
            marks.append([len(frames), name])
            for n in range(max(2, round(seconds * RATE) + 1)):
                pose = m.pose(min(n / RATE / max(seconds, 1e-3), 1) * max(m.frames - 1, 0))
                row = []
                for bone, _, turn, place in body.bones:
                    q, p = pose.get(bone, (turn, None))
                    if p is not None and bone == "HIPS" and len(part) > 2:
                        # Made for a taller body: this one would hang in the air.
                        p = tuple(v * part[2] for v in p)
                    row.append([*q, *(p if p is not None else place)])
                frames.append(row)
        out.append({"title": one["title"], "line": one["line"], "frames": frames, "marks": marks})
    return {"bones": [[name, parent, *turn, *place] for name, parent, turn, place in body.bones], "points": points, "faces": faces, "holds": holds, "clips": out, "known": known}


def main():
    folder, name, listed = sys.argv[1:4]
    os.makedirs(folder, exist_ok=True)
    data = os.path.join(os.environ["TEMP"], "preview-%d.json" % os.getpid())
    with open(data, "w") as file:
        json.dump(gather(json.load(open(listed, encoding="utf-8"))), file)
    try:
        done = subprocess.run([BLENDER, "-b", "--factory-startup", "--python-exit-code", "3", "-P", os.path.abspath(__file__), "--", data, os.path.abspath(folder), name, *sys.argv[4:]], capture_output=True, text=True)
        said = [line for line in (done.stdout + done.stderr).splitlines() if line.startswith("preview:") or "Error" in line or "error" in line]
        print("\n".join(said[-20:]))
        if done.returncode:
            sys.exit("Blender stopped with %d\n%s" % (done.returncode, done.stderr[-1500:]))
    finally:
        os.remove(data)


def in_blender():
    import math
    import time

    import bpy
    from mathutils import Matrix, Quaternion, Vector
    data, folder, name, *more = sys.argv[sys.argv.index("--") + 1:]
    data = json.load(open(data))
    began = time.time()
    scene = bpy.context.scene
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)

    def local(row):
        # The game's world is a mirror image of Blender's: y points the other way.
        x, y, z, w, px, py, pz = row
        return Matrix.Translation((px, -py, pz)) @ Quaternion((w, -x, y, -z)).to_matrix().to_4x4()
    bones = data["bones"]
    rest = [local(b[2:]) for b in bones]
    whole = []
    for n, b in enumerate(bones):
        whole.append(rest[n] if b[1] < 0 else whole[b[1]] @ rest[n])
    colours = [(0.25, 0.38, 0.62), (0.9, 0.35, 0.03), (0.75, 0.5, 0.38), (0.35, 0.42, 0.55), (0.85, 0.3, 0.03), (0.08, 0.09, 0.13), (0.12, 0.14, 0.2), (0.95, 0.45, 0.05), (0.2, 0.22, 0.3), (0.3, 0.3, 0.35)]
    paints = []
    for n, c in enumerate(colours):
        paint = bpy.data.materials.new("part %d" % n)
        paint.diffuse_color = (*c, 1)
        paints.append(paint)
    mesh = bpy.data.meshes.new("body")
    mesh.from_pydata([(p[0], -p[1], p[2]) for p in data["points"]], [], [(f[0], f[1], f[2]) for f in data["faces"]])
    for paint in paints:
        mesh.materials.append(paint)
    mesh.polygons.foreach_set("material_index", [f[3] % len(paints) for f in data["faces"]])
    mesh.polygons.foreach_set("use_smooth", [True] * len(data["faces"]))
    mesh.update()

    clips, across = data["clips"], 260
    wide = min(4 if "--side" in more and len(clips) <= 8 else 5, len(clips))
    alone = "--one-by-one" in more
    tall = 330 if "--side" in more else 430
    longest = max(len(c["frames"]) for c in clips)
    start = 1
    for n, clip in enumerate(clips):
        frame = bpy.data.armatures.new(clip["title"])
        rig = bpy.data.objects.new(clip["title"], frame)
        scene.collection.objects.link(rig)
        bpy.context.view_layer.objects.active = rig
        bpy.ops.object.mode_set(mode="EDIT")
        made = []
        for b, at in zip(bones, whole):
            bone = frame.edit_bones.new(b[0])
            bone.length = 6
            bone.matrix = at
            if b[1] >= 0:
                bone.parent = made[b[1]]
            made.append(bone)
        bpy.ops.object.mode_set(mode="OBJECT")
        skin = bpy.data.objects.new(clip["title"] + " body", mesh)
        scene.collection.objects.link(skin)
        if n == 0:
            groups = [skin.vertex_groups.new(name=b[0]) for b in bones]
            for v, holds in enumerate(data["holds"]):
                for bone, weight in holds:
                    groups[bone].add([v], weight, "REPLACE")
        else:
            for b in bones:
                skin.vertex_groups.new(name=b[0])
        skin.modifiers.new("bones", "ARMATURE").object = rig
        skin.parent = rig
        place = (0, 0, 0) if alone else (((n % wide) - (wide - 1) / 2) * across, 0, -(n // wide) * tall)
        rig.location = place
        if "--side" in more:
            rig.rotation_euler = (0, 0, math.radians(52))
        # Every picture as keys, written at once: one by one would take minutes.
        action = bpy.data.actions.new(clip["title"])
        rig.animation_data_create().action = action
        slot = action.slots.new(id_type="OBJECT", name=clip["title"])
        rig.animation_data.action_slot = slot
        strip = action.layers.new("all").strips.new(type="KEYFRAME")
        bag = strip.channelbag(slot, ensure=True)
        count = len(clip["frames"])
        first = start if alone else 1
        back = [m.inverted() for m in rest]
        for b in range(len(bones)):
            rig.pose.bones[b].rotation_mode = "QUATERNION"
            values, before = [], None
            for row in clip["frames"]:
                basis = back[b] @ local(row[b])
                q = basis.to_quaternion()
                if before is not None and q.dot(before) < 0:
                    q.negate()
                before = q
                values.append((*q, *basis.to_translation()))
            for path, size, off in (("rotation_quaternion", 4, 0), ("location", 3, 4)):
                if path == "location" and max(max(abs(v[4 + i]) for i in range(3)) for v in values) < 0.01:
                    continue
                for i in range(size):
                    curve = bag.fcurves.new('pose.bones["%s"].%s' % (bones[b][0], path), index=i)
                    curve.keyframe_points.add(count)
                    curve.keyframe_points.foreach_set("co", [x for f, v in enumerate(values) for x in (first + f, v[off + i])])
                    curve.keyframe_points.foreach_set("interpolation", [1] * count)
                    if not alone:
                        curve.modifiers.new("CYCLES")
                    curve.update()
        text = bpy.data.curves.new(clip["title"] + " text", "FONT")
        text.body = clip["title"] + "\n" + clip["line"]
        text.align_x, text.size = "CENTER", 15 if not alone else 12
        words = bpy.data.objects.new(clip["title"] + " text", text)
        words.rotation_euler = (math.pi / 2, 0, 0)
        words.location = Vector(place) + Vector((0, -60, -22 if not alone else -14))
        paint = bpy.data.materials.get("words") or bpy.data.materials.new("words")
        paint.diffuse_color = (1, 1, 1, 1)
        text.materials.append(paint)
        scene.collection.objects.link(words)
        if alone:
            length = count + 12
            for thing in (rig, skin, words):
                for at, hidden in ((0, True), (start, False), (start + length, True)):
                    for what in ("hide_render", "hide_viewport"):
                        setattr(thing, what, hidden)
                        thing.keyframe_insert(what, frame=at)
            start += length
    scene.frame_start, scene.frame_end = 1, (start - 1 if alone else 390 if "--side" in more else min(longest * 2, 300))
    scene.render.fps = RATE
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.data.clip_end = 20000
    rows = 1 if alone else (len(clips) + wide - 1) // wide
    camera.data.type = "ORTHO"
    # The body looks along the game's +y, which is Blender's -y: towards this camera. From a little to the side and above.
    lean, side = math.radians(8), math.radians(20 if alone else 0)
    if alone:
        camera.data.ortho_scale = 660
        middle = Vector((0, 0, 150))
    else:
        camera.data.ortho_scale = max(wide * across * 1.03, rows * tall * 16 / 9 * 1.02)
        middle = Vector((0, 0, 165 - (rows - 1) * tall / 2))
    direction = Vector((math.sin(side) * math.cos(lean), -math.cos(side) * math.cos(lean), math.sin(lean)))
    camera.location = middle + direction * 3000
    camera.rotation_euler = direction.to_track_quat("Z", "Y").to_euler()
    scene.render.engine = "BLENDER_WORKBENCH"
    shading = scene.display.shading
    shading.light, shading.color_type, shading.show_cavity, shading.show_shadows = "STUDIO", "MATERIAL", True, False
    shading.background_type, shading.background_color = "WORLD", (0.12, 0.13, 0.16)
    scene.world = scene.world or bpy.data.worlds.new("world")
    scene.world.color = (0.055, 0.06, 0.08)
    scene.display.render_aa = "5"
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x, scene.render.resolution_y = (1600, 900) if not alone else (1280, 720)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(folder, name + ".blend"))
    if "--no-film" in more:
        for at in [int(v) for v in more if v.isdigit()] or [1]:
            scene.frame_set(at)
            scene.render.image_settings.file_format = "PNG"
            scene.render.filepath = os.path.join(folder, "%s-%03d.png" % (name, at))
            bpy.ops.render.render(write_still=True)
    else:
        settings = scene.render.image_settings
        if hasattr(settings, "media_type"):
            settings.media_type = "VIDEO"
        settings.file_format = "FFMPEG"
        scene.render.ffmpeg.format, scene.render.ffmpeg.codec, scene.render.ffmpeg.constant_rate_factor = "MPEG4", "H264", "HIGH"
        scene.render.filepath = os.path.join(folder, name + ".mp4")
        scene.render.use_file_extension = False
        bpy.ops.render.render(animation=True)
    print("preview: %d animations, %d pictures, %.0f s" % (len(clips), scene.frame_end, time.time() - began))


if __name__ == "__main__":
    in_blender() if "--" in sys.argv and "bpy" in sys.modules else main()
