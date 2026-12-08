"""Render the editable mark.svg into PNG and Windows icon sizes using Python 3."""
from pathlib import Path
from xml.etree import ElementTree as ET
from math import ceil
import struct
import zlib

assets = Path(__file__).resolve().parents[1] / "assets"
svg = ET.parse(assets / "mark.svg").getroot()
def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind+data))
def render(n):
    scale = 4
    width = n*scale
    data = [bytearray(width*4) for _ in range(width)]
    for shape in svg:
        if "fill" not in shape.attrib:
            continue
        color = bytes.fromhex(shape.get("fill")[1:]) + b"\xff"
        poly = [tuple(map(float, xy.split(","))) for xy in shape.get("points", "").split()]
        for y in range(width):
            v = (y+.5)*64/width
            if not poly:
                rad = float(shape.get("rx"))
                dy = max(rad-v, v-(64-rad), 0)
                edge = rad-(rad*rad-dy*dy)**.5
                spans = [edge, 64-edge]
            else:
                spans = sorted(x+(v-a)*(z-x)/(b-a) for (x,a),(z,b) in zip(poly,poly[1:]+poly[:1]) if min(a,b)<=v<max(a,b))
            for lo,hi in zip(spans[::2],spans[1::2]):
                a=max(0,ceil(lo*width/64-.5))
                b=min(width,ceil(hi*width/64-.5))
                data[y][4*a:4*b]=color*(b-a)
    raw=bytearray()
    for y in range(n):
        raw.append(0)
        for x in range(n):
            totals=[0]*4
            for row in data[y*scale:(y+1)*scale]:
                for k in range(4): totals[k]+=sum(row[x*scale*4+k:(x+1)*scale*4+k:4])
            count=totals[3]/255
            raw.extend([round(v/count) if count else 0 for v in totals[:3]]+[round(totals[3]/scale**2)])
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",n,n,8,6,0,0,0))+chunk(b"IDAT",zlib.compress(raw,9))+chunk(b"IEND",b"")
sizes=[16,24,32,48,64,128,256]
blobs=[render(n) for n in sizes]
(assets/"mark.png").write_bytes(blobs[-1])
offset=6+16*len(sizes)
directory=bytearray(struct.pack("<HHH",0,1,len(sizes)))
for n,png in zip(sizes,blobs):
    directory.extend(struct.pack("<BBBBHHII",n%256,n%256,0,0,1,32,len(png),offset))
    offset+=len(png)
(assets/"SuperFileSync.ico").write_bytes(directory+b"".join(blobs))
