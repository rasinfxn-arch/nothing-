"""Films borrowed moves (tools/borrowed.py) on a body of DCUO, in Blender.

    python tools/borrow_film.py OUT-FOLDER BODY.UPK LIST.json [stills]

LIST.json: [{"title", "source", "clip", and if wanted "begin", "end", "seconds", "rounds", "fly", "say"}]. Every move gets its name on the picture.
With `stills` four moments of each go on one sheet, for a look before the film. The second half runs inside Blender.
"""
import json
import math
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
RATE = 30


def main():
    sys.path.insert(0, HERE)
    sys.dont_write_bytecode = True
    import borrowed
    import motion
    import moves
    import superjump
    from PIL import Image, ImageDraw, ImageFont
    from preview import BLENDER
    from textures import picture as shown
    folder, package = map(os.path.abspath, sys.argv[1:3])
    with open(sys.argv[3], encoding="utf-8-sig") as file:
        wanted = json.load(file)
    stills = "stills" in sys.argv
    os.makedirs(folder, exist_ok=True)
    who = motion.Skeleton(package)
    points, places, holds, faces = who.mesh()
    picture = os.path.join(folder, "skin.png")
    if not os.path.isfile(picture):
        shown(who.package, max((t for t in who.package.objects if t.kind == "Texture2D" and t.name.upper().endswith(("_D", "_DIFF", "_TEX"))), key=lambda t: (t.name.upper().endswith("_D"), t.size)), 4096).convert("RGB").save(picture)
    sources, pictures, titles = {}, [], []
    for n, one in enumerate(wanted):
        if one["source"] == "DCUO":
            own = motion.Set(superjump.BASE).motion(one["clip"])
            poses = [own.pose(k) for k in range(own.frames)]
        elif one["source"] == "OURS":
            # As it is in the game: "style/name" of tools/borrowed_sets.py, or what a blow does to somebody.
            import borrowed_sets
            style, _, name = one["clip"].rpartition("/")
            poses = borrowed_sets.clip(name, style)[0] if style else borrowed_sets.reactions()[name][0]
        else:
            poses = sources.setdefault(one["source"], borrowed.Source(one["source"])).clip(one["clip"], one.get("begin", 0.0), one.get("end"), one.get("seconds"), one.get("rounds", 1) > 1, hands=one.get("hands"), ahead=bool(one.get("ahead")))
        fly = one.get("fly")
        if not fly:
            poses = moves.stood(poses) if one.get("stand") else poses
        poses = poses * one.get("rounds", 1)
        if stills:
            poses = [poses[round((len(poses) - 1) * k / 3)] for k in range(4)]
        for k, pose in enumerate(poses):
            pictures.append({"frame": [[*(pose[b][0] if b in pose else q), *(pose[b][1] if b in pose and pose[b][1] is not None else p)] for b, _, q, p in who.bones], "fly": fly, "t": k / RATE, "n": n})
            titles.append(one.get("title", one["clip"]))
    data = {"bones": [[n, p, *q, *a] for n, p, q, a in who.bones], "points": points, "faces": [f[:3] for f in faces], "holds": holds, "places": places, "picture": picture, "pictures": pictures, "stills": stills, "front": "front" in sys.argv}
    path = os.path.join(folder, "film-%d.json" % os.getpid())
    with open(path, "w", encoding="utf-8") as file:
        json.dump(data, file)
    shots = os.path.join(folder, "shots")
    os.makedirs(shots, exist_ok=True)
    for old in os.listdir(shots):
        os.remove(os.path.join(shots, old))
    try:
        done = subprocess.run([BLENDER, "-b", "--factory-startup", "--python-exit-code", "3", "-P", os.path.abspath(__file__), "--", path, shots], capture_output=True, text=True, encoding="utf-8", errors="replace")
        if done.returncode:
            sys.exit(done.stdout[-600:] + done.stderr[-2500:])
    finally:
        os.remove(path)
    font, small = ImageFont.truetype("arialbd.ttf", 30), ImageFont.truetype("arialbd.ttf", 15)
    files = [os.path.join(shots, "f%05d.png" % n) for n in range(len(pictures))]
    if stills:
        wide, high, across = 360, 360, 6
        sheet = Image.new("RGB", (wide * across, high * math.ceil(len(files) / across)))
        for n, file in enumerate(files):
            image = Image.open(file).convert("RGB")
            ImageDraw.Draw(image).text((8, 6), titles[n], (255, 220, 90), small)
            sheet.paste(image, (n % across * wide, n // across * high))
        sheet.save(os.path.join(folder, "sheet.png"))
        print("sheet of", len(files))
        return
    for n, file in enumerate(files):
        image = Image.open(file).convert("RGB")
        draw = ImageDraw.Draw(image)
        words = "%d. %s" % (pictures[n]["n"] + 1, titles[n])
        draw.text((32, 26), words, (0, 0, 0), font)
        draw.text((30, 24), words, (255, 214, 64), font)
        image.save(file)
    film = os.path.join(folder, "film.mp4")
    joined(shots, len(files), film)
    print("%s: %.1f s" % (film, len(files) / RATE))


def joined(shots, count, film):
    """The pictures as a film. Blender can do that by itself."""
    from preview import BLENDER
    done = subprocess.run([BLENDER, "-b", "--factory-startup", "--python-exit-code", "3", "-P", os.path.abspath(__file__), "--", "join", shots, str(count), film], capture_output=True, text=True, encoding="utf-8", errors="replace")
    if done.returncode:
        sys.exit(done.stdout[-600:] + done.stderr[-2500:])


def join():
    import bpy
    shots, count, film = sys.argv[-3:]
    scene = bpy.context.scene
    editor = scene.sequence_editor_create()
    strips = editor.strips if hasattr(editor, "strips") else editor.sequences
    strip = strips.new_image("film", os.path.join(shots, "f00000.png"), 1, 1)
    for n in range(1, int(count)):
        strip.elements.append("f%05d.png" % n)
    strip.frame_final_duration = int(count)
    size = bpy.data.images.load(os.path.join(shots, "f00000.png")).size
    render, kept = scene.render, scene.render.image_settings
    render.resolution_x, render.resolution_y, render.resolution_percentage, render.fps = size[0], size[1], 100, RATE
    scene.frame_start, scene.frame_end, scene.view_settings.view_transform = 1, int(count), "Standard"
    if hasattr(kept, "media_type"):
        kept.media_type = "VIDEO"
    kept.file_format = "FFMPEG"
    render.ffmpeg.format, render.ffmpeg.codec, render.ffmpeg.constant_rate_factor = "MPEG4", "H264", "HIGH"
    render.filepath, render.use_file_extension = film, False
    bpy.ops.render.render(animation=True)


def in_blender():
    import bpy
    import numpy as np
    from mathutils import Matrix, Quaternion, Vector
    path, folder = sys.argv[sys.argv.index("--") + 1:][:2]
    data, scene = json.load(open(path, encoding="utf-8")), bpy.context.scene
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)

    def turned(row):
        # Ours to Blender's: y the other way round.
        x, y, z, w, px, py, pz = row
        return np.array(Matrix.Translation((px, -py, pz)) @ Quaternion((w, -x, y, -z)).to_matrix().to_4x4())

    def paint(name, colour, rough=0.5, glow=0.0):
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        node = m.node_tree.nodes["Principled BSDF"]
        node.inputs["Base Color"].default_value, node.inputs["Roughness"].default_value = (*colour, 1), rough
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
    skin = paint("skin", (1, 1, 1), 0.5)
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
    tall = float(base[:, 2].max()) / 100
    floor = shape("floor", [(-30, -30, 0), (30, -30, 0), (30, 30, 0), (-30, 30, 0)], [(0, 1, 2, 3)], paint("floor", (0.16, 0.17, 0.2), 0.6))
    lines = [shape("line", [(a, -30, 0.002), (a + 0.02, -30, 0.002), (a + 0.02, 30, 0.002), (a, 30, 0.002)] if way else [(-30, a, 0.002), (30, a, 0.002), (30, a + 0.02, 0.002), (-30, a + 0.02, 0.002)], [(0, 1, 2, 3)], skin_line)
             for skin_line in [paint("line", (0.35, 0.37, 0.42), 0.6)] for a in range(-12, 13) for way in (0, 1)]
    # Which way is ahead.
    shape("arrow", [(-0.06, -0.5, 0.004), (0.06, -0.5, 0.004), (0.06, -1.3, 0.004), (0.2, -1.3, 0.004), (0, -1.65, 0.004), (-0.2, -1.3, 0.004), (-0.06, -1.3, 0.004)], [(0, 1, 2, 3, 4, 5, 6)], paint("arrow", (1.0, 0.55, 0.05), 0.6, 0.6))
    # What he flies past.
    streak = paint("streak", (0.55, 0.75, 1.0), 0.5, 1.6)
    wind = [shape("wind", [(0, 0, 0), (0.012, 0, 0), (0.012, 1.4, 0), (0, 1.4, 0)], [(0, 1, 2, 3)], streak) for _ in range(26)]
    world = bpy.data.worlds.new("sky")
    scene.world, world.use_nodes = world, True
    world.node_tree.nodes["Background"].inputs[0].default_value, world.node_tree.nodes["Background"].inputs[1].default_value = (0.10, 0.13, 0.2, 1), 1.0
    for turn, power, colour in (((0.75, 0.25, 0.5), 4.5, (1, 0.94, 0.85)), ((1.1, 0.0, -2.2), 3.0, (0.55, 0.7, 1.0))):
        light = bpy.data.lights.new("light", "SUN")
        light.energy, light.color, light.angle = power, colour, 0.05
        thing = bpy.data.objects.new("light", light)
        thing.rotation_euler = turn
        scene.collection.objects.link(thing)
    scene.render.engine = "BLENDER_EEVEE"
    scene.eevee.taa_render_samples = 8
    scene.view_settings.view_transform, scene.view_settings.exposure = "AgX", 0.5
    scene.render.image_settings.compression = 10
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    stills = data["stills"]
    scene.render.resolution_x, scene.render.resolution_y = (360, 360) if stills else (960, 720)
    camera.data.lens = 42
    heights, last = [], None
    for one in data["pictures"]:
        high = skinned(one["frame"]).mean(0)[2] if not one["fly"] else tall * 0.55
        last = high if last is None or one["t"] == 0 else last + (high - last) * 0.25
        heights.append(max(last, tall * 0.45) if not stills else max(high, tall * 0.45))
    for n, one in enumerate(data["pictures"]):
        spots = skinned(one["frame"])
        fly = one["fly"]
        if fly:
            spots = spots - spots.mean(0) + np.array([0, 0, tall * 0.55])
        body.data.vertices.foreach_set("co", spots.ravel())
        body.data.update()
        for thing in lines + [floor]:
            thing.hide_render = bool(fly)
        for k, thing in enumerate(wind):
            thing.hide_render = not fly or fly == "hover"
            go = {"ahead": (0, 1, 0), "back": (0, -1, 0), "left": (-1, 0, 0), "right": (1, 0, 0), "up": (0, 0, -1), "down": (0, 0, 1)}.get(fly, (0, 1, 0))
            go = Vector(go)
            far = ((k * 0.618) % 1 + one["t"] * 1.9) % 1 * 14 - 7
            a, r = k * 2.4, 1.5 + (k * 0.37 % 1) * 2.2
            one_, two = go.orthogonal().normalized(), go.cross(go.orthogonal()).normalized()
            thing.location = go * far + (one_ * math.cos(a) + two * math.sin(a)) * r + Vector((0, 0, tall * 0.55))
            thing.rotation_euler = Vector((0, 1, 0)).rotation_difference(go).to_euler()
        # Nearly from the front; the ground moves with nobody.
        at, to = Vector((0.0, -4.0, 1.5) if data["front"] else (1.1, -4.0, 1.5)) * (tall / 1.85), Vector((0, 0, heights[n]))
        camera.location = to + at * (0.85 if stills else 1.0)
        camera.rotation_euler = (to - camera.location).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = os.path.join(folder, "f%05d.png" % n)
        bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main() if "--" not in sys.argv else join() if "join" in sys.argv else in_blender()
