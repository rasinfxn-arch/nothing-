"""Makes server/world/skills.json: the lines of the skill trees that points can be spent on.

    python tools/skills.py

The lines, their names and how many points each takes come from the recorded answers of the official server
(static-pairs.json.gz). What a stat does here, and which ability of ours an iconic power teaches, is in the tables below.
"""
import collections
import gzip
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True

WORLD = os.path.join(os.path.dirname(HERE), "rebirth", "server", "world")
STATS, ICONIC, BY_MOVEMENT = 5120785, 596505, 208
# Ways to get around. The tree of flying is the one of skimming as well; the others never showed in a recording.
MOVEMENT = {566525: "Flight"}
WEAPONS = {564522: "Rifle", 564523: "Martial Arts", 564524: "Dual Pistol", 564525: "Bow", 564526: "Hand Blast", 564527: "One-Handed", 564529: "Staff", 564530: "Dual Wield", 564531: "Two-Handed",
           740967: "Brawling", 1479355: "Shield"}
# What a point in a stat gives here: the kind of bonus, and the percent for each point.
DOES = {
    "Focus: Weapons Expert": ("weapon", 15), "Focus: Hybrid": ("both", 8), "Focus: Superpowered": ("power", 15), "Critical Attack Chance": ("crit_chance", 0.5), "Critical Attack Damage": ("crit_damage", 1.5),
    "Critical Healing Chance": ("heal", 0.5), "Critical Healing Magnitude": ("heal", 0.5), "Critical Power Chance": ("regain", 1.0), "Critical Power Magnitude": ("regain", 2.0),
    "Precision": ("weapon", 0.2), "Might and Power": ("power", 0.2), "Restoration": ("heal", 0.2), "Vitalization": ("regain", 0.3), "Health": ("health", 0.2), "Dominance": ("shield", 0.2),
}


class Reader:
    """The game's way of writing: big-endian numbers, short numbers and texts with their length."""

    def __init__(self, data):
        self.data, self.at = data, 0

    def raw(self, size):
        if self.at + size > len(self.data):
            raise ValueError("cut off")
        self.at += size
        return self.data[self.at - size:self.at]

    def u8(self):
        return self.raw(1)[0]

    def u32(self):
        return struct.unpack(">I", self.raw(4))[0]

    def i32(self):
        return struct.unpack(">i", self.raw(4))[0]

    def short(self):
        first = self.u8()
        tag, value = (first >> 4, first & 15) if first >> 4 else (first, 0)
        negative = tag > 5
        tag -= 5 if negative else 0
        if tag > 5:
            raise ValueError("no number")
        for byte in self.raw(max(0, tag - 1)):
            value = value << 8 | byte
        return -value if negative else value

    def text(self):
        return self.raw(self.short())

    def label(self):
        self.raw(2)
        self.short()
        text = self.text().decode("latin1")
        if self.u8():
            self.raw(8)
            if self.short():
                raise ValueError("a text with words to fill in")
        return text

    def many(self, one):
        return [one() for _ in range(self.short())]

    def skill(self):
        out = {"id": self.u32(), "page": self.u32()}
        out["column"], out["row"], out["most"] = self.i32(), self.i32(), self.i32()
        self.raw(4 * 6)
        self.many(lambda: (self.u32(), self.u32(), self.label(), self.label(), self.many(self.short)))
        self.many(self.u32)
        self.i32()
        out["name"], out["about"], out["icon"] = self.label(), self.label(), self.text().decode("latin1")
        # Some lines are another one for who gets around in another way: Supersonic is Hyper Skimming for who skims.
        self.many(self.other)
        self.many(lambda: (self.u32(), self.many(self.label)))
        self.u8()
        return out

    def other(self):
        self.label(), self.label(), self.text()
        why = self.u32()
        self.raw(2)
        # The way to get around, for those that are about it.
        return self.u32() if why == BY_MOVEMENT else None


def main():
    pairs = json.loads(gzip.open(os.path.join(WORLD, "static-pairs.json.gz")).read())
    found, bad = {}, collections.Counter()
    for bodies in pairs.values():
        for body in bodies if isinstance(bodies, list) else [bodies]:
            reader = Reader(bytes.fromhex(body))
            try:
                # Skills are the fifth list of an answer; the ones before it are empty when there are any.
                if any(reader.short() for _ in range(4)):
                    continue
                for _ in range(reader.short()):
                    one = reader.skill()
                    found[one["id"]] = one
            except (ValueError, struct.error) as why:
                bad[str(why)] += 1
    from powers import ICONIC as TEACHES, iconic_number
    pages = {STATS: "Stat Points", ICONIC: "Iconic Powers", **WEAPONS, **MOVEMENT}
    out, missing = [], set(TEACHES)
    for one in sorted(found.values(), key=lambda s: (s["page"], s["column"], s["row"], s["id"])):
        if one["page"] not in pages or one["name"] == "TEST":
            continue
        line = {"id": one["id"], "name": one["name"], "page": pages[one["page"]], "most": max(one["most"], 1)}
        if one["page"] == STATS:
            line["does"], line["percent"] = DOES[one["name"]]
        elif one["page"] == ICONIC and one["name"] in TEACHES:
            line["teaches"] = iconic_number(one["name"])
            missing.discard(one["name"])
        out.append(line)
    if missing:
        sys.exit("no skill of the game is called: " + ", ".join(sorted(missing)))
    with open(os.path.join(WORLD, "skills.json"), "w", encoding="utf-8", newline="\n") as file:
        json.dump(out, file, indent=0, ensure_ascii=False)
        file.write("\n")
    count = collections.Counter(line["page"] for line in out)
    print("%d skills read, %d of them in the trees: %s; not read %s" % (len(found), len(out), dict(count), dict(bad)))
    print("iconic powers without an ability yet:", [line["name"] for line in out if line["page"] == "Iconic Powers" and "teaches" not in line])


if __name__ == "__main__":
    main()
