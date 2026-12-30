"""Plays the server for the F9 menu, runs menu_picture.exe against it and turns its pictures into PNG.

menu_picture.py PROGRAM LAYER FOLDER WORLD     writes FOLDER/menu-*.png and says which commands the menu sent
"""
import collections, gzip, json, os, socket, struct, subprocess, sys, threading, zlib

program, layer, folder, world = sys.argv[1:5]
cast = json.loads(gzip.open(os.path.join(world, "baked", "cast.json.gz")).read())
names = {int(k): v for k, v in json.load(open(os.path.join(world, "cast-names.json"), encoding="utf-8")).items()}
looks = collections.defaultdict(set)
for body in cast["bodies"]:
    looks[body[1]].add((body[2], tuple(body[7])))
groups = collections.defaultdict(list)
for model, all in looks.items():
    if model in names:
        groups[names[model][1]].append([model, names[model][0], len(all), names[model][2]])
everybody = [[g, sorted(p, key=lambda one: (names[one[0]][3] == 0, one[1].lower()))] for g, p in sorted(groups.items())]
state = {"name": "Hero", "level": 1, "power_name": "Atomic", "health": [1200, 1200], "power": [300, 300], "map_title": "Gorilla Grodd's Lab", "map": "X", "at": [1.0, 2.0, 3.0], "testing": False,
         "on": {"god": False, "power": False, "cooldowns": False}, "places": [["ship", "Brainiac's Ship"], ["lab", "Gorilla Grodd's Lab"], ["metropolis", "Metropolis"]], "spots": [], "step": None, "steps": 0, "error": None, "playing_as": None,
         "weapon": 1479215, "weapons": [[1479215, "Shield"], [4521, "Staff"], [3314, "Bow"]], "movement": 2562530, "movements": [[2562530, "Flight"], [2562536, "Super Speed"]], "style": None, "stand": None, "walk": None}
ways = json.load(open(os.path.join(world, "movement-styles.json"), encoding="utf-8"))
state["styles"] = [[way["name"], way["for"]] for way in ways]
powers = json.load(open(os.path.join(world, "own-powers.json"), encoding="utf-8"))["powers"]
state["speed"] = 2.0
state["powers"], state["hero_power"] = [[power["creator"], power["name"], True] for power in powers], powers[0]["creator"]
stances = json.load(open(os.path.join(world, "stances.json"), encoding="utf-8"))
moves = {"stances": [[one["name"], bool(one["idle"]), one["walk"] or one["run"]] for one in stances["stances"]], "groups": [[group, [one[1] for one in all]] for group, all in stances["moves"]]}
told = []

def lines(client):
    try:
        yield from client.makefile("r", encoding="utf-8")
    except OSError:
        pass

def serve(client):
    for line in lines(client):
        command = json.loads(line)
        if command["do"] == "pace":
            client.sendall(b'{"pace": [34.0, true]}\n')
            told.append("pace")
            continue
        answer = dict(state)
        if command["do"] == "cast":
            answer["cast"] = everybody
        if command["do"] == "moves":
            answer["moves"] = moves
        if command["do"] == "maps":
            answer["maps"] = maps
        if command["do"] in ("stance", "play"):
            told.append(command)
            if command["do"] == "stance":
                state[command["part"]] = answer[command["part"]] = command.get("name")
        if command["do"] == "play-as":
            told.append(command)
            m = command.get("model")
            state["playing_as"] = answer["playing_as"] = None if m is None else {"model": m, "name": names[m][0], "look": command.get("look", 0), "looks": len(looks[m]), "own": command.get("own", False), "person": True}
        client.sendall((json.dumps(answer) + "\n").encode())

server = socket.create_server(("127.0.0.1", 0))
threading.Thread(target=lambda: [threading.Thread(target=serve, args=(server.accept()[0],), daemon=True).start() for _ in iter(int, 1)], daemon=True).start()
TAB, ENTER, F9 = "key:9", "key:13", "key:120"
maps = [[group, [[one["map"], one["name"]] for one in all]] for group, all in json.load(open(os.path.join(world, "maps.json"), encoding="utf-8"))]
walks = {
    "maps": ["wait:60"] + [TAB] * 12 + ["wait:20", "save:groups", ENTER, "wait:20", "save:list"],
    "people": ["save:first", TAB, TAB, TAB, ENTER, "wait:60", "save:groups", "text:lantern", "wait:10", "save:search", TAB, TAB, TAB, TAB, "wait:5", ENTER, "wait:20", F9, "wait:110", "save:playing"],
    "moves": [TAB, TAB, TAB, TAB, ENTER, "wait:60", TAB, TAB, TAB, TAB, TAB, TAB, ENTER, "wait:100", "save:standing"],
    "play": [TAB, TAB, TAB, TAB, ENTER, "wait:60", TAB, TAB, TAB, TAB, ENTER, "wait:10", "save:sorts", "text:kick", "wait:10", "save:kicks", TAB, TAB, TAB, ENTER, "wait:20"],
    "graphics": [TAB] * 6 + [ENTER, "wait:20", "save:top", TAB, TAB, TAB, ENTER, "wait:10", "save:medium"] + [TAB] * 34 + ["wait:20", "save:end"],
    "speed": [TAB, TAB, ENTER, "wait:20"] + [TAB] * 30 + ["wait:20", "save:row"],
    "hero": [TAB, TAB, ENTER, "wait:20", "save:top"] + [TAB] * 26 + ["wait:20", "save:powers"],
}
walk = sys.argv[5:] or list(walks)
for name in walk:
    out = os.path.join(folder, "menu-%s.bmp" % name)
    print(name, subprocess.run([program, layer, "127.0.0.1:%d" % server.getsockname()[1], out] + walks[name], capture_output=True, text=True, timeout=60).stdout.replace("\n", "  "))
print("asked for:", [one for one in told if one != "pace"], "and how fast the hero is", told.count("pace"), "times")
for name in os.listdir(folder):
    if name.startswith("menu-") and name.endswith(".bmp"):
        data = open(os.path.join(folder, name), "rb").read()
        w, h = struct.unpack_from("<ii", data, 18); h = abs(h)
        rows = b"".join(b"\0" + b"".join(data[at + 2:at - 1 if at else None:-1] for at in range(54 + 4 * y * w, 54 + 4 * (y * w + 600), 4)) for y in range(h))
        chunk = lambda kind, body: struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
        open(os.path.join(folder, name[:-4] + ".png"), "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 600, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
        os.remove(os.path.join(folder, name))
