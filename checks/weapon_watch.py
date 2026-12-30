"""Looks, without changing anything, at what the running game knows about the weapon of every character near the hero.

weapon_watch.py [MINUTES]    waits for the game, finds the characters in its memory, and writes a line whenever the
state of a character's weapon changes: whether it is drawn, for how long, and how many weapon models are loaded.
Only for DCGAME.EXE 78.0.36398.623723: the places below were read out of that version (DCCharacter.cpp's functions
UpdateWeaponVisibility, ShowWeapon and StartWeaponHideCountdown)."""
import ctypes, struct, subprocess, sys, time
import numpy
from ctypes import wintypes as w

TABLES = [0x1d7ff30, 0x1d88fc8, 0x1d8c158, 0x1d8d2d0, 0x1d8e1f8, 0x1d8f110, 0x1d90028, 0x1d91b98]
SIZE = 0xb00
k = ctypes.WinDLL("kernel32", use_last_error=True)
k.OpenProcess.restype = w.HANDLE
k.ReadProcessMemory.argtypes = [w.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)]
k.VirtualQueryEx.argtypes = [w.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t]
k.VirtualQueryEx.restype = ctypes.c_size_t
k.K32EnumProcessModules.argtypes = [w.HANDLE, ctypes.c_void_p, w.DWORD, ctypes.POINTER(w.DWORD)]

class Region(ctypes.Structure):
    _fields_ = [("base", ctypes.c_ulonglong), ("whole", ctypes.c_ulonglong), ("first", w.DWORD), ("part", w.WORD), ("size", ctypes.c_ulonglong), ("state", w.DWORD), ("protect", w.DWORD), ("kind", w.DWORD)]

def say(*what):
    print(time.strftime("%H:%M:%S"), *what, flush=True)

def running():
    out = subprocess.run(["tasklist", "/FI", "IMAGENAME eq DCGAME.EXE", "/FO", "CSV", "/NH"], capture_output=True, text=True).stdout
    return next((int(line.split('","')[1]) for line in out.splitlines() if line.upper().startswith('"DCGAME')), None)

class Game:
    def __init__(self, number):
        self.handle = k.OpenProcess(0x0410, False, number)      # to read and to ask, nothing else
        if not self.handle: raise OSError("the game can't be read: %d" % ctypes.get_last_error())
        modules, need = (ctypes.c_ulonglong * 4)(), w.DWORD()
        k.K32EnumProcessModules(self.handle, modules, ctypes.sizeof(modules), ctypes.byref(need))
        self.base = modules[0]
    def read(self, at, size):
        buffer, got = ctypes.create_string_buffer(size), ctypes.c_size_t()
        return buffer.raw[:got.value] if k.ReadProcessMemory(self.handle, at, buffer, size, ctypes.byref(got)) else b""
    def regions(self):
        at, r = 0, Region()
        while k.VirtualQueryEx(self.handle, at, ctypes.byref(r), ctypes.sizeof(r)):
            if r.state == 0x1000 and r.protect == 4 and r.kind == 0x20000: yield r.base, r.size
            at = r.base + r.size
    def characters(self):
        want = {self.base + table for table in TABLES}
        low, span = numpy.uint64(min(want)), numpy.uint64(max(want) - min(want))
        found = []
        for base, size in self.regions():
            for start in range(0, size, 1 << 24):
                piece = self.read(base + start, min(1 << 24, size - start))
                numbers = numpy.frombuffer(piece, "<u8", len(piece) // 8)
                for at in numpy.nonzero(numbers - low <= span)[0]:
                    if int(numbers[at]) in want: found.append(base + start + 8 * int(at))
        return found

def state(game, at):
    b = game.read(at, SIZE)
    if len(b) < SIZE: return None
    u = lambda o: struct.unpack_from("<I", b, o)[0]
    f = lambda o: struct.unpack_from("<f", b, o)[0]
    i = lambda o: struct.unpack_from("<i", b, o)[0]
    models = []
    count = i(0x9e0)
    if 0 < count < 40:
        items = game.read(struct.unpack_from("<Q", b, 0x9d8)[0], 0x38 * count)
        for n in range(len(items) // 0x38):
            mesh, = struct.unpack_from("<Q", items, 0x38 * n)
            name, number, hand = struct.unpack_from("<3I", items, 0x38 * n + 0xc)
            models.append("%s@%d.%d" % ("model" if mesh else "none", name, number))
    flags = u(0x564)
    return {
        "key": "%016x" % struct.unpack_from("<Q", b, 0x68)[0], "drawn": flags >> 3 & 1, "shown": flags & 1, "hidden_on_purpose": flags >> 6 & 1, "always": flags >> 5 & 1,
        "busy": u(0x560) & 0x90000, "left": "yes" if f(0x65c) > 0 else "no", "fade": "%.1f" % f(0x660), "skill": i(0x96c), "pair": (i(0x91c), i(0x920)), "count": count, "models": models,
        "borrowed": i(0xa10), "f560": "%x" % u(0x560), "f564": "%x" % flags, "f568": "%x" % u(0x568),
    }

end = time.time() + 60 * float(sys.argv[1] if len(sys.argv) > 1 else 30)
say("waiting for the game")
while time.time() < end:
    number = running()
    if not number:
        time.sleep(3)
        continue
    game, last, known, again = Game(number), {}, [], 0
    say("game found, base %x" % game.base)
    while time.time() < end:
        if time.time() > again:
            t = time.time()
            now = game.characters()
            if set(now) != set(known): say("%d characters in memory (looking took %.1f s)" % (len(now), time.time() - t))
            known, again = now, time.time() + max(6, 2 * (time.time() - t))
        code = w.DWORD()
        k.GetExitCodeProcess(game.handle, ctypes.byref(code))
        if code.value != 259: break
        for at in known:
            s = state(game, at)
            if s and s != last.get(at):
                say("%x" % at, " ".join("%s=%s" % pair for pair in s.items()))
                last[at] = s
        time.sleep(0.15)
    k.CloseHandle(game.handle)
    say("the game was closed")
