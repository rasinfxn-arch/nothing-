import struct,re,sys
b=open(r"C:\Program Files (x86)\Steam\steamapps\common\DC Universe Online\UNREAL3\BINARIES\WIN64\DCGAME.EXE","rb").read(); code=b[1024:1024+27088384]; data=b[27089408:33687552]
def name_of(kind):
    out=[]
    for m in re.finditer(re.escape(b"\xb8"+struct.pack("<I",kind)+b"\xc3"),code):
        f=0x140000000+4096+m.start(); at=data.find(struct.pack("<Q",f))
        while at>=0:
            g=struct.unpack_from("<Q",data,at+8)[0]-0x140000000
            c=b[g-4096+1024:g-4096+1024+8]
            if c[:3]==b"\x48\x8d\x05":
                s=g+7+struct.unpack_from("<i",c,3)[0]; o=s-27095040+27089408; out.append((b[o:b.index(b"\0",o)].decode(),hex(struct.unpack_from("<Q",data,at+24)[0]-0x140000000)))
            at=data.find(struct.pack("<Q",f),at+1)
    return out
for k in sys.argv[1:]: print(k,name_of(int(k,16)))
