import struct,sys,bisect
p=r"C:\Program Files (x86)\Steam\steamapps\common\DC Universe Online\UNREAL3\BINARIES\WIN64\DCGAME.EXE"
b=open(p,"rb").read(); ra,va,rs=33687552,35180544,996984
rows=[struct.unpack_from("<3I",b,ra+12*i) for i in range(rs//12)]
starts=[r[0] for r in rows]
def text(rva): return rva-27095040+27089408
def begin(a):
    i=bisect.bisect_right(starts,a)-1; s,e,u=rows[i]
    # chained unwind: go to the first part
    while True:
        o=text(u&~1)
        flags=b[o]>>3; n=b[o+2]
        if flags&4:
            c=o+4+2*((n+1)&~1); s,e,u=struct.unpack_from("<3I",b,c)
        else: return s
print(" ".join(hex(begin(int(x,16)))[2:] for x in sys.argv[1:]))
