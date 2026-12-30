"""Runs scene_picture.exe once for each graphics level and turns the pictures into PNG. scene_picture.py PROGRAM LAYER FOLDER [level...]"""
import json, os, struct, subprocess, sys, zlib
program, layer, folder = sys.argv[1:4]
none = {"corners": 0, "corner_strength": 0.9, "bounce": False, "glow": 0, "colour": 0, "contrast": 0, "smooth": False, "sharp": 0, "textures": False, "shadows": 0, "edges": 0, "soft": False, "ink": 0, "rush": 0, "weather": 0, "reflect": 0, "sound": 0}
looks = {
    "low": none, "medium": dict(none, colour=0.18, contrast=0.1, smooth=True, sharp=0.35, textures=True, shadows=1),
    "high": dict(none, corners=1, glow=0.25, colour=0.32, contrast=0.2, smooth=True, sharp=0.6, textures=True, shadows=2),
    "epic": dict(none, corners=2, corner_strength=0.9, bounce=True, glow=0.45, colour=0.32, contrast=0.2, smooth=True, sharp=0.6, textures=True, shadows=3),
}
looks["rain"] = dict(looks["epic"], weather=2, reflect=1.0)
looks["rain-high"] = dict(looks["high"], weather=2, reflect=0.5)
looks["dry"] = dict(looks["epic"], reflect=1.0)
looks["ink"] = dict(looks["epic"], ink=1.0)
looks["soft"] = dict(looks["epic"], soft=True, edges=0.35)
looks["charge"] = looks["epic"]
looks["shading"] = dict(none, corners=2, corner_strength=1.0)
def png(path, out):
    data = open(path, "rb").read(); w, h = struct.unpack_from("<ii", data, 18); h = abs(h); body = data[54:]
    rows = bytearray()
    for y in range(h):
        row = body[y * w * 4:(y + 1) * w * 4]; line = bytearray(w * 3)
        line[0::3], line[1::3], line[2::3] = row[2::4], row[1::4], row[0::4]
        rows += b"\0" + line
    chunk = lambda kind, b: struct.pack(">I", len(b)) + kind + b + struct.pack(">I", zlib.crc32(kind + b))
    open(out, "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(bytes(rows), 4)) + chunk(b"IEND", b""))
    os.remove(path)
for name in sys.argv[4:] or ["low", "medium", "high", "epic"]:
    kept = os.path.join(folder, "set-" + name); os.makedirs(kept, exist_ok=True)
    for old in os.listdir(kept): os.remove(os.path.join(kept, old))
    json.dump({"on": True, "picked": True, "look": looks[name]}, open(os.path.join(kept, "graphics.json"), "w"))
    out = os.path.join(folder, name + ".bmp")
    ran = subprocess.run([program, layer, out, "900"], capture_output=True, text=True, timeout=100, env=dict(os.environ, DCUO_GRAPHICS=kept))
    print("==", name, "exit", ran.returncode, ran.stdout.replace("\n", "; "), sorted(os.listdir(kept)))
    print(open(os.path.join(kept, "graphics.log")).read()[:2600])
    for one in (out, out[:-4] + "-small.bmp"):
        if os.path.exists(one): png(one, one[:-4] + ".png")
