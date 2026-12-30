"""Reads packages of the installed game (Unreal Engine 3, version 648): names, objects, and the tagged values of an object.
Nothing is written into the game's folder. Compressed packages need lzo.dll (tools/lzo.cpp says how to build it)."""
import ctypes
import os
import struct

COOKED = os.environ.get("REBIRTH_COOKED", r"C:\Program Files (x86)\Steam\steamapps\common\DC Universe Online\UNREAL3\DCGAME\COOKEDPC")
LIBRARY = os.environ.get("REBIRTH_LZO", os.path.expanduser(r"~\rebirth-build\checks\lzo.dll"))
_lzo = None


def unpack(block, size):
    global _lzo
    if _lzo is None:
        _lzo = ctypes.CDLL(LIBRARY).lzo1x
        _lzo.restype = ctypes.c_longlong
        _lzo.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t]
    out = ctypes.create_string_buffer(size)
    if _lzo(block, len(block), out, size) != size:
        raise ValueError("a damaged block")
    return out.raw


class Object:
    __slots__ = ("kind", "name", "outer", "size", "at")

    def __init__(self, kind, name, outer, size, at):
        self.kind, self.name, self.outer, self.size, self.at = kind, name, outer, size, at


class Package:
    def __init__(self, path):
        with open(path, "rb") as file:
            raw = file.read()
        tag, _, self.head = struct.unpack_from("<III", raw)
        if tag != 0x9E2A83C1:
            raise ValueError("not a package")
        length = struct.unpack_from("<i", raw, 12)[0]
        at = 16 + (length if length >= 0 else -2 * length) + 4
        names, names_at, exports, exports_at, imports, imports_at = struct.unpack_from("<6i", raw, at)
        at += 24 + 4 + 4 + 4 + 4 + 4        # where the lists of dependencies and identifiers are, and thumbnails
        at += 16                            # the package's identifier
        generations = struct.unpack_from("<i", raw, at)[0]
        at += 4 + 12 * generations + 4 + 4  # versions of the engine and of the cooker
        self.compression, chunks = struct.unpack_from("<2i", raw, at)
        chunks = [struct.unpack_from("<4i", raw, at + 8 + 16 * n) for n in range(chunks)] if 0 < chunks < 100_000 else []
        if chunks:
            whole = bytearray(max(c[0] + c[1] for c in chunks))
            whole[:chunks[0][0]] = raw[:chunks[0][0]]
            for start, _, packed, _ in chunks:
                tag, block, _, size = struct.unpack_from("<4I", raw, packed)
                if tag != 0x9E2A83C1:
                    raise ValueError("a chunk without its mark")
                count = (size + block - 1) // block
                sizes = [struct.unpack_from("<2I", raw, packed + 16 + 8 * n) for n in range(count)]
                at = packed + 16 + 8 * count
                for small, big in sizes:
                    whole[start:start + big] = unpack(raw[at:at + small], big)
                    start, at = start + big, at + small
            self.data = bytes(whole)
        else:
            self.data = raw
        self.names, at = [], names_at
        for _ in range(names):
            length = struct.unpack_from("<i", raw, at)[0]
            at += 4
            if length < 0:
                self.names.append(raw[at:at - 2 * length].decode("utf-16-le").rstrip("\0"))
                at -= 2 * length
            else:
                self.names.append(raw[at:at + length].decode("latin1").rstrip("\0"))
                at += length
            at += 8
        self.imports = []
        for n in range(imports):
            _, _, _, _, outer, index, number = struct.unpack_from("<7i", raw, imports_at + 28 * n)
            self.imports.append((self.name(index, number), outer))
        rows, at = [], exports_at
        for _ in range(exports):
            kind, _, outer, index, number, _ = struct.unpack_from("<6i", raw, at)
            size, where = struct.unpack_from("<2i", raw, at + 32)
            nets = struct.unpack_from("<i", raw, at + 44)[0]
            at += 48 + 4 * nets + 20
            rows.append((kind, index, number, outer, size, where))
        self.objects = [Object("Class" if k == 0 else self.imports[-k - 1][0] if k < 0 else self.name(rows[k - 1][1], rows[k - 1][2]), self.name(i, n), o, s, w) for k, i, n, o, s, w in rows]

    def name(self, index, number):
        return self.names[index] + ("_%d" % (number - 1) if number > 0 else "")

    def refer(self, number):
        """The object a value points to: its own, by number; None: another package's, or nothing."""
        return self.objects[number - 1] if number > 0 else None

    def values(self, thing, skip=4):
        """The tagged values of an object as {name: value}. Lists of structures come as raw bytes with their count."""
        return self.tagged(thing.at + skip, thing.at + thing.size)[0]

    def tagged(self, at, end):
        d, out = self.data, {}
        while at + 8 <= end:
            index, number = struct.unpack_from("<2i", d, at)
            if not 0 <= index < len(self.names) or number < 0:
                raise ValueError("no value at %d" % at)
            name = self.name(index, number)
            at += 8
            if name.upper() == "NONE":
                break
            kind, kind_number, size, _ = struct.unpack_from("<4i", d, at)
            kind = self.name(kind, kind_number)
            at += 16
            if kind == "StructProperty":
                extra = self.name(*struct.unpack_from("<2i", d, at))
                at += 8
                value = (extra, d[at:at + size])
            elif kind == "BoolProperty":
                # A truth takes four bytes here, and its size says none.
                value = struct.unpack_from("<i", d, at)[0] != 0
                at += 4
            elif kind == "ByteProperty":
                extra = self.name(*struct.unpack_from("<2i", d, at))
                at += 8
                value = d[at] if size == 1 else self.name(*struct.unpack_from("<2i", d, at))
            elif kind == "IntProperty":
                value = struct.unpack_from("<i", d, at)[0]
            elif kind == "FloatProperty":
                value = struct.unpack_from("<f", d, at)[0]
            elif kind == "NameProperty":
                value = self.name(*struct.unpack_from("<2i", d, at))
            elif kind == "ObjectProperty":
                value = self.refer(struct.unpack_from("<i", d, at)[0])
            elif kind == "ArrayProperty":
                value = (struct.unpack_from("<i", d, at)[0], at + 4, at + size)
            else:
                value = d[at:at + size]
            at += size
            out.setdefault(name, value)
        return out, at


def base_sets(female=False):
    """The sets of animations every hero has, in the order the game stacks them, as its own settings list them."""
    with open(os.path.join(COOKED, "..", "..", "ENGINE", "CONFIG", "BASEENGINE.INI"), encoding="latin1") as file:
        whole = file.read()
    part = whole.split("[Engine.%sBaseAnimSets]" % ("Female" if female else ""), 1)[1].split("\n[", 1)[0]
    return [line.split("=", 1)[1].strip().upper() for line in part.splitlines() if line.startswith("AnimSet=")]


def packages(*folders):
    for folder in folders:
        for base, _, names in os.walk(os.path.join(COOKED, folder)):
            for name in sorted(names):
                if name.upper().endswith(".UPK"):
                    yield os.path.join(base, name)
