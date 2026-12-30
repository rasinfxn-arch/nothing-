"""Where the game's script functions are in the program: python tools/native.py WORD [WORD ...]   e.g. MovementModeFlight StrafeMode"""
import struct,re,sys
b=open(r"C:\Program Files (x86)\Steam\steamapps\common\DC Universe Online\UNREAL3\BINARIES\WIN64\DCGAME.EXE","rb").read()
data=b[27089408:33212416+475136]
def rva(f): return f+27089408-27089408+27095040 if f<33212416-27089408 else f+27089408-33212416+33218560
tables={}
for at in range(0,len(data)-16,4):
    p,q=struct.unpack_from("<2Q",data,at); p-=0x140000000; q-=0x140000000
    if 27095040<=p<33218560 and 4096<=q<27095040: tables.setdefault(p,q)
for m in re.finditer(rb"i\0n\0t\0((?:[\x21-\x7e]\0)+)\0\0",data):
    name=m.group(1).decode("utf-16le")
    if name[:1] not in "UA" or "exec" not in name: continue
    name=".".join(name.split("exec",1))
    if any(w.lower() in name.lower() for w in sys.argv[1:]):
        q=tables.get(rva(m.start())); print(name,hex(q) if q else "?")
