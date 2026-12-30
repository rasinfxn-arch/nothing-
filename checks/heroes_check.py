"""Opens a copy of the real heroes with the installed server and asks its dev menu what it sees. DCUO is not started.

    python -I checks/heroes_check.py SERVER_FOLDER PLAYERS.sqlite3
"""
import json, os, shutil, socket, subprocess, sys, tempfile, time

folder, players = sys.argv[1:3]
work = tempfile.mkdtemp(prefix="heroes-check-")
for end in ("", "-wal", "-shm"):
    if os.path.exists(players + end):
        shutil.copy(players + end, os.path.join(work, "players.sqlite3" + end))
env = dict(os.environ, DCUO_HOST="127.0.0.2", DCUO_GAME_EXE=r"C:\Program Files (x86)\Steam\steamapps\common\DC Universe Online\UNREAL3\BINARIES\WIN64\DCGAME.EXE")
server = subprocess.Popen([os.path.join(folder, "dcuo-server.exe"), "up", "--players", os.path.join(work, "players.sqlite3"), "--world", os.path.join(folder, "world")], cwd=folder, env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, creationflags=0x08000000)
try:
    said = []
    while "READY" not in said and server.poll() is None:
        said.append(server.stdout.readline().strip())
    print("server", "ready" if "READY" in said else "NOT ready: " + " | ".join(said[-5:]))
    import sqlite3
    base = sqlite3.connect(os.path.join(work, "players.sqlite3"))
    print("heroes:", base.execute("SELECT slot FROM character").fetchall(), "choices", base.execute("SELECT slot, weapon, power, body, movement FROM choices").fetchall())
    base.close()
    try:
        menu = socket.create_connection(("127.0.0.1", 20790), timeout=5)
        lines = menu.makefile("r", encoding="utf-8")
        menu.settimeout(8)
        for command in ("state", "maps", "moves", "cast"):
            menu.sendall((json.dumps({"do": command}) + "\n").encode())
        for _ in range(4):
            state = json.loads(lines.readline())
        print("menu:", state["name"], "level", state["level"], state["power_name"], "| weapons", len(state["weapons"]), "powers", len(state["powers"]))
    except (OSError, ValueError) as why:
        print("the menu only answers once a hero is in the world:", repr(why)[:80])
finally:
    server.stdin.close()
    try:
        server.wait(10)
        print("stopped when asked")
    except subprocess.TimeoutExpired:
        server.kill()
        print("had to be ended")
    shutil.rmtree(work, ignore_errors=True)
