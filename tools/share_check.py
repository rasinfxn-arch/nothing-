"""Looks at everything that is about to go to GitHub and says no if something doesn't belong there. sync.ps1 runs it before every
upload, and GitHub runs it again before it makes the final build.

    python tools/share_check.py            what git would send from this folder
    python tools/share_check.py FOLDER     every file in a folder

It refuses: DCUO's own files, programs, songs, models, player files, big files, and private things such as e-mail addresses, the name
of a Windows user, internet addresses and keys. It never prints a private thing, only where it is.
"""
import gzip
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
KINDS = {".rs", ".py", ".ps1", ".sh", ".cpp", ".def", ".hlsl", ".cso", ".json", ".gz", ".bin", ".toml", ".lock", ".md", ".txt", ".yml", ".png", ".jpg", ".webp", ".ico", ".ttf"}
NAMES = {"LICENSE", ".gitignore", ".gitattributes"}
LARGEST = 10 << 20
# The beginnings of files that are never ours to give, whatever they are called.
STARTS = {b"\xc1\x83\x2a\x9e": "a package of the Unreal Engine", b"\x9e\x2a\x83\xc1": "a package of the Unreal Engine", b"MZ": "a program", b"RIFF": "a sound", b"OggS": "a sound", b"ID3": "a song",
          b"fLaC": "a song", b"DDS ": "a texture", b"glTF": "a model", b"Kaydara FBX": "a model", b"SQLite format 3": "a player file", b"PK\x03\x04": "a zip", b"BKHD": "a sound bank"}
# The public Rebirth project's own recordings, which are on its GitHub page already.
RECORDINGS = {"rebirth/server/world/city.dcuorec.gz", "rebirth/server/world/safehouse.dcuorec.gz", "rebirth/server/world/ship.dcuorec.gz"}
PRIVATE = [
    # The sign first: looking for the name before it takes minutes in the long lists.
    ("an e-mail address", re.compile(rb"(?<=[A-Za-z0-9._%+-])@(?!example\.|users\.noreply\.)[A-Za-z0-9-]+\.(?:com|net|org|io|de|me|co)\b")),
    ("the name of a Windows user", re.compile(rb"C:[\\/]+Users[\\/]+(?!YOU\b|Public\b|you\b|me\b|\[|runneradmin\b|[^A-Za-z0-9])[A-Za-z0-9._-]+")),
    ("a key", re.compile(rb"gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|sk-[A-Za-z0-9_-]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY")),
]
ADDRESS = re.compile(rb"(?<![\d.])(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})(?![\d.])")


def addresses(data, known):
    """Addresses that may be somebody's computer: none of this computer or a home network, none for examples, none of the known."""
    for found in ADDRESS.finditer(data):
        a, b, c, d = (int(part) for part in found.groups())
        home = a in (0, 10, 127, 255) or (a, b) == (192, 168) or a == 172 and 16 <= b < 32 or a == 100 and 64 <= b < 128 or a >= 224
        example = (a, b, c) in ((192, 0, 2), (198, 51, 100), (203, 0, 113))
        if max(a, b, c, d) < 256 and not home and not example and found.group().decode() not in known:
            yield found.start()


def sent(folder):
    if folder:
        return [os.path.relpath(os.path.join(at, name), folder).replace(os.sep, "/") for at, _, names in os.walk(folder) if ".git" not in at.split(os.sep) for name in names]
    out = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT, stdout=subprocess.PIPE, check=True).stdout
    return [name for name in out.decode("utf-8").split("\0") if name and os.path.isfile(os.path.join(ROOT, name))]


def main():
    folder = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else None
    known = set()
    allowed = os.path.join(ROOT, "tools", "share_check_known.txt")
    if os.path.isfile(allowed):
        with open(allowed, encoding="utf-8") as file:
            known = {line.strip() for line in file if line.strip() and not line.startswith("#")}
    wrong, size = [], 0
    names = sent(folder)
    for name in names:
        with open(os.path.join(folder or ROOT, name), "rb") as file:
            data = file.read()
        size += len(data)
        kind = os.path.splitext(name)[1].lower()
        if kind not in KINDS and os.path.basename(name) not in NAMES:
            wrong.append((name, "this kind of file doesn't go to GitHub"))
        if len(data) > LARGEST:
            wrong.append((name, "bigger than %d MB" % (LARGEST >> 20)))
        if name.endswith(".dcuorec.gz") and name not in RECORDINGS:
            wrong.append((name, "a recording that isn't the public project's"))
        if kind == ".gz":
            data = gzip.decompress(data)
        wrong += [(name, what) for start, what in STARTS.items() if data.startswith(start) and data[8:12] != b"WEBP"]
        if kind in (".cso", ".png", ".jpg", ".webp", ".ico", ".ttf", ".bin") or name in RECORDINGS:
            continue
        for what, words in PRIVATE:
            wrong += [("%s:%d" % (name, data[:found.start()].count(b"\n") + 1), what) for found in words.finditer(data)]
        wrong += [("%s:%d" % (name, data[:at].count(b"\n") + 1), "an internet address") for at in addresses(data, known)]
    wrong = [(where, what) for where, what in wrong if where.split(":")[0] + " | " + what not in known]
    for where, what in wrong:
        print("NO: %s: %s" % (where, what))
    print("%d files, %.1f MB, %s" % (len(names), size / 1e6, "%d don't belong on GitHub" % len(wrong) if wrong else "all fine"))
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())