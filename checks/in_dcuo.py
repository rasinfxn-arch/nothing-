"""Opens the real DCUO with a server and a copy of the heroes of its own, goes into the world and takes pictures.

    python checks/in_dcuo.py OUT-FOLDER PLAN.json

PLAN: {"sql": [...], "content": folder of ours or "", "steps": [[seconds, what, ...], ...], "env": {...}}. Steps count from
the moment the hero is in the world: "snap" name, "do" {command of the dev menu}, "key" code seconds. Keys go to the game's
own window as messages; the mouse and other windows are left alone. Ends only what it started. The real heroes are copied.
"""
import ctypes, json, os, shutil, socket, sqlite3, struct, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BUILT = os.environ.get("REBIRTH_BUILT", os.path.expanduser(r"~\rebirth-build\release"))
GAME = r"C:\Program Files (x86)\Steam\steamapps\common\DC Universe Online\UNREAL3\BINARIES\WIN64\DCGAME.EXE"
user = ctypes.WinDLL("user32")
out, plan = os.path.abspath(sys.argv[1]), json.load(open(sys.argv[2], encoding="utf-8"))
os.makedirs(out, exist_ok=True)
# "beside": this one is started on purpose while another check has the game open.
AT = plan.get("at", "127.0.0.2")
if not plan.get("beside") and b"DCGAME.EXE" in subprocess.run(["tasklist", "/FI", "IMAGENAME eq DCGAME.EXE"], capture_output=True).stdout.upper():
    sys.exit("DCUO is open already")
work = tempfile.mkdtemp(prefix="in-dcuo-")
real = os.path.join(os.environ["APPDATA"], "dcuo-rebirth")
players = os.path.join(work, "players.sqlite3")
with sqlite3.connect("file:%s?mode=ro" % os.path.join(real, "players.sqlite3").replace(os.sep, "/"), uri=True) as from_, sqlite3.connect(players) as to:
    from_.backup(to)
    for line in plan.get("sql", []):
        to.execute(line)
to.close()
graphics = os.path.join(work, "graphics"); os.makedirs(graphics)
if os.path.exists(os.path.join(real, "graphics.json")) and not plan.get("graphics"):
    shutil.copy(os.path.join(real, "graphics.json"), graphics)
elif plan.get("graphics"):
    json.dump(plan["graphics"], open(os.path.join(graphics, "graphics.json"), "w"))
env = dict(os.environ, DCUO_HOST="127.0.0.2", DCUO_GAME_EXE=GAME, DCUO_INGAME=os.path.join(BUILT, "ingame.dll"), DCUO_CONTENT=plan.get("content") or os.path.join(work, "none"), DCUO_GRAPHICS=graphics, DCUO_SNAP=out, DCUO_MENU=AT + ":20790",
           SteamAppId="24200", SteamGameId="24200")
env.update(plan.get("env", {}))
# null takes one away: without DCUO_SNAP it is an ordinary game, for somebody to play.
env = {k: v for k, v in env.items() if v is not None}
said = subprocess.run([os.path.join(BUILT, "dcuo-rp-dev.exe"), "prepare", GAME], env=env, capture_output=True, text=True)
exe = os.path.join(real, "play", "UNREAL3", "BINARIES", "WIN64", "DCGAME.EXE")
if said.returncode or not os.path.exists(exe):
    sys.exit("no play folder: " + said.stderr)
world = plan.get("world") or os.path.join(HERE, "rebirth", "server", "world")
log = open(os.path.join(out, "server.txt"), "w")
# "none": somebody else has the server, such as a friend's launcher that stands in for one (rebirth/crates/together).
server = subprocess.Popen([sys.executable, "-c", "import sys; sys.stdin.read()"], stdin=subprocess.PIPE, stdout=log, stderr=log, creationflags=0x08000000) if plan.get("server") == "none" else subprocess.Popen([plan.get("server") or os.path.join(BUILT, "dcuo-server.exe"), "up", "--players", players, "--world", world], env=env, cwd=world, stdin=subprocess.PIPE, stdout=log, stderr=log, creationflags=0x08000000)
time.sleep(2)
game, menu, inside, quiet = None, None, None, None
heard, newest = 0, {}

def windows():
    found = []
    def each(w, _):
        # A window's number can be larger than what ctypes takes for one by itself.
        number, w = w, ctypes.c_void_p(w)
        pid = ctypes.c_ulong()
        user.GetWindowThreadProcessId(w, ctypes.byref(pid))
        if pid.value == game.pid:
            name, sort, place = ctypes.create_unicode_buffer(80), ctypes.create_unicode_buffer(80), (ctypes.c_long * 4)()
            user.GetWindowTextW(w, name, 80); user.GetClassNameW(w, sort, 80); user.GetWindowRect(w, place)
            found.append((number, sort.value, name.value, bool(user.IsWindowVisible(w)), list(place)))
        return True
    user.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)(each), 0)
    return found

def window():
    # Direct3D can have a window of its own in front of the game's.
    return next((w for w, sort, *_ in windows() if sort == "LaunchUnrealUWindowsClient"), None)

def front():
    # Told only to the game's own window: it is the one in use. Nothing is brought to the front and the mouse stays free.
    w = window()
    for message, how in ((0x1C, 1), (0x86, 1), (0x6, 1), (0x7, 0)) if w else ():
        user.PostMessageW(ctypes.c_void_p(w), message, how, 0)

def key(code, seconds=0.12):
    w = window()
    if w:
        scan = user.MapVirtualKeyW(code, 0) << 16
        user.PostMessageW(ctypes.c_void_p(w), 0x100, code, 1 | scan)
        time.sleep(seconds)
        user.PostMessageW(ctypes.c_void_p(w), 0x101, code, 1 | scan | 0xC0000000)

held = set()

def hold(code, down):
    """A key goes down and stays there, or is let go: for two at once."""
    held.add(code) if down else held.discard(code)
    # The layer has it from here for whatever asks the keyboard itself.
    with open(os.path.join(out, "keys.part"), "w") as file:
        file.write(" ".join(map(str, sorted(held))))
    os.replace(os.path.join(out, "keys.part"), os.path.join(out, "keys"))
    w = window()
    if w:
        user.PostMessageW(ctypes.c_void_p(w), 0x100 if down else 0x101, code, 1 | user.MapVirtualKeyW(code, 0) << 16 | (0 if down else 0xC0000000))

def snap(name):
    raw = os.path.join(out, "picture.raw")
    if os.path.exists(raw):
        os.remove(raw)
    open(os.path.join(out, "now"), "w").close()
    for _ in range(60):
        time.sleep(0.05)
        if os.path.exists(raw):
            from PIL import Image
            data = open(raw, "rb").read()
            w, h = struct.unpack_from("<2I", data)
            Image.frombuffer("RGB", (w, h), data[8:], "raw", "BGRX", 0, 1).save(os.path.join(out, name + ".png"))
            os.remove(raw)
            return "%dx%d" % (w, h)
    return "NO PICTURE"

def pad(buttons=0, lx=0, ly=0, rx=0, ry=0, lt=0, rt=0):
    part = os.path.join(out, "pad.part")
    with open(part, "w") as file:
        file.write("%d %f %f %f %f %f %f" % (buttons, lx, ly, rx, ry, lt, rt))
    for _ in range(20):
        try:
            return os.replace(part, os.path.join(out, "pad"))
        except PermissionError:
            time.sleep(0.005)

def fly():
    # The button is a switch: pressed again until the game says that the hero is in its own way of moving.
    for n in range(6):
        if ask({"do": "state"}).get("moving"):
            return "flies after %d" % n
        pad(0x40)
        time.sleep(0.15)
        pad()
        time.sleep(1.2)
    return "NEVER FLEW"

def click(x, y):
    # The pointer is the check's own ("mouse" is read by the layer): the real one stays where it is.
    w, place = window(), int(x) | int(y) << 16
    with open(os.path.join(out, "mouse"), "w") as file:
        file.write("%d %d" % (x, y))
    time.sleep(0.2)
    for message, how in ((0x200, 0), (0x200, 0), (0x201, 1), (0x202, 0)):
        user.PostMessageW(ctypes.c_void_p(w), message, how, place)
        time.sleep(0.12)

def by_hand():
    """Steps one by one, from files "todo-1.json", "todo-2.json" ... in the folder; what came of it goes to "done-1.txt" ..."""
    global menu, inside
    number, began = 1, time.time()
    while game.poll() is None and time.time() - began < plan["by_hand"]:
        path = os.path.join(out, "todo-%d.json" % number)
        if not os.path.exists(path):
            time.sleep(0.05)
            continue
        said, start = [], time.time()
        for at, what, *more in json.load(open(path, encoding="utf-8")):
            while time.time() - start < at:
                time.sleep(0.01)
            try:
                if what == "do" and menu is None:
                    menu = connect(3)
                if what == "quit":
                    return
                result = {"snap": snap, "key": key, "pad": pad, "click": click, "front": front, "windows": windows, "fly": fly, "do": lambda c: {k: v for k, v in ask(c).items() if k in ("error", "at", "moving", "map", "there")}}[what](*more)
            except Exception as why:
                result = repr(why)
                if what == "do":
                    menu = None
            said.append("%5.2f %s %s -> %s" % (time.time() - start, what, more, result))
        part = os.path.join(out, "part")
        open(part, "w", encoding="utf-8").write("\n".join(said))
        os.replace(part, os.path.join(out, "done-%d.txt" % number))
        number += 1

def listen(lines):
    # Every listener hears every answer, also those to what the menu in the game asks. Each says how everything is: the newest counts.
    global heard, newest
    try:
        for line in lines:
            state = json.loads(line)
            if "pace" not in state:
                newest = state
                heard += 1
    except (OSError, ValueError):
        pass

def connect(patience):
    s = socket.create_connection((AT, 20790), timeout=patience)
    s.settimeout(None)
    threading.Thread(target=listen, args=(s.makefile("r", encoding="utf-8"),), daemon=True).start()
    return s

def ask(command, patience=5):
    before, until = heard, time.time() + patience
    menu.sendall((json.dumps(command) + "\n").encode())
    while heard == before:
        if time.time() > until:
            raise OSError("no answer")
        time.sleep(0.005)
    return newest

if plan.get("pad"):
    pad()
try:
    words = "-installed -language=en_US -sessiontype=31 -sessionid=ABCDEFGHJKLMNPQR -recapserverip=127.0.0.1 -loginserver=%s:7775-7778 -STEAM_ENABLED " % AT + plan.get("words", "")
    game = subprocess.Popen([exe] + words.split(), env=env, cwd=os.path.dirname(exe))
    began, last_enter, last_look = time.time(), 0, 0
    print("DCUO started", flush=True)
    # (With -nosound the game never leaves the character screen.)
    stop = os.path.join(work, "loud-again")
    if not plan.get("sound"):
        quiet = subprocess.Popen(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", os.path.join(HERE, "checks", "quiet.ps1"), "-Id", str(game.pid), "-Stop", stop], stdout=subprocess.PIPE, text=True, creationflags=0x08000000)
    while time.time() - began < plan.get("patience", 170) and game.poll() is None and not inside:
        time.sleep(0.5)
        passed = time.time() - began
        # Once: another click would land in the world, and the hero would throw a punch.
        if passed > plan.get("enter_from", 25) and passed - last_enter > plan.get("enter_every", 6) and "logged in" not in open(plan.get("server_log") or os.path.join(out, "server.txt"), errors="replace").read() and last_enter < plan.get("enter_until", 1e9):
            last_enter = passed
            # "Play" of the character screen. (Enter does nothing while Steam has a controller that is held down.)
            area = (ctypes.c_long * 4)(); user.GetClientRect(ctypes.c_void_p(window()), area)
            size = (area[3] or 1080) / 1080
            click((area[2] or 1920) / 2 - 105 * size, (area[3] or 1080) / 2 + 239 * size)
        if passed - last_look > 12:
            last_look = passed
            snap("start-%03d" % passed)
        if menu is None:
            try:
                menu = connect(2)
            except OSError:
                continue
        try:
            state = ask({"do": "state"}, 0.6)
            if state.get("map") and state.get("there"):
                time.sleep(plan.get("settle", 7))
                inside = time.time()
                print("in the world after %.0f s: %s at %s" % (passed, state["map_title"], state["at"]), flush=True)
        except (OSError, ValueError):
            # Its listener still holds it: only this ends the connection.
            try:
                menu.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
            menu.close()
            menu = None
    if inside:
        # The real place of the mouse again.
        if os.path.exists(os.path.join(out, "mouse")):
            os.remove(os.path.join(out, "mouse"))
        if plan.get("by_hand"):
            by_hand()
        for at, what, *more in plan["steps"]:
            while time.time() - inside < at and game.poll() is None:
                time.sleep(0.02)
            if game.poll() is not None:
                break
            result = snap(more[0]) if what == "snap" else key(*more) if what == "key" else hold(*more) if what == "hold" else pad(*more) if what == "pad" else fly() if what == "fly" else {k: v for k, v in ask(more[0]).items() if k in ("error", "at", "moving")}
            print("%5.1f %s %s -> %s" % (time.time() - inside, what, more, result), flush=True)
    if game.poll() is None:
        print("DCUO is still open and well" if inside else "never got into the world")
    else:
        print("DCUO CLOSED by itself, code 0x%08X" % (game.returncode & 0xFFFFFFFF))
finally:
    if quiet:
        # Windows remembers that a program is muted: first back as it was.
        open(stop, "w").close()
        print("sound:", quiet.communicate(timeout=15)[0].strip())
    if game and game.poll() is None:
        game.kill(); game.wait(10)
    try:
        server.stdin.close(); server.wait(12)
    except Exception:
        server.kill()
    log.close()
    shutil.copy(os.path.join(graphics, "graphics.log"), out) if os.path.exists(os.path.join(graphics, "graphics.log")) else None
    base = sqlite3.connect(players)
    try:
        with open(os.path.join(out, "trace.txt"), "w", encoding="utf-8") as file:
            for row in base.execute("SELECT id, at, what FROM trace WHERE at > ? ORDER BY id", (began,)):
                file.write("%s\n" % (row,))
    except Exception as why:
        print("no trace:", why)
    base.close()
    shutil.rmtree(work, ignore_errors=True)
