"""Reads the game's own scripts (UnrealScript in DCGAME.U, Unreal Engine 3 version 648) back into something to read.

    python tools/script.py DCGAME Class.Function [Class.Function ...]      one or more functions; Class alone: its list
    python tools/script.py DCGAME --defaults Class                         the values a class starts with

Only for understanding how the game works: nothing is written, and what it prints is DCUO's own code, not to be shared.
"""
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from package import COOKED, Package  # noqa: E402

FOLDER = os.path.join(COOKED, "SCRIPT")
NATIVES = {
    112: "$", 115: "==i", 122: "==", 123: "!=", 129: "!", 130: "&&", 131: "^^", 132: "||", 133: "*=b", 134: "/=b", 135: "+=b", 136: "-=b", 137: "++b", 139: "++b", 140: "--b", 141: "~", 142: "==r", 143: "-", 144: "*", 145: "/", 146: "+",
    147: "-", 148: "<<", 149: ">>", 150: "<", 151: ">", 152: "<=", 153: ">=", 154: "==", 155: "!=", 156: "&", 157: "^", 158: "|", 159: "*=", 160: "/=", 161: "+=", 162: "-=", 163: "++", 164: "--", 165: "++", 166: "--", 167: "Rand",
    168: "@", 169: "-", 170: "**", 171: "*", 172: "/", 173: "%", 174: "+", 175: "-", 176: "<", 177: ">", 178: "<=", 179: ">=", 180: "==", 181: "!=", 182: "*=", 183: "/=", 184: "+=", 185: "-=", 186: "Abs", 187: "Sin", 188: "Cos",
    189: "Tan", 190: "Atan", 191: "Exp", 192: "Loge", 193: "Sqrt", 194: "Square", 195: "FRand", 210: "~=", 211: "-v", 212: "*vf", 213: "*fv", 214: "/vf", 215: "+v", 216: "-v", 217: "==v", 218: "!=v", 219: "dot", 220: "cross", 221: "*=v",
    222: "/=v", 223: "+=v", 224: "-=v", 225: "VSize", 226: "Normal", 227: "Invert", 228: "VRand", 229: "GetAxes", 230: "GetUnAxes", 231: "Log", 232: "Warn", 242: "==b", 243: "!=b", 244: "FMin", 245: "FMax", 246: "FClamp", 247: "Lerp",
    249: "Min", 250: "Max", 251: "Clamp", 252: "VRand", 254: "==n", 255: "!=n", 258: "ClassIsChildOf", 261: "FinishAnim", 266: "Move", 275: "<<vr", 276: ">>vr", 281: "IsInState", 283: "SetCollisionSize", 284: "GetStateName", 287: "*rf",
    288: "*fr", 289: "/rf", 290: "*=r", 291: "/=r", 296: "*v", 297: "*=vv", 298: "SetBase", 299: "SetRotation", 300: "MirrorVectorByNormal", 303: "IsA", 316: "+r", 317: "-r", 318: "+=r", 319: "-=r", 320: "RotRand",
}


class Script:
    def __init__(self, name):
        self.p = Package(os.path.join(FOLDER, name.upper() + ".U"))
        self.path = {}
        for number, one in enumerate(self.p.objects, 1):
            parts, at = [one.name], one
            while at.outer > 0:
                at = self.p.objects[at.outer - 1]
                parts.append(at.name)
            self.path[number] = ".".join(reversed(parts))
        self.by_path = {path.upper(): number for number, path in self.path.items() if self.p.objects[number - 1].kind != "Package"}

    def refer(self, number, whole=False):
        if number > 0:
            return self.path[number] if whole else self.p.objects[number - 1].name
        return self.p.imports[-number - 1][0] if number < 0 else "None"

    def bytes_of(self, path):
        number = self.by_path[path.upper()]
        one = self.p.objects[number - 1]
        data = self.p.data[one.at:one.at + one.size]
        # Its number on the net, no values, what it stands above and beside, its text, what is in it, two places in the text.
        size, stored = struct.unpack_from("<2i", data, 4 + 8 + 28)
        return data, 4 + 8 + 28 + 8, size, stored


class Reader:
    """One expression after another. Numbers of places in the code count every object as eight bytes, as in memory."""

    def __init__(self, script, data, at, stored):
        self.s, self.d, self.at, self.end, self.memory = script, data, at, at + stored, 0

    def take(self, form, extra=0):
        value = struct.unpack_from("<" + form, self.d, self.at)
        size = struct.calcsize("<" + form)
        self.at += size
        self.memory += size + extra
        return value[0] if len(value) == 1 else value

    def thing(self, whole=False):
        return self.s.refer(self.take("i", 4), whole)

    def name(self):
        index, number = self.take("2i")
        return self.s.p.names[index] + ("_%d" % (number - 1) if number else "")

    def text(self):
        out = bytearray()
        while self.d[self.at + len(out)]:
            out.append(self.d[self.at + len(out)])
        self.at += len(out) + 1
        self.memory += len(out) + 1
        return out.decode("latin1")

    def arguments(self):
        out = []
        while True:
            one = self.expression()
            if one is None:
                return out
            out.append(one)

    def called(self, name, arguments):
        if not name[:1].isalpha() and arguments:
            return "(%s %s %s)" % (arguments[0], name, arguments[1]) if len(arguments) > 1 else "(%s%s)" % (name, arguments[0])
        return "%s(%s)" % (name, ", ".join(arguments))

    def expression(self):
        t = self.take("B")
        e = self.expression
        if t in (0x00, 0x01, 0x02, 0x48):
            return self.thing()
        if t == 0x04:
            return "return " + str(e())
        if t == 0x05:
            on, size = self.thing(), self.take("B")
            return "switch(%s)" % e()
        if t == 0x06:
            return "goto %d" % self.take("H")
        if t == 0x07:
            where = self.take("H")
            return "if not %s goto %d" % (e(), where)
        if t == 0x08:
            return "stop"
        if t == 0x09:
            line = self.take("H")
            return "assert(%s)" % e()
        if t == 0x0A:
            where = self.take("H")
            return "default:" if where == 0xFFFF else "case %s (else %d):" % (e(), where)
        if t == 0x0B:
            return "nothing"
        if t == 0x0F or t == 0x14:
            left = e()
            return "%s = %s" % (left, e())
        if t in (0x10, 0x1A, 0x35 + 1000):
            index = e()
            return "%s[%s]" % (e(), index)
        if t == 0x11:
            return "new(%s)" % ", ".join(str(e()) for _ in range(5))
        if t in (0x12, 0x19):
            on = e()
            skip, field = self.take("H"), self.take("i", 4)
            size = self.take("B")
            return "%s.%s" % (on, e())
        if t == 0x13:
            of = self.thing()
            return "%s(%s)" % (of, e())
        if t == 0x15:
            return "-end-"
        if t == 0x16:
            return None
        if t == 0x17:
            return "self"
        if t == 0x18:
            self.take("H")
            return e()
        if t == 0x1B:
            name = self.name()
            return self.called(name, self.arguments())
        if t == 0x1C:
            name = self.thing()
            return self.called(name, self.arguments())
        if t == 0x1D:
            return str(self.take("i"))
        if t == 0x1E:
            return "%.6g" % self.take("f")
        if t == 0x1F:
            return '"%s"' % self.text()
        if t == 0x20:
            return "'%s'" % self.thing(True)
        if t == 0x21:
            return "'%s'" % self.name()
        if t == 0x22:
            return "rot(%d,%d,%d)" % self.take("3i")
        if t == 0x23:
            return "vect(%g,%g,%g)" % self.take("3f")
        if t == 0x24:
            return str(self.take("B"))
        if t == 0x25:
            return "0"
        if t == 0x26:
            return "1"
        if t == 0x27:
            return "true"
        if t == 0x28:
            return "false"
        if t == 0x2A:
            return "none"
        if t == 0x2C:
            return str(self.take("B"))
        if t == 0x2D:
            return e()
        if t == 0x2E:
            to = self.thing()
            return "%s(%s)" % (to, e())
        if t == 0x2F:
            what = e()
            return "foreach %s until %d" % (what, self.take("H"))
        if t in (0x30, 0x31):
            return "iterator %s" % ("pop" if t == 0x30 else "next")
        if t in (0x32, 0x33):
            kind = self.thing()
            left = e()
            return "(%s %s %s)" % (left, "==" if t == 0x32 else "!=", e())
        if t == 0x35:
            member, of, copied, changed = self.thing(), self.thing(), self.take("B"), self.take("B")
            return "%s.%s" % (e(), member)
        if t == 0x36:
            return "%s.Length" % e()
        if t == 0x37:
            name = self.name()
            return self.called("global." + name, self.arguments())
        if t == 0x38:
            to = self.take("B")
            return "%s" % e() if to in (0x3F, 0x44, 0x3A, 0x3D, 0x41, 0x47) else "cast%02x(%s)" % (to, e())
        if t == 0x3F:
            return "none"
        if t in (0x39, 0x46):
            on = e()
            self.take("H")
            return "%s.%s(%s)" % (on, "Remove" if t == 0x39 else "Find", ", ".join(str(e()) for _ in range(2)))
        if t == 0x42:
            self.take("B")
            name = self.thing()
            self.name()
            return self.called("delegate " + name, self.arguments())
        if t == 0x43:
            name = self.name()
            self.thing()
            return "delegate(%s)" % name
        if t == 0x45:
            test = e()
            self.take("H")
            one = e()
            self.take("H")
            return "(%s ? %s : %s)" % (test, one, e())
        if t == 0x49:
            self.take("H")
            value = e()
            self.expression()
            return "default(%s)" % value
        if t == 0x4A:
            return "-"
        if t in (0x40, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A):
            raise ValueError("a code nobody knows: %02x" % t)
        if t >= 0x60:
            number = (t - 0x60) * 256 + self.take("B") if t < 0x70 else t
            return self.called(NATIVES.get(number, "native%d" % number), self.arguments())
        raise ValueError("a code nobody knows: %02x" % t)


def shown(script, path):
    data, at, size, stored = script.bytes_of(path)
    reader, lines = Reader(script, data, at, stored), []
    try:
        while reader.at < reader.end:
            place = reader.memory
            said = reader.expression()
            if said == "-end-":
                break
            lines.append("%5d  %s" % (place, said))
    except (ValueError, IndexError, struct.error) as why:
        lines.append("   ??? %s at %d: %s" % (why, reader.memory, reader.d[reader.at - 1:reader.at + 24].hex()))
    return lines


def main():
    script = Script(sys.argv[1])
    if sys.argv[2] == "--defaults":
        for name in sys.argv[3:]:
            number = next(n for n, one in enumerate(script.p.objects, 1) if one.name.upper() == "DEFAULT__" + name.upper())
            print("== %s" % name)
            for key, value in script.p.values(script.p.objects[number - 1]).items():
                print("   %s = %s" % (key, value.name if hasattr(value, "name") else value))
        return
    for wanted in sys.argv[2:]:
        if "." not in wanted:
            print("== %s" % wanted)
            for number, path in script.path.items():
                if path.upper().startswith(wanted.upper() + ".") and path.count(".") == 1:
                    print("   %-18s %s" % (script.p.objects[number - 1].kind, path))
            continue
        print("== %s" % wanted)
        print("\n".join(shown(script, wanted)))


if __name__ == "__main__":
    main()
