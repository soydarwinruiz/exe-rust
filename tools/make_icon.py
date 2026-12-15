# SPDX-License-Identifier: AGPL-3.0-or-later
"""Generate an original book icon, without third-party dependencies."""
from pathlib import Path
import struct
import zlib

dest = Path(__file__).resolve().parents[1] / "src-tauri" / "icons"
dest.mkdir(parents=True, exist_ok=True)
def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xffffffff)
def png(n):
    rows = bytearray()
    for y in range(n):
        rows.append(0)
        for x in range(n):
            u, v = (x + .5) / n, (y + .5) / n
            dx, dy = max(.12-u,0,u-.88), max(.12-v,0,v-.88)
            if dx*dx + dy*dy > .1*.1:
                c=(0,0,0,0)
            elif .21 < u < .79 and .26 < v < .73 and abs(u-.5)>.025:
                c=(242,250,251,255)
                if .34<v<.36 or .43<v<.45 or .52<v<.54 or .61<v<.63:
                    if .25<u<.44 or .56<u<.75: c=(29,130,125,255)
            else: c=(14,76,79,255)
            rows.extend(c)
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",n,n,8,6,0,0,0))+chunk(b"IDAT",zlib.compress(rows,9))+chunk(b"IEND",b"")
(dest/"icon.png").write_bytes(png(256))
sizes=[32,48,256]
images=[png(n) for n in sizes]
offset=6+16*len(images)
ico=bytearray(struct.pack("<HHH",0,1,len(images)))
for n,data in zip(sizes,images):
    ico.extend(struct.pack("<BBBBHHII",n%256,n%256,0,0,1,32,len(data),offset))
    offset+=len(data)
for data in images: ico.extend(data)
(dest/"icon.ico").write_bytes(ico)
